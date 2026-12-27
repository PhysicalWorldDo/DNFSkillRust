//! These four targeted inputs leave the actor idle. The resident orbs
//! already belong to the scene. An Effector visual has its own ANI clock.

use dnf_catalog::{SkillCatalog, SkillKey, SkillKind, SkillRecord};
use dnf_sim::{
    Pose,
    rule::{Command, Effect, Request},
    world::World,
};
use serde::Deserialize;
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

const BALL: &str = "passiveobject/character/fighter/animation/spiralnen.ani";
const AT_BALL: &str = "passiveobject/character/fighter/animation/atspiralnen/spiralnen.ani";
const ROOT: &str = "passiveobject/character/archer/animation/effectoron/effectoron";

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub(super) enum Status {
    Retire {
        controller_seq: u64,
        queued_seq: u64,
        query_seq: u64,
        input_seq: u64,
        step_ms: f64,
        timer_seq: Option<u64>,
        object: u32,
        motion: String,
        objects: Vec<Orb>,
    },
    Visual {
        controller_seq: u64,
        queued_seq: u64,
        query_seq: u64,
        input_seq: u64,
        step_ms: f64,
        check_seq: u64,
        notify_seq: u64,
        marker_seq: u64,
        visual_skill: u32,
        visual_level: u32,
        effect: Draw,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Orb {
    unit_id: u64,
    request_seq: u64,
    before_seq: u64,
    after_seq: u64,
    end_seq: u64,
    request_ms: f64,
    end_ms: f64,
    dx: i32,
    dy: i32,
    dz: i32,
    frame: u8,
    direction: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Draw {
    visual_seq: u64,
    seq: u64,
    registered_seq: u64,
    release_seq: u64,
    at: f64,
    ms: f64,
    motion: String,
    layer: i32,
    rate: f64,
    dx: i32,
    dy: i32,
    dz: i32,
    positions: Vec<[f64; 4]>,
    children: Vec<String>,
}

fn ordered(seq: &[u64]) -> bool {
    seq[0] != 0 && seq.windows(2).all(|p| p[0] < p[1])
}

fn measured_step(ms: f64) -> bool {
    // A window measures whole updates. Only the 240 Hz preset was observed.
    (ms - 1000. / 240.).abs() < 0.05
}

impl Status {
    /// A passive observation reuses the actual Effector input and the same
    /// visual event. A matching skill number alone cannot authorize a demo.
    pub(super) fn demonstrates(&self, owner: &SkillRecord, input: &SkillRecord) -> bool {
        let Self::Visual {
            visual_skill,
            visual_level,
            effect,
            ..
        } = self
        else {
            return false;
        };
        let link = &owner.manifest["live_passive"];
        let digest = &input.manifest["observation"]["sha256"];
        owner.key() == SkillKey::new(16, 1, 40)
            && owner.kind == SkillKind::Passive
            && owner.action == Some(68)
            && owner.skill == *visual_skill
            && owner.level == *visual_level
            && matches!((input.job, input.branch, input.skill), (16, 1, 41 | 42))
            && link["primary"] == input.skill
            && link["kind"] == "visual_begin"
            && link["seq"] == effect.visual_seq
            && digest
                .as_str()
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            && link["sha256"] == *digest
    }

    pub(super) fn supports(key: SkillKey) -> bool {
        matches!(
            (key.job, key.branch, key.id),
            (1 | 7, 1, 40) | (16, 1, 41 | 42)
        )
    }

    pub(super) fn valid(&self, s: &SkillRecord, catalog: &SkillCatalog) -> bool {
        let observation = &s.manifest["observation"];
        let receipt = &observation["status"];
        let status = &s.manifest["live"]["status"];
        if s.learned_level() != Some(s.level)
            || s.controls().selected != 0
            || s.controls().tags.len() != 1
            || s.manifest["route"] != "controller"
            || observation["op"] != "cast"
            || ["kind", "queued_seq", "query_seq", "input_seq"]
                .iter()
                .any(|k| receipt[*k] != status[*k])
        {
            return false;
        }
        let identity = (s.job, s.branch, s.skill, s.action, s.level);
        match self {
            Self::Retire {
                controller_seq,
                queued_seq,
                query_seq,
                input_seq,
                step_ms,
                timer_seq,
                object,
                motion,
                objects,
            } => {
                let (count, path) = match (identity, *object, timer_seq) {
                    ((1, 1, 40, Some(106), 10), 21007, None) => (2, BALL),
                    ((7, 1, 40, Some(107), 25), 21085, Some(_)) => (5, AT_BALL),
                    _ => return false,
                };
                if motion != path
                    || objects.len() != count
                    || !receipt["end_seqs"].as_array().is_some_and(|ends| {
                        ends.iter()
                            .map(|n| n.as_u64())
                            .eq(objects.iter().map(|o| Some(o.end_seq)))
                    })
                    || !measured_step(*step_ms)
                    || !ordered(&[*controller_seq, *queued_seq, *query_seq, *input_seq])
                    || timer_seq.is_some_and(|t| t <= *query_seq || t >= *input_seq)
                {
                    return false;
                }
                let mut ids = BTreeSet::new();
                let mut events = BTreeSet::new();
                let mut previous = timer_seq.unwrap_or(*query_seq);
                let mut request = 0.;
                let last_update = objects.iter().map(|o| o.after_seq).max().unwrap();
                // Requests precede consumption. The remaining per-unit update
                // pairs and the later destructors can use a different order.
                objects.iter().all(|o| {
                    let valid = o.unit_id != 0
                        && ids.insert(o.unit_id)
                        && ordered(&[
                            previous,
                            o.request_seq,
                            *input_seq,
                            o.before_seq,
                            o.after_seq,
                            o.end_seq,
                        ])
                        && o.end_seq > last_update
                        && [o.before_seq, o.after_seq, o.end_seq]
                            .iter()
                            .all(|id| events.insert(*id))
                        && request <= o.request_ms
                        && o.request_ms < *step_ms
                        && o.request_ms < o.end_ms
                        && o.end_ms <= 2. * step_ms
                        && o.frame < 2
                        && o.direction < 2
                        && (-60..=60).contains(&o.dx)
                        && (-18..=18).contains(&o.dy)
                        && (10..=90).contains(&o.dz);
                    previous = o.request_seq;
                    request = o.request_ms;
                    valid
                })
            }
            Self::Visual {
                controller_seq,
                queued_seq,
                query_seq,
                input_seq,
                step_ms,
                check_seq,
                notify_seq,
                marker_seq,
                visual_skill,
                visual_level,
                effect,
            } => {
                let (color, layers) = match identity {
                    (16, 1, 41, Some(69), 1) => ("red", 4),
                    (16, 1, 42, Some(70), 1) => ("blue", 5),
                    _ => return false,
                };
                *visual_skill == 40
                    && *visual_level == 34
                    && receipt["notify_seq"].as_u64() == Some(*notify_seq)
                    && receipt["seq"].as_u64() == Some(effect.seq)
                    && receipt["release_seq"].as_u64() == Some(effect.release_seq)
                    && catalog.find(SkillKey::new(16, 1, 40)).is_some_and(|owner| {
                        owner.kind == SkillKind::Passive
                            && owner.action == Some(68)
                            && owner.learned_level() == Some(*visual_level)
                    })
                    && ordered(&[
                        *controller_seq,
                        *queued_seq,
                        *query_seq,
                        *check_seq,
                        *input_seq,
                        *notify_seq,
                        *marker_seq,
                        effect.visual_seq,
                        effect.seq,
                        effect.registered_seq,
                        effect.release_seq,
                    ])
                    && measured_step(*step_ms)
                    && effect.valid(color, layers, *step_ms)
            }
        }
    }

    pub(super) fn commands(&self, w: &World, r: Request) -> Result<Vec<Command>, &'static str> {
        if w.targets().is_empty() {
            return Err("missingTarget");
        }
        if r.variant != 0 || w.actor().passives.get(&r.key.id) != Some(&r.level) {
            return Err("preset");
        }
        let pose = w.actor().pose;
        match self {
            Self::Retire {
                object,
                motion,
                objects,
                ..
            } => {
                if w.flag("liveNenOff") {
                    return Err("nenAlreadyOff");
                }
                preflight(w, r.key, motion, 2)?;
                // No invisible spawn or extra attack. Persist the successful
                // input and precise cutoffs so drawing survives event drains.
                let mut actions = vec![
                    Command::Set("liveNenOff", 1.),
                    Command::Set("liveNenStart", w.now()),
                    Command::Set("liveNenObject", f64::from(*object)),
                    Command::Set("liveNenCount", objects.len() as f64),
                    Command::Set("liveNenX", pose.x),
                    Command::Set("liveNenY", pose.y),
                    Command::Set("liveNenZ", pose.z),
                    Command::Set("liveNenDir", f64::from(pose.dir)),
                ];
                for (o, keys) in objects.iter().zip(ORB_KEYS) {
                    let values = [
                        o.end_ms,
                        f64::from(o.dx),
                        f64::from(o.dy),
                        f64::from(o.dz),
                        f64::from(o.frame),
                        if o.direction == 1 { 1. } else { -1. },
                    ];
                    actions.extend(
                        keys.into_iter()
                            .zip(values)
                            .map(|(k, v)| Command::Set(k, v)),
                    );
                }
                Ok(actions)
            }
            Self::Visual {
                visual_skill,
                visual_level,
                effect,
                ..
            } => {
                if w.actor().passives.get(visual_skill) != Some(visual_level) {
                    return Err("preset");
                }
                effect.commands(w, r.key, pose)
            }
        }
    }
}

macro_rules! keys {
    ($i:literal) => {
        [
            concat!("liveNen", $i, "End"),
            concat!("liveNen", $i, "X"),
            concat!("liveNen", $i, "Y"),
            concat!("liveNen", $i, "Z"),
            concat!("liveNen", $i, "Frame"),
            concat!("liveNen", $i, "Dir"),
        ]
    };
}

const ORB_KEYS: [[&str; 6]; 5] = [keys!(0), keys!(1), keys!(2), keys!(3), keys!(4)];

fn preflight(w: &World, key: SkillKey, name: &str, count: usize) -> Result<(), &'static str> {
    let motion = w.library().motion(key, name, 1.).ok_or("missingMotion")?;
    let clock = &motion.clock;
    let mut time = 0.;
    if clock.path != name || clock.frames.len() != count {
        return Err("missingFrame");
    }
    for (i, f) in clock.frames.iter().enumerate() {
        let delay = match (count, i) {
            (2, _) => 100.,
            (_, 0) => 30.,
            (14, 7..) => 60.,
            _ if i + 1 == count => 60.,
            _ => 40.,
        };
        if f.start_ms != time || f.end_ms != time + delay || f.frame != i as i32 {
            return Err("missingFrame");
        }
        time += delay;
    }
    if clock.duration_ms != time || !w.library().has_image(key, name) {
        return Err("missingImage");
    }
    Ok(())
}

impl Draw {
    fn valid(&self, color: &str, layers: usize, step: f64) -> bool {
        let path = |i| format!("{ROOT}{color}_{i:02}.ani");
        self.motion == path(0)
            && self.children.len() == layers
            && self
                .children
                .iter()
                .enumerate()
                .all(|(i, c)| *c == path(i + 1))
            && self.rate == 100.
            && self.layer == 1
            && (0. ..=step).contains(&self.at)
            && (690. ..=690. + 2. * step).contains(&self.ms)
            && self.dy == 0
            && self.dz == 45
            && matches!(self.dx, 60 | 61)
            && self
                .positions
                .first()
                .is_some_and(|p| p[1] == f64::from(self.dx))
            && self
                .positions
                .windows(2)
                .all(|p| p[0][0] < p[1][0] && p[0][1] != p[1][1])
            && self.positions.iter().all(|&[at, x, y, z]| {
                (0. ..self.ms).contains(&at) && (x == 60. || x == 61.) && y == 0. && z == 45.
            })
    }

    fn commands(
        &self,
        w: &World,
        key: SkillKey,
        anchor: Pose,
    ) -> Result<Vec<Command>, &'static str> {
        preflight(w, key, &self.motion, 14)?;
        // These scripts are already children of frame zero. Validate the
        // complete family before payment, then draw just the root effect.
        let counts = if key.id == 41 {
            &[14, 17, 17, 11][..]
        } else {
            &[14, 17, 17, 12, 11][..]
        };
        for (name, &count) in self.children.iter().zip(counts) {
            preflight(w, key, name, count)?;
        }
        let origin = |dx| Pose {
            x: anchor.x + dx * f64::from(anchor.dir),
            z: anchor.z + f64::from(self.dz),
            ..anchor
        };
        let start = w.now() + self.at;
        let mut fx = Effect::new(&self.motion)
            .rate(self.rate / 100.)
            .depth(self.layer);
        fx.group = Some(1);
        fx.life = Some(self.ms);
        let create = Command::EffectAt(origin(f64::from(self.dx)), fx);
        let mut commands = vec![Command::Schedule(start, vec![create])];
        for &[at, dx, ..] in self.positions.iter().skip(1) {
            commands.push(Command::Schedule(
                start + at,
                vec![Command::PlaceLayers(1, origin(dx))],
            ));
        }
        // A delayed update must not push the observed release back a second time.
        commands.push(Command::Schedule(
            start + self.ms,
            vec![Command::ClearLayers(Some(1))],
        ));
        Ok(commands)
    }
}
