//! The Alteration controller creates one independent flash after the final
//! sliding phase. Its visible child already belongs to the root clip.
use super::{Cast, Gate};
use dnf_catalog::{SkillCatalog, SkillKey, SkillKind, SkillRecord};
use dnf_sim::{
    rule::{Command, Effect},
    world::{Track, World},
};
use serde::Deserialize;

const ROOT: &str = "character/gunner/effect/animation/alteration/dash/thunder_end_00.ani";
const CHILD: &str = "character/gunner/effect/animation/alteration/dash/thunder_end_01.ani";
const SLIDE: SkillKey = SkillKey::new(2, 5, 37);
const PASSIVE: SkillKey = SkillKey::new(2, 5, 356);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ExitFlash {
    motion: String,
    child_motion: String,
    child_layer: u32,
    pos: [f64; 3],
    depth: i32,
    rate: f64,
    at: f64,
    ms: f64,
    exit_us: u64,
    visual_us: u64,
    register_us: u64,
    release_us: u64,
    frame_us: [u64; 8],
    render_us: [u64; 7],
    sprite_us: u64,
    exit_seq: u64,
    visual_seq: u64,
    register_seq: u64,
    registered_seq: u64,
    child_seq: u64,
    child_return_seq: u64,
    frame_seq: u64,
    render_seq: u64,
    sprite_seq: u64,
    release_seq: u64,
}

impl ExitFlash {
    fn verified_clocks(&self) -> bool {
        let order = [
            0,
            self.exit_seq,
            self.visual_seq,
            self.register_seq,
            self.registered_seq,
            self.child_seq,
            self.child_return_seq,
            self.frame_seq,
            self.render_seq,
            self.sprite_seq,
            self.release_seq,
        ];
        order.windows(2).all(|p| p[0] < p[1])
            && self.exit_us > 0
            && self.exit_us < self.visual_us
            && self.visual_us < self.register_us
            && self.register_us < self.frame_us[0]
            && self.render_us[0] <= self.sprite_us
            && self.sprite_us < self.frame_us[1]
            && self
                .frame_us
                .windows(2)
                .zip(self.render_us)
                .all(|(f, t)| f[0] < t && t < f[1])
            && self.frame_us[7] < self.release_us
            && self.at == (self.register_us - self.exit_us) as f64 / 1000.
            && self.ms == (self.release_us - self.register_us) as f64 / 1000.
    }

    pub(super) fn valid(&self, cast: &Cast, s: &SkillRecord, catalog: &SkillCatalog) -> bool {
        let [ready, attack] = cast.stages.as_slice() else {
            return false;
        };
        let Some(owner) = catalog.find(PASSIVE) else {
            return false;
        };
        let obs = &s.manifest["observation"];
        let proof = &obs["slide_exit"];
        s.key() == SLIDE
            && s.level == 1
            && s.action == Some(62)
            && !cast.air
            && !cast.idle_turn
            && cast.delegated.is_none()
            && cast.requires.is_none()
            && cast.ring.is_none()
            && cast.rx_visuals.is_empty()
            && cast.status.is_none()
            && cast.roar.is_none()
            && cast.dragon.is_none()
            && ready.motion == "character/gunner/animation/highangleslidingready_body.ani"
            && attack.motion == "character/gunner/animation/highangleslidingattack_body.ani"
            && cast.stages.iter().all(|a| {
                a.when == Gate::Always
                    && a.ms.is_some_and(|ms| ms.is_finite() && ms > 0.)
                    && a.objects.is_empty()
                    && a.fx.iter().all(|l| l.motion != ROOT && l.motion != CHILD)
            })
            && self.motion == ROOT
            && self.child_motion == CHILD
            && self.child_layer == 10001
            && self.depth == 1
            && self.rate == 100.
            && self.pos == [0., 1., 0.]
            && self.verified_clocks()
            && owner.kind == SkillKind::Passive
            && owner.action == Some(164)
            && owner.level == 1
            && owner.learned_level() == Some(1)
            && proof["actor_seq"].as_u64().is_some_and(|n| n > 0)
            && proof["actor_seq"] == owner.manifest["actor_seq"]
            && proof["controller_seq"]
                .as_u64()
                .is_some_and(|n| n > 0 && n < self.exit_seq)
            && proof["seq"] == self.visual_seq
            && proof["register_seq"] == self.register_seq
            && proof["exit_seq"] == self.exit_seq
            && proof["child_seq"] == self.child_seq
            && proof["release_seq"] == self.release_seq
            && obs["op"] == "cast"
            && obs["sha256"]
                .as_str()
                .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
    }

    pub(super) fn demonstrates(&self, passive: &SkillRecord, slide: &SkillRecord) -> bool {
        let link = &passive.manifest["live_passive"];
        passive.key() == PASSIVE
            && slide.key() == SLIDE
            && link["kind"] == "visual_begin"
            && link["seq"] == self.visual_seq
            && link["sha256"] == slide.manifest["observation"]["sha256"]
    }

    pub(super) fn preflight(&self, w: &World, key: SkillKey) -> Result<(), &'static str> {
        if key != SLIDE || w.actor().passives.get(&PASSIVE.id) != Some(&1) {
            return Err("preset");
        }
        for (name, count) in [(ROOT, 8), (CHILD, 6)] {
            let m = w.library().motion(key, name, 1.).ok_or("missingMotion")?;
            if m.clock.path != name
                || m.clock.frames.len() != count
                || !m
                    .clock
                    .frames
                    .iter()
                    .enumerate()
                    .all(|(i, f)| f.start_ms == 40. * i as f64 && f.end_ms == 40. * (i + 1) as f64)
            {
                return Err("missingFrame");
            }
        }
        Ok(())
    }

    pub(super) fn schedule(&self, w: &World, t: &Track, out: &mut Vec<Command>) {
        let start = w.now() + self.at;
        let mut flash = Effect::new(ROOT).rate(1.).depth(self.depth);
        flash.offset = self.pos;
        flash.group = Some(PASSIVE.id);
        flash.life = Some(self.ms);
        // Keep the exit pose even if a new input moves the actor. A delayed
        // update must not advance the independent release deadline.
        out.push(Command::Schedule(
            start,
            vec![Command::EffectAt(t.pose, flash)],
        ));
        out.push(Command::Schedule(
            start + self.ms,
            vec![Command::ClearLayers(Some(PASSIVE.id))],
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_catalog::six_profession_catalog;
    use serde_json::json;

    #[test]
    fn the_closing_flash_needs_the_correct_exit_allocation_and_owner() {
        let catalog = six_profession_catalog();
        let input = catalog.find(SLIDE).unwrap();
        let passive = catalog.find(PASSIVE).unwrap();
        let original = Cast::decode_in(input, 0, catalog).unwrap();
        let flash = original.slide_exit.as_ref().unwrap();
        assert!(flash.demonstrates(passive, input));
        let mut other = passive.clone();
        other.manifest["live_passive"]["sha256"] = json!("0".repeat(64));
        assert!(!flash.demonstrates(&other, input));
        for (key, bad) in [
            ("child_layer", json!(10000)),
            ("child_motion", json!(ROOT)),
            ("pos", json!([0, 0, 0])),
            ("exit_seq", json!(flash.visual_seq)),
            ("release_seq", json!(flash.release_seq + 1)),
            ("release_us", json!(flash.register_us - 1)),
            ("sprite_us", json!(flash.frame_us[1])),
            ("ms", json!(flash.ms + 5.)),
            ("at", json!(0.)),
        ] {
            let mut changed = input.clone();
            changed.manifest["live"]["slide_exit"][key] = bad;
            assert!(Cast::decode_in(&changed, 0, catalog).is_err(), "{key}");
        }
        let mut changed = input.clone();
        changed.manifest["observation"]["slide_exit"]["actor_seq"] = json!(1);
        assert!(Cast::decode_in(&changed, 0, catalog).is_err());
        let mut changed = input.clone();
        changed.manifest["live"]["stages"][1]["fx"][0]["motion"] = json!(CHILD);
        assert!(Cast::decode_in(&changed, 0, catalog).is_err());
    }
}
