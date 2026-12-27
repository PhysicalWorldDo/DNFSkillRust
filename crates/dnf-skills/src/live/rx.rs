//! Stationary tail only, from the 7142 RX-78 recordings. The two skills
//! share the clock, not a route, ownership model or collision source.
use super::{Cast, Controller, Delegated, Object};
use dnf_catalog::{SkillKey, SkillRecord};
use dnf_sim::{
    rule::{Command, Effect},
    world::World,
};
use serde::Deserialize;
use serde_json::Value;

const MALE: &str = "monster/gunner/robot/rx78_ani/boom.ani";
const FEMALE: &str = "monster/character/atgunner/rx78_ani/boom.ani";
const SET_ROBOT: &str = "character/gunner/atanimation/setrobot.ani";
const COLLISION: &str = "passiveobject/common/animation/fireexplosion.ani";

// Body frames 0..3 are the unresolved motion. Frame 6 has zero delay
// and only supplies the endpoint of frame 5's interpolation.
const BODY: [f64; 8] = [0., 40., 80., 120., 160., 200., 450., 450.];
const OVERLAY: [f64; 5] = [0., 160., 200., 450., 450.];
const START: usize = 4;
const LIFE: f64 = 450. - BODY[START];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct RxVisual {
    template: u32,
    registration: u64,
    unit: u64,
    release_seq: u64,
    child_index: Option<usize>,
    child_unit: Option<u64>,
    at: f64,
    end: f64,
    pos: [f64; 3],
    reverse: bool,
    depth: i32,
    motion: String,
    frame: usize,
    ms: f64,
}

impl Cast {
    pub(super) fn valid_rx_route(&self, s: &SkillRecord, row: &Value, paired: bool) -> bool {
        let stage_body = row.get("rx_visuals").is_some();
        let device_body = row["delegated"].get("rx_visuals").is_some();
        if s.key() == SkillKey::new(2, 3, 27) {
            // Missing, partial or rejected devices must not fall through to
            // an actor stage or a substitute set of visible objects.
            return device_body && !stage_body && row["delegated"].get("summon_visuals").is_none();
        }
        if device_body {
            return false;
        }
        if !stage_body {
            return true;
        }
        let ([visual], [stage]) = (self.rx_visuals.as_slice(), self.stages.as_slice()) else {
            return false;
        };
        let Some(duration) = stage.ms else {
            return false;
        };
        // The 914 has no verified parent link to the actor's explosion.
        // Its own placement is within SetRobot, its draw is after recovery.
        let placed = visual.at - BODY[START];
        s.key() == SkillKey::new(5, 1, 27)
            && s.action == Some(99)
            && s.level == 56
            && !paired
            && !self.air
            && !self.idle_turn
            && self.requires.is_none()
            && self.delegated.is_none()
            && self.ring.is_none()
            && stage.motion == SET_ROBOT
            && stage.frame == 0
            && stage.rate.map(|rate| rate as f32) == Some(60.3)
            && stage.scale.unwrap_or(1.) == 1.
            && !stage.turn
            && stage.axis.is_none()
            && stage.travel.is_empty()
            && stage.dx == 0.
            && stage.dy == 0.
            && stage.arc == 0.
            && stage.z.unwrap_or(0.) == 0.
            && stage.hold.is_none()
            && visual.valid(914, FEMALE)
            && visual.child_index.is_none()
            && visual.child_unit.is_none()
            && visual.pos == [88., 0., 0.]
            && (0.0..duration).contains(&placed)
            && duration < visual.at
    }
}

// These are the two collision object lifetimes in registration order.
// Their parents need not submit in the same order as their own births.
#[derive(Deserialize)]
struct Receipt<'a> {
    kind: &'a str,
    skill: u32,
    input_seq: u64,
    notify_seq: u64,
    seq: u64,
    registrations: [u64; 2],
    releases: [u64; 2],
}

impl Delegated {
    pub(super) fn valid_rx_device(&self, s: &SkillRecord) -> bool {
        let Ok(proof) = Receipt::deserialize(&s.manifest["observation"]["device"]) else {
            return false;
        };
        let [first, second] = self.objects.as_slice() else {
            return false;
        };
        if s.level != 56
            || s.action != Some(130)
            || !matches!(
                self.controller,
                Controller::Passive {
                    passive: 119,
                    level: 14
                }
            )
            || proof.kind != "passive_call"
            || proof.skill != 119
            || proof.input_seq == 0
            || proof.input_seq >= proof.notify_seq
            || proof.notify_seq != self.notify_seq
            || proof.notify_seq >= proof.seq
            || proof.registrations[0] >= proof.registrations[1]
            || proof.releases[0] >= proof.releases[1]
            || proof
                .registrations
                .iter()
                .zip(proof.releases)
                .any(|(&a, b)| a >= b)
            || first.layer.at >= second.layer.at
            || !(1..=2).contains(&self.rx_visuals.len())
            || self
                .rx_visuals
                .windows(2)
                .any(|p| p[0].release_seq == p[1].release_seq)
        {
            return false;
        }
        let mut registration = proof.seq;
        let mut unit = 0;
        let mut children = [None; 2];
        for v in &self.rx_visuals {
            let (Some(i), Some(child)) = (v.child_index, v.child_unit) else {
                return false;
            };
            if i >= 2
                || children[i].is_some()
                || v.registration <= registration
                || v.registration >= proof.registrations[0]
                || v.unit <= unit
                || v.release_seq <= proof.releases[i]
                || proof.registrations.contains(&v.release_seq)
                || proof.releases.contains(&v.release_seq)
                || !v.valid(60002, MALE)
            {
                return false;
            }
            registration = v.registration;
            unit = v.unit;
            children[i] = Some((child, v));
        }
        let mut last_child = unit;
        for (obj, child) in self.objects.iter().zip(children) {
            if !collision(obj) {
                return false;
            }
            // One receipt included an unverified left-facing terminal pose.
            // Retain its hit volume. Only the right-facing bodies can draw.
            match child {
                Some((id, v)) if id > last_child && v.binds(obj) => last_child = id,
                None if obj.layer.reverse => {}
                _ => return false,
            }
        }
        true
    }
}

fn collision(obj: &Object) -> bool {
    let layer = &obj.layer;
    let ([hit], Some(life)) = (obj.attacks.as_slice(), layer.ms) else {
        return false;
    };
    obj.id == 22214
        && layer.motion == COLLISION
        && layer.rate == Some(100.)
        && layer.scale.unwrap_or(1.) == 1.
        && layer.pos[2] == 20.
        && !layer.follow
        && obj.velocity == [0.; 3]
        && obj.path.is_empty()
        && obj.motion_end.is_none()
        && obj.fx.is_empty()
        && !obj.hit_end
        && !obj.exclude_hit
        && hit.area.is_some()
        && hit.at < life
        && hit.end == Some(life)
        && hit.pulses.unwrap_or(1) == 1
}

impl RxVisual {
    fn valid(&self, template: u32, path: &str) -> bool {
        self.template == template
            && self.motion == path
            && self.frame == START
            && self.ms == LIFE
            && self.unit > 0
            && self.registration > 0
            && self.registration < self.release_seq
            && self.at >= BODY[START]
            && self.at + self.ms < self.end
            && !self.reverse
            && self.depth == if self.pos[1] < 0. { -1 } else { 1 }
    }

    fn binds(&self, object: &Object) -> bool {
        let layer = &object.layer;
        // The Python reader times this interval from the parent's submit,
        // not from registration. Only sub-ms submit-to-birth gaps have been
        // verified here. The child keeps its own independent collision clock.
        let gap = layer.at - (self.at + self.ms);
        !layer.reverse
            && (0.0..1.0).contains(&gap)
            && self.pos == [layer.pos[0] - 40., layer.pos[1], 0.]
            && layer.ms.is_some_and(|life| layer.at + life < self.end)
    }

    pub(super) fn command(&self, w: &World, key: SkillKey) -> Result<Command, &'static str> {
        let overlay = self.motion.replace("/boom.ani", "/boomeffect.ani");
        for (name, edges) in [
            (&self.motion, BODY.as_slice()),
            (&overlay, OVERLAY.as_slice()),
        ] {
            let motion = w.library().motion(key, name, 1.).ok_or("missingMotion")?;
            let clock = motion.clock;
            if &clock.path != name
                || clock.looped
                || clock.duration_ms != 450.
                || clock.frames.len() + 1 != edges.len()
                || !clock
                    .frames
                    .iter()
                    .zip(edges.windows(2))
                    .enumerate()
                    .all(|(i, (f, pair))| {
                        f.frame == i as i32 && f.start_ms == pair[0] && f.end_ms == pair[1]
                    })
            {
                return Err("missingFrame");
            }
            if !w.library().has_image(key, name) {
                return Err("missingImage");
            }
        }
        let mut effect = Effect::new(&self.motion).rate(1.).depth(self.depth);
        effect.offset = self.pos;
        effect.life = Some(self.ms);
        effect.sync_frame = Some((self.frame, 0.));
        Ok(Command::Schedule(
            w.now() + self.at,
            vec![Command::EffectAt(w.actor().pose, effect)],
        ))
    }
}
