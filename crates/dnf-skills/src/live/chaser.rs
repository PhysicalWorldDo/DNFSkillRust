//! The fresh 7142 Battle Mage has one resident chaser. Only 23003 owns
//! the attack. A successful contact lets skill 320 replenish the scene.

use super::{Controller, Delegated, Object};
use dnf_catalog::{SkillCatalog, SkillKey, SkillKind, SkillRecord};
use dnf_sim::{
    Pose,
    rule::{Command, Effect, Request, Signal},
    world::{BAG_HULL, Track, World},
};
use serde::Deserialize;

#[cfg(test)]
mod tests;

const START: &str = "passiveobject/character/mage/animation/superchaser/superchaserstart_00.ani";
const LOOP: &str = "passiveobject/character/mage/animation/superchaser/superchaserloop_00.ani";
const BURST: &str = "passiveobject/character/mage/animation/superchaser/explosiona_01.ani";
const FUSION: &str = "character/mage/effect/animation/superchaser/superchaserfusion_00.ani";
const MARKER: &str = "character/mage/effect/animation/chaser/chasertargetstart_00.ani";
const ORBS: &str = "passiveobject/character/mage/animation/evolutionchaser/";
const ATK: &str = "passiveobject/character/mage/attackinfo/superchaser.atk";
const AREA: [f64; 6] = [
    -171.599991,
    -59.9999962,
    -171.599991,
    345.599976,
    119.999992,
    327.599976,
];

pub(super) fn supports(key: SkillKey) -> bool {
    key == SkillKey::new(3, 3, 123)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Chaser {
    count: u32,
    target: [i32; 3],
    retire_seq: u64,
    retire_ms: f64,
    contact_seq: u64,
    resolution_seq: u64,
    refill_seq: u64,
    refill_controller_seq: u64,
    refill_after_hit_ms: f64,
    loop_ms: f64,
    fx_at: f64,
    fx_end: f64,
    pull: Vec<(f64, [i32; 3], u8)>,
    visuals: [Visual; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Visual {
    motion: String,
    at: f64,
    ms: f64,
    pos: [f64; 3],
    depth: i32,
    rate: u32,
}

#[derive(Deserialize)]
struct Receipt<'a> {
    kind: &'a str,
    skill: u32,
    input_seq: u64,
    notify_seq: u64,
    seq: u64,
    registrations: [u64; 1],
    releases: [u64; 1],
    visuals: [[u64; 2]; 2],
}

impl Delegated {
    pub(super) fn valid_chaser(&self, s: &SkillRecord, catalog: &SkillCatalog) -> bool {
        let (
            Some(c),
            [obj],
            Controller::Active {
                active: 123,
                controller_seq,
            },
        ) = (&self.chaser, self.objects.as_slice(), &self.controller)
        else {
            return false;
        };
        let obs = &s.manifest["observation"];
        let Ok(receipt) = Receipt::deserialize(&obs["device"]) else {
            return false;
        };
        let [[fusion, fe], [marker, me]] = receipt.visuals;
        let seq = [
            receipt.input_seq,
            receipt.notify_seq,
            receipt.registrations[0],
            receipt.seq,
            fusion,
            marker,
            c.retire_seq,
            c.contact_seq,
            c.resolution_seq,
            c.refill_seq,
            c.refill_controller_seq,
            me,
            fe,
            receipt.releases[0],
        ];
        supports(s.key())
            && s.level == 43
            && s.action == Some(190)
            && s.learned_level() == Some(43)
            && s.controls().selected == 0
            && s.controls().tags.len() == 1
            && s.manifest["route"] == "controller"
            && s.manifest["live"].is_object()
            && obs["op"] == "cast"
            && receipt.kind == "active_object"
            && receipt.skill == 123
            && self.notify_seq == receipt.notify_seq
            && *controller_seq == receipt.seq
            && seq[0] > 0
            && seq.windows(2).all(|p| p[0] < p[1])
            && self.rx_visuals.is_empty()
            && self.summon_visuals.is_empty()
            && catalog.find(SkillKey::new(3, 3, 320)).is_some_and(|o| {
                o.kind == SkillKind::Active && o.action == Some(189) && o.learned_level() == Some(1)
            })
            && c.valid(obj)
    }
}

impl Chaser {
    fn valid(&self, o: &Object) -> bool {
        let ([flight, burst], [attack], Some(life), Some(close), Some(split)) = (
            o.fx.as_slice(),
            o.attacks.as_slice(),
            o.layer.ms,
            o.attacks.first().and_then(|a| a.end),
            o.motion_end,
        ) else {
            return false;
        };
        let [fusion, marker] = &self.visuals;
        let pos = o.layer.pos;
        if !(-78. ..=-74.).contains(&pos[0]) || pos[1] != 1. || !(50. ..=56.).contains(&pos[2]) {
            return false;
        }
        // The controller's post-update fusion anchor must agree with the
        // charge trajectory to within the compiler's two-pixel simplification.
        let Some(segment) = o
            .path
            .windows(2)
            .find(|s| s[0].0 <= split && split <= s[1].0)
        else {
            return false;
        };
        let (a, b) = (segment[0], segment[1]);
        let fraction = (split - a.0) / (b.0 - a.0);
        let spot = fusion.pos;
        let Some((_, last)) = o.path.last() else {
            return false;
        };
        let first = self.pull.first();
        self.count == 1
            && self.target == [100, 0, 0]
            && (150. ..=160.).contains(&self.retire_ms)
            && (0. ..=8.5).contains(&self.refill_after_hit_ms)
            && self.refill_after_hit_ms > 0.
            && (300. ..=309.).contains(&self.loop_ms)
            && (120. ..=129.).contains(&self.fx_at)
            && (680. ..=694.).contains(&self.fx_end)
            && first.is_some_and(|&(t, p, f)| {
                t == 0. && matches!(p, [-30, 5, 61 | 62] | [-29, 5, 63]) && matches!(f, 6 | 7)
            })
            && self.pull.last().is_some_and(|&(t, p, f)| {
                t < self.retire_ms && t >= 145. && p == [-60, 0, 70] && f == 2
            })
            && self.pull.windows(2).all(|v| v[1].0 > v[0].0 && v[1].2 <= 2)
            && self.pull.iter().all(|&(_, [x, y, z], _)| {
                (-60..=-29).contains(&x) && (0..=5).contains(&y) && (60..=70).contains(&z)
            })
            && o.id == 23003
            && o.layer.motion == START
            && o.layer.rate == Some(320.)
            && !o.layer.follow
            && !o.layer.reverse
            && !o.layer.target
            && !o.hit_end
            && !o.exclude_hit
            && o.layer.scale.is_none()
            && (0. ..=4.2).contains(&o.layer.at)
            && (1400. ..=1420.).contains(&life)
            && (140. ..=151.).contains(&split)
            && [pos[0] + last[0], pos[1] + last[1], pos[2] + last[2]] == [100., 1., 111.]
            && o.path.iter().all(|(ms, [x, y, z])| {
                (*ms < life)
                    && *y == 0.
                    && (0. ..=last[0]).contains(x)
                    && (0. ..=last[2]).contains(z)
            })
            && [flight, burst].iter().all(|l| {
                l.follow && !l.reverse && !l.on_hit && l.pos == [0.; 3] && l.rate == Some(100.)
            })
            && flight.motion == LOOP
            && flight.scale.is_none()
            && flight.at == split
            && burst.motion == BURST
            && burst.scale == Some(1.19999993)
            && (290. ..=310.).contains(&(burst.at - split))
            && flight
                .ms
                .is_some_and(|t| (t + split - burst.at).abs() < 1e-5)
            && burst.ms.is_some_and(|t| (t + burst.at - life).abs() < 1e-5)
            && attack.slot == ATK
            && attack.object_slot.is_none()
            && attack.area == Some(AREA)
            && attack.windows.is_empty()
            && attack.pulses.is_none()
            && !attack.grab
            && attack.pause == 0.
            && attack.stagger == Some(3.)
            && (burst.at..=burst.at + 8.5).contains(&attack.at)
            && (235. ..=250.).contains(&(close - attack.at))
            && fusion.motion == FUSION
            && matches!(spot, [-61. | -62., 1., 68. | 69.])
            && (0..3)
                .all(|i| (pos[i] + a.1[i] + fraction * (b.1[i] - a.1[i]) - spot[i]).abs() <= 2.)
            && (718. ..=733.).contains(&fusion.ms)
            && marker.motion == MARKER
            && marker.pos == [100., 0., 111.]
            && (379. ..=390.).contains(&marker.ms)
            && fusion.at <= marker.at
            && self.visuals.iter().all(|v| {
                v.depth == 1 && v.rate == 100 && (0. ..=2.).contains(&(v.at - o.layer.at - split))
            })
    }

    pub(super) fn prepare(
        &self,
        w: &World,
        r: Request,
        out: &mut Vec<Command>,
    ) -> Result<(), &'static str> {
        let actor = w.actor();
        let p = actor.pose;
        if r.variant != 0
            || actor.passives.get(&123) != Some(&43)
            || actor.passives.get(&320) != Some(&1)
        {
            return Err("preset");
        }
        // Only the initial one-orb trial is measured. Other preceding
        // attacks can leave three or more units instead of the idle one.
        if w.last_cast().is_some()
            || w.flag("liveChaser")
            || actor.gait.moving()
            || p.z != 0.
            || p.dir != 1
        {
            return Err("chaserPreset");
        }
        let [target] = w.targets() else {
            return Err("missingTarget");
        };
        if !target.fixed
            || target.hp <= 0
            || target.hurt() != BAG_HULL
            || [
                target.pose.x - p.x,
                target.pose.y - p.y,
                target.pose.z - p.z,
            ] != [100., 0., 0.]
        {
            return Err("chaserTarget");
        }
        let now = w.now();
        for name in [
            "evolutionchaserstart01_00.ani",
            "evolutionchaserstart01_03.ani",
            "evolutionchaserloop_02.ani",
        ] {
            if !w.library().has_image(r.key, &format!("{ORBS}{name}")) {
                return Err("missingImage");
            }
        }
        for name in [START, LOOP, BURST, FUSION, MARKER] {
            if !w.library().has_image(r.key, name) || w.library().motion(r.key, name, 1.).is_none()
            {
                return Err("missingImage");
            }
        }
        out.extend([
            Command::Set("liveChaser", 1.),
            Command::Set("liveChaserStart", now),
            Command::Set("liveChaserEnd", self.retire_ms),
            Command::Set("liveChaserX", p.x),
            Command::Set("liveChaserY", p.y),
            Command::Set("liveChaserZ", p.z),
            Command::Set("liveChaserDir", f64::from(p.dir)),
            Command::Set("liveChaserBorn", -1.),
            Command::Set("liveChaserLoop", self.loop_ms),
            Command::Set("liveChaserFx", self.fx_at),
            Command::Set("liveChaserFxEnd", self.fx_end),
        ]);
        for &(at, [x, y, z], frame) in &self.pull {
            let ball = vec![
                Command::Set("liveChaserBallX", f64::from(x)),
                Command::Set("liveChaserBallY", f64::from(y)),
                Command::Set("liveChaserBallZ", f64::from(z)),
                Command::Set("liveChaserFrame", f64::from(frame)),
            ];
            if at == 0. {
                out.extend(ball)
            } else {
                out.push(Command::Schedule(now + at, ball))
            }
        }
        // These two effects belong to the controller. Neither follows the
        // projectile as it accelerates toward the marked position.
        for (i, v) in self.visuals.iter().enumerate() {
            let pose = Pose {
                x: p.x + v.pos[0],
                y: p.y + v.pos[1],
                z: p.z + v.pos[2],
                ..p
            };
            let mut fx = Effect::new(&v.motion).depth(v.depth);
            fx.group = Some(i as u32 + 1);
            fx.life = Some(v.ms);
            out.push(Command::Schedule(
                now + v.at,
                vec![Command::EffectAt(pose, fx)],
            ));
            out.push(Command::Schedule(
                now + v.at + v.ms,
                vec![Command::ClearLayers(Some(i as u32 + 1))],
            ));
        }
        Ok(())
    }

    pub(super) fn contact(&self, w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
        if s == Signal::Contact(0) && t.object == Some(23003) && w.var("liveChaserBorn") < 0. {
            out.push(Command::Set(
                "liveChaserBorn",
                w.now() + self.refill_after_hit_ms,
            ));
        }
    }
}
