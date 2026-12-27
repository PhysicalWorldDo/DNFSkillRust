//! TX-45's five visible registrations are not combat objects. The 22214
//! children own all collision tests and keep their independent clocks.
use super::{Controller, Delegated, Object};
use dnf_catalog::{SkillKey, SkillRecord};
use dnf_sim::{
    rule::{Command, Effect},
    world::World,
};
use serde::Deserialize;

const TELEPORT: &str = "character/gunner/effect/animation/virtualrush/teleport/teleport";
const COLLISION: &str = "passiveobject/common/animation/fireexplosion.ani";

// Template order, local placement and corresponding collision scale from
// the three measured registrations. Only H1 faces back toward the group.
const TEAM: [(&str, [f64; 3], f32); 5] = [
    ("d1", [-15., -35., 0.], 1.1),
    ("s1", [-15., 55., 0.], 1.1),
    ("t1", [50., 40., 0.], 1.3),
    ("g1", [50., -20., 0.], 1.3),
    ("h1", [115., 10., 0.], 1.15),
];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SummonVisual {
    template: u32,
    registration: u64,
    unit: u64,
    release_seq: u64,
    child_index: usize,
    child_unit: u64,
    at: f64,
    end: f64,
    pos: [f64; 3],
    reverse: bool,
    depth: i32,
    motion: String,
    body_ms: f64,
    ms: f64,
}

#[derive(Deserialize)]
struct Device<'a> {
    kind: &'a str,
    skill: u32,
    notify_seq: u64,
    seq: u64,
    registrations: [u64; 5],
    releases: [u64; 5],
}

impl Delegated {
    pub(super) fn valid_visuals(&self, s: &SkillRecord, alternate: bool) -> bool {
        if s.key() == SkillKey::new(2, 3, 27) {
            return self.summon_visuals.is_empty() && !alternate && self.valid_rx_device(s);
        }
        let team = &self.summon_visuals;
        let tx = s.key() == SkillKey::new(2, 3, 120);
        if team.is_empty() {
            return !tx;
        }
        if !tx
            || alternate
            || s.level != 18
            || s.action != Some(71)
            || !matches!(
                self.controller,
                Controller::Passive {
                    passive: 119,
                    level: 14
                }
            )
            || team.len() != TEAM.len()
            || self.objects.len() != TEAM.len()
        {
            return false;
        }
        let Ok(proof) = Device::deserialize(&s.manifest["observation"]["device"]) else {
            return false;
        };
        // The capture compiler already checked the constructor's parent IDs.
        // Check the public binding against the separate device receipt too.
        let sequence = [proof.notify_seq, proof.seq]
            .into_iter()
            .chain(team.iter().map(|v| v.registration))
            .chain(proof.registrations)
            .chain(proof.releases)
            .chain(team.iter().map(|v| v.release_seq));
        let units = team
            .iter()
            .map(|v| v.unit)
            .chain(team.iter().map(|v| v.child_unit));
        if proof.kind != "passive_call"
            || proof.skill != 119
            || proof.notify_seq != self.notify_seq
            || !sequence.is_sorted_by(|a, b| a < b)
            || !units.is_sorted_by(|a, b| a < b)
            || team[0].unit == 0
        {
            return false;
        }
        team.iter()
            .zip(&self.objects)
            .enumerate()
            .all(|(i, (v, child))| v.binds(i, child))
    }
}

impl SummonVisual {
    fn binds(&self, i: usize, child: &Object) -> bool {
        let (model, pos, scale) = TEAM[i];
        let layer = &child.layer;
        let [attack] = child.attacks.as_slice() else {
            return false;
        };
        let Some(life) = layer.ms else { return false };
        // First body interval measured on screen. The dissolve uses four
        // native 36 ms frames and ends well before destruction.
        self.template == 60117 + i as u32
            && self.child_index == i
            && self.pos == pos
            && self.depth == if pos[1] < 0. { -1 } else { 1 }
            && self.reverse == (model == "h1")
            && self.motion == format!("{TELEPORT}{model}start_00.ani")
            && self.body_ms == 8.3258
            && self.ms == 144.
            && self.at > 0.
            && self.at + self.body_ms + self.ms < self.end
            && child.id == 22214
            && layer.motion == COLLISION
            && layer.pos == [100., 0., 30.]
            && layer.reverse == self.reverse
            && layer.rate == Some(100.)
            && layer.scale.map(|n| n as f32) == Some(scale)
            && self.at < layer.at
            && layer.at + life < self.end
            && !layer.follow
            && child.velocity == [0.; 3]
            && child.path.is_empty()
            && child.motion_end.is_none()
            && child.fx.is_empty()
            && !child.hit_end
            && attack.area.is_some()
            && attack.end == Some(life)
            && attack.pulses.unwrap_or(1) == 1
    }

    pub(super) fn schedule(
        &self,
        w: &World,
        key: SkillKey,
        out: &mut Vec<Command>,
    ) -> Result<(), &'static str> {
        let stem = self.motion.strip_suffix("0.ani").ok_or("invalidSummon")?;
        for i in 0..4 {
            let path = format!("{stem}{i}.ani");
            let motion = w.library().motion(key, &path, 1.).ok_or("missingMotion")?;
            if motion.clock.path != path
                || motion.clock.duration_ms != self.ms
                || motion.clock.frames.is_empty()
            {
                return Err("missingFrame");
            }
            if !w.library().has_image(key, &path) {
                return Err("missingImage");
            }
        }
        let pose = w.actor().pose;
        let at = w.now() + self.at;
        let mut start = Effect::new(&self.motion).rate(1.).depth(self.depth);
        start.offset = self.pos;
        start.face = self.reverse.then_some(-pose.dir);
        start.life = Some(self.ms);
        let mut body = start.clone();
        body.separate = Some("start_0");
        body.life = Some(self.body_ms);
        body.group = Some(self.template);
        out.push(Command::Schedule(at, vec![Command::EffectAt(pose, body)]));
        // Quantization can put both schedules on the same world update.
        // Clear only this cast's bare body before revealing the ALS layers.
        out.push(Command::Schedule(
            at + self.body_ms,
            vec![
                Command::ClearLayers(Some(self.template)),
                Command::EffectAt(pose, start),
            ],
        ));
        Ok(())
    }
}
