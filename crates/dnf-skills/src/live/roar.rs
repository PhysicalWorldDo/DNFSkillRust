//! Terrible Roar changes the already present 26710, not the actor. Resident
//! callbacks in these windows identify a source but do not give a hit volume.
use dnf_catalog::{SkillCatalog, SkillKey, SkillKind, SkillRecord};
use dnf_sim::{
    rule::{Command, Effect, Request},
    world::{BAG_HULL, World},
};
use serde::Deserialize;
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

pub(super) const KEY: SkillKey = SkillKey::new(3, 5, 346);
const IDLE: &str = "character/mage/animation/madstaysinistersmilingeyes_04.ani";
const BODY: [&str; 4] = [
    "character/mage/animation/terribleroarstart_mad.ani",
    "character/mage/animation/terribleroarwavestart_mad.ani",
    "character/mage/animation/terribleroarwaveroof_madbig.ani",
    "character/mage/animation/terribleroarwaveend_mad.ani",
];
const ROOT: &str = "character/mage/effect/animation/terribleroar/terribleroar";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Roar {
    owner: u32,
    level: u32,
    object: u32,
    unit: u64,
    token: u64,
    notify_seq: u64,
    enter_seq: u64,
    restore_seq: u64,
    enter: f64,
    restore: f64,
    pos: [i32; 3],
    empty: bool,
    body: [Phase; 4],
    fx: Vec<Visual>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Phase {
    motion: String,
    at: f64,
    ms: f64,
    rate: f64,
    frames: Vec<(f64, usize)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Visual {
    motion: String,
    seq: u64,
    release_seq: u64,
    at: f64,
    ms: f64,
    pos: [i32; 3],
    scale: f64,
    depth: i32,
    rate: f64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Receipt {
    queued_seq: u64,
    query_seq: u64,
    check_seq: u64,
    input_seq: u64,
    owner_seq: u64,
    notify_seq: u64,
    enter_seq: u64,
    restore_seq: u64,
    contacts: Vec<Contact>,
    registrations: Vec<u64>,
    releases: Vec<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contact {
    seq: u64,
    repeat_seq: u64,
    resolution_seq: u64,
    end_seq: u64,
    at: f64,
}

// The first three roots precede the alternating groups. Hit pauses change
// the loop clock enough that only the empty-room window reaches group six.
fn layout(empty: bool) -> Vec<(&'static str, usize, f64)> {
    let mut roots = vec![
        ("start_floor_00", 22, 1132.),
        ("start_madback_00", 18, 1132.),
        ("waveroofstart_00", 7, 1340.),
    ];
    for i in 0..if empty { 6 } else { 5 } {
        roots.push(("waveroof_hit01_00", 8, 600.));
        if i % 2 == 0 {
            roots.extend([
                ("wavehit02_00", 7, 380.),
                ("wavehit02_02", 7, 440.),
                ("wavefloor01", 11, 840.),
            ]);
        } else {
            roots.extend([
                ("wavehit02_01", 7, 380.),
                ("wavehit02_03", 7, 440.),
                ("wavefloor02", 8, 500.),
            ]);
        }
        if matches!(i, 0 | 3) {
            roots.push(("waveroofsmoke", 22, 1160.));
        }
    }
    roots
}

impl Roar {
    pub(super) fn valid(&self, s: &SkillRecord, catalog: &SkillCatalog, empty: bool) -> bool {
        let Some(owner) = catalog.find(SkillKey::new(3, 5, 369)) else {
            return false;
        };
        let evidence = &s.manifest["observation"];
        let evidence = if empty { &evidence["empty"] } else { evidence };
        let Ok(r) = Receipt::deserialize(&evidence["roar"]) else {
            return false;
        };
        let ids = [
            r.queued_seq,
            r.query_seq,
            r.check_seq,
            r.input_seq,
            r.owner_seq,
            r.notify_seq,
            r.enter_seq,
            r.restore_seq,
        ];
        s.key() == KEY
            && s.action == Some(160)
            && s.level == 23
            && s.learned_level() == Some(23)
            && s.controls().selected == 0
            && s.controls().tags.len() == 1
            && s.manifest["route"] == "controller"
            && s.manifest["live"].is_object()
            && owner.kind == SkillKind::Passive
            && owner.action == Some(140)
            && owner.learned_level() == Some(34)
            && owner.level == 34
            && (self.owner, self.level, self.object) == (369, 34, 26710)
            && self.unit != 0
            && self.token != 0
            && self.pos == [70, 1, 0]
            && self.empty == empty
            && evidence["op"] == "cast"
            && ids[0] > 0
            && ids.is_sorted_by(|a, b| a < b)
            && self.notify_seq == r.notify_seq
            && self.enter_seq == r.enter_seq
            && self.restore_seq == r.restore_seq
            && (3.0..=8.0).contains(&self.enter)
            && (3090.0..=3150.0).contains(&self.restore)
            && self.valid_body()
            && self.valid_events(&r)
    }

    fn valid_body(&self) -> bool {
        let counts = [19, 2, if self.empty { 22 } else { 19 }, 4];
        let starts = [130., 1270., 1360., 2860.];
        self.body.iter().enumerate().all(|(i, p)| {
            let next = self.body.get(i + 1).map_or(self.restore, |p| p.at);
            p.motion == BODY[i]
                && p.rate == 100.
                && (p.at - starts[i]).abs() < 15.
                && (p.at + p.ms - next).abs() < 0.0001
                && p.frames.len() == counts[i]
                && p.frames[0] == (0., 0)
                && p.frames.iter().enumerate().all(|(j, &(at, frame))| {
                    let end = p.frames.get(j + 1).map_or(p.ms, |v| v.0);
                    let dt = end - at;
                    frame == if i == 2 { j % 4 } else { j }
                        && match i {
                            0 if j == 16 => (25.0..=44.0).contains(&dt),
                            0 => (50.0..=76.0).contains(&dt),
                            1 => (30.0..=60.0).contains(&dt),
                            2 if j + 1 == counts[i] => (25.0..=60.0).contains(&dt),
                            2 => (50.0..=115.0).contains(&dt),
                            _ => (50.0..=90.0).contains(&dt),
                        }
                })
        })
    }

    fn valid_events(&self, r: &Receipt) -> bool {
        let roots = layout(self.empty);
        if r.registrations.len() != roots.len()
            || r.releases.len() != roots.len()
            || self.fx.len() != roots.len()
            || !(if self.empty {
                r.contacts.is_empty()
            } else {
                matches!(r.contacts.len(), 10 | 11)
            })
        {
            return false;
        }
        let mut used = BTreeSet::from([self.restore_seq]);
        let mut previous = self.enter_seq;
        let mut last_at = self.body[2].at - 150.;
        for c in &r.contacts {
            if !(previous < c.seq
                && c.seq < c.resolution_seq
                && c.resolution_seq < c.repeat_seq
                && c.repeat_seq < c.end_seq
                && c.end_seq < self.restore_seq
                && c.at >= self.body[2].at
                && c.at < self.body[3].at
                && (135.0..=165.0).contains(&(c.at - last_at)))
            {
                return false;
            }
            used.extend([c.seq, c.resolution_seq, c.repeat_seq, c.end_seq]);
            previous = c.end_seq;
            last_at = c.at;
        }
        let mut burst = 0;
        previous = self.enter_seq;
        last_at = self.enter;
        self.fx
            .iter()
            .zip(roots)
            .enumerate()
            .all(|(i, (v, (name, _, duration)))| {
                let (dy, depth, scale) = match name {
                    "start_floor_00" => (1, 2, 1.10000002),
                    "waveroofsmoke" => (2, 1, 1.),
                    _ => (0, 1, 1.),
                };
                // Each independent wave is issued around the loop's actual
                // return to frame zero, including the final partial cycle.
                let expected = match i {
                    0 => self.body[0].at,
                    1 => self.body[0].at + self.body[0].frames[3].0,
                    2 => self.body[2].at,
                    _ => {
                        if name == "waveroof_hit01_00" {
                            burst += 1;
                        }
                        self.body[2].at + self.body[2].frames[4 * (burst - 1)].0
                    }
                };
                let ok = previous < v.seq
                    && v.seq < self.restore_seq
                    && v.seq < v.release_seq
                    && used.insert(v.seq)
                    && used.insert(v.release_seq)
                    && v.seq == r.registrations[i]
                    && v.release_seq == r.releases[i]
                    && last_at <= v.at
                    && (v.at - expected).abs() < 12.
                    && (v.ms - duration).abs() < 12.
                    && v.motion == format!("{ROOT}{name}.ani")
                    && v.rate == 100.
                    && v.scale == scale
                    && v.pos == [70, dy, 0]
                    && v.depth == depth;
                previous = v.seq;
                last_at = v.at;
                ok
            })
    }

    pub(super) fn commands(&self, w: &World, r: Request) -> Result<Vec<Command>, &'static str> {
        let actor = w.actor();
        let pose = actor.pose;
        let now = w.now();
        if r.key != KEY
            || r.variant != 0
            || actor.passives.get(&346) != Some(&23)
            || actor.passives.get(&self.owner) != Some(&self.level)
            || pose.dir != 1
            || pose.z != 0.
            || actor.gait.moving()
            || w.active().is_some()
            || now < w.var("liveRoarEnd")
            || w.objects()
                .iter()
                .any(|o| o.track.object == Some(self.object))
        {
            return Err("roarPreset");
        }
        match w.targets() {
            [] if self.empty => {}
            [t] if !self.empty
                && t.fixed
                && t.hp > 0
                && t.hurt() == BAG_HULL
                && [t.pose.x - pose.x, t.pose.y - pose.y, t.pose.z - pose.z] == [100., 0., 0.] => {}
            _ => return Err("roarTarget"),
        }
        // The companion returns to the original idle clip at frame zero.
        preflight(w, IDLE, 18)?;
        let mut commands = vec![
            Command::Set("liveRoarStart", now),
            Command::Set("liveRoarEnd", now + self.restore),
            Command::Set("liveRoarEmpty", if self.empty { 1. } else { 0. }),
            Command::Set("liveRoarX", pose.x),
            Command::Set("liveRoarY", pose.y),
            Command::Set("liveRoarZ", pose.z),
            Command::Set("liveRoarDir", f64::from(pose.dir)),
            Command::Set("liveRoarBody", 0.),
            Command::Set("liveRoarFrame", 0.),
        ];
        let mark = |at, phase, frame| {
            Command::Schedule(
                at,
                vec![
                    Command::Set("liveRoarBody", phase),
                    Command::Set("liveRoarFrame", frame),
                ],
            )
        };
        for (i, p) in self.body.iter().enumerate() {
            preflight(w, &p.motion, [19, 2, 4, 4][i])?;
            for &(at, frame) in &p.frames {
                commands.push(mark(now + p.at + at, (i + 1) as f64, frame as f64));
            }
        }
        commands.push(mark(now + self.restore, 0., 0.));
        for (i, (v, (_, frames, _))) in self.fx.iter().zip(layout(self.empty)).enumerate() {
            preflight(w, &v.motion, frames)?;
            let [dx, dy, dz] = v.pos.map(f64::from);
            let mut fx = Effect::new(&v.motion)
                .at(dx, dy, dz)
                .depth(v.depth)
                .scale(v.scale)
                .rate(v.rate / 100.);
            fx.life = Some(v.ms);
            let group = i as u32 + 1;
            fx.group = Some(group);
            commands.push(Command::Schedule(
                now + v.at,
                vec![Command::EffectAt(pose, fx)],
            ));
            // A registration may be rounded up to a simulation tick. Keep
            // the measured absolute cutoff for each independent instance.
            commands.push(Command::Schedule(
                now + v.at + v.ms,
                vec![Command::ClearLayers(Some(group))],
            ));
        }
        Ok(commands)
    }
}

fn preflight(w: &World, path: &str, count: usize) -> Result<(), &'static str> {
    let motion = w.library().motion(KEY, path, 1.).ok_or("missingMotion")?;
    let clock = motion.clock;
    if clock.path != path
        || clock.frames.len() != count
        || clock
            .frames
            .iter()
            .enumerate()
            .any(|(i, f)| f.frame != i as i32 || f.end_ms <= f.start_ms)
    {
        return Err("missingFrame");
    }
    if !w.library().has_image(KEY, path) {
        return Err("missingImage");
    }
    Ok(())
}
