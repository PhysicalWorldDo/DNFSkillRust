//! RX-60 borrows one existing HS-1 slot. The two passive_after tracks
//! describe its appearance only. The original 22214 owns the collision.
use super::{Controller, Delegated, Object};
use dnf_catalog::{SkillCatalog, SkillKey, SkillKind, SkillRecord};
use dnf_sim::{
    rule::{Command, Request},
    world::{BAG_HULL, World},
};
use serde::Deserialize;

pub(super) const KEY: SkillKey = SkillKey::new(2, 3, 264);
const OWNER: SkillKey = SkillKey::new(2, 3, 119);
const HAPPY: &str =
    "passiveobject/character/gunner/animation/hs1/lv95passive/hs-1_3rd_04_happy_body.ani";
const HOLOGRAM: &str =
    "passiveobject/character/gunner/animation/hs1/lv95passive/hs-1_3rd_08_hologram_body.ani";
const TIMER: &str = "passiveobject/common/animation/fireexplosion.ani";
const ATTACK: &str = "passiveobject/character/gunner/attackinfo/rx78explosion.atk";

/// Both assistants can be selected with the same input duration. Keep
/// the observed default and empty-room routes reproducible. The only
/// rear-facing placement used the high assistant at local (180, 10).
pub(super) fn alternate(w: &World, empty: bool) -> bool {
    !empty && (w.actor().pose.dir < 0 || w.seed() % 2 == 1)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Hs1 {
    owner: u32,
    level: u32,
    object: u32,
    unit: u64,
    token: u64,
    parent_unit: u64,
    child_unit: u64,
    notify_seq: u64,
    enter_seq: u64,
    call_seq: u64,
    key_seq: u64,
    request_seq: u64,
    return_seq: u64,
    registration: u64,
    restore_seq: u64,
    end_seq: u64,
    slot: usize,
    pos: [i32; 3],
    direction: i32,
    empty: bool,
    enter: f64,
    restore: f64,
    end: f64,
    body: [Phase; 2],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Phase {
    state: u32,
    motion: String,
    at: f64,
    ms: f64,
    rate: f64,
    frames: Vec<(f64, u32)>,
    positions: Vec<(f64, i32, i32, i32)>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Device<'a> {
    kind: &'a str,
    skill: u32,
    input_seq: u64,
    notify_seq: u64,
    notify_ms: f64,
    seq: u64,
    registrations: [u64; 1],
    releases: [u64; 1],
}

impl Hs1 {
    pub(super) fn valid(
        &self,
        s: &SkillRecord,
        d: &Delegated,
        catalog: &SkillCatalog,
        empty: bool,
    ) -> bool {
        let (Some(owner), [child]) = (catalog.find(OWNER), d.objects.as_slice()) else {
            return false;
        };
        let obs = &s.manifest["observation"];
        let obs = if empty { &obs["empty"] } else { obs };
        let Ok(proof) = Device::deserialize(&obs["device"]) else {
            return false;
        };
        let chain = [
            proof.input_seq,
            self.notify_seq,
            self.enter_seq,
            self.call_seq,
            self.key_seq,
            self.request_seq,
            self.return_seq,
            self.registration,
            self.restore_seq,
            self.end_seq,
            proof.registrations[0],
            proof.releases[0],
        ];
        s.key() == KEY
            && s.kind == SkillKind::Active
            && !s.is_legacy()
            && !s.is_linked_active()
            && s.path == "skill/gunner/robotrx60.skl"
            && s.action == Some(133)
            && s.learned_level() == Some(43)
            && s.manifest["route"] == "controller"
            && s.manifest["live"].is_object()
            && (!empty || s.manifest["live"]["empty"].is_object())
            && s.controls().selected == 0
            && s.controls().tags.len() == 1
            && !owner.is_legacy()
            && owner.kind == SkillKind::Passive
            && owner.manifest["route"] == "passive"
            && owner.action == Some(64)
            && owner.path == "skill/gunner/hs1.skl"
            && owner.learned_level() == Some(14)
            && owner.objects.contains(&self.object)
            && matches!(
                d.controller,
                Controller::Passive {
                    passive: 119,
                    level: 14
                }
            )
            && d.summon_visuals.is_empty()
            && d.rx_visuals.is_empty()
            && d.chaser.is_none()
            && (self.owner, self.level, self.object) == (119, 14, 25700)
            && self.direction == 1
            && self.empty == empty
            && obs["op"] == "cast"
            && proof.kind == "passive_call"
            && proof.skill == self.owner
            && proof.notify_seq == d.notify_seq
            && d.notify_seq == self.notify_seq
            && (0. ..self.enter).contains(&proof.notify_ms)
            && proof.seq == self.key_seq
            && chain[0] > 0
            && chain.is_sorted_by(|a, b| a < b)
            && self.token > 0
            && self.unit > 0
            && self.unit < self.parent_unit
            && self.parent_unit < self.child_unit
            && self.valid_body(child)
    }

    fn valid_body(&self, child: &Object) -> bool {
        // At the slower update cadence the first *after* sample has
        // already moved. Never snap it back to the idle position.
        let (home, landing, count, coarse) = match (self.empty, self.slot, self.pos) {
            (false, 1, [-55, -10, 81]) => ([-55, -10, 81], [160, -10], [35, 144], false),
            (false, 0, [47, -10, 101]) => ([45, -10, 101], [180, 10], [8, 37], true),
            (true, 1, [-51, -10, 83]) => ([-55, -10, 81], [160, -10], [8, 42], true),
            _ => return false,
        };
        let (interval, outward, inward) = if coarse {
            (30., [45, 5, 22], [13, 3, 5])
        } else {
            (20., [20, 3, 10], [6, 2, 2])
        };
        let [out, back] = &self.body;
        let [x, y] = landing;
        let [ox, oy, oz] = self.pos;
        let [hx, hy, hz] = home;
        if self.enter <= 0.
            || self.enter >= interval
            || self.end >= 1850.
            || !(260. ..310.).contains(&out.ms)
            || !(1480. ..1520.).contains(&back.ms)
            || !out.valid(8, HAPPY, self.enter, self.restore, 2, interval)
            || !back.valid(2, HOLOGRAM, self.restore, self.end, 21, interval)
            || [out.positions.len(), back.positions.len()] != count
            || out.positions[0] != (0., ox, oy, oz)
            || back.positions[0] != (0., x, y, 190)
            || !collision(child, x, y, self.end)
        {
            return false;
        }
        let (_, ax, ay, az) = out.positions[count[0] - 1];
        let (_, bx, by, bz) = back.positions[count[1] - 1];
        (ax, ay, az) == (x, y, 190)
            && (bx, by) == (hx, hy)
            && bz.abs_diff(hz) <= 1
            && out.positions.windows(2).all(|p| {
                let [(t, a, b, c), (u, d, e, f)] = [p[0], p[1]];
                u - t <= interval
                    && (0..=outward[0]).contains(&(d - a))
                    && (0..=outward[1]).contains(&(e - b))
                    && (0..=outward[2]).contains(&(f - c))
            })
            && back.positions.windows(2).all(|p| {
                let [(t, a, b, c), (u, d, e, f)] = [p[0], p[1]];
                u - t <= 250.
                    && (0..=inward[0]).contains(&(a - d))
                    && (0..=inward[1]).contains(&(b - e))
                    && (f - c).abs() <= inward[2]
                    && (hz - 1..=190).contains(&f)
            })
    }

    pub(super) fn commands(
        &self,
        w: &World,
        r: Request,
        empty: bool,
    ) -> Result<Vec<Command>, &'static str> {
        let actor = w.actor();
        let p = actor.pose;
        let now = w.now();
        if r.key != KEY
            || r.level != 43
            || r.variant != 0
            || r.linked
            || r.finish
            || actor.passives.get(&KEY.id) != Some(&43)
            || actor.passives.get(&OWNER.id) != Some(&14)
            || !(p.dir == self.direction || p.dir == -1 && !empty)
            || p.z != 0.
            || actor.gait.moving()
            || w.active().is_some()
            || now < w.var("liveHS1End")
            || w.objects()
                .iter()
                .any(|o| o.track.object == Some(self.object))
        {
            return Err("hs1Preset");
        }
        match w.targets() {
            [] if empty && self.empty => {}
            [t] if !empty
                && !self.empty
                && t.fixed
                && t.hp > 0
                && t.hurt() == BAG_HULL
                && [t.pose.x - p.x, t.pose.y - p.y, t.pose.z - p.z] == [100., 0., 0.] => {}
            _ => return Err("hs1Target"),
        }
        for (path, count) in [(HAPPY, 6), (HOLOGRAM, 44)] {
            let clip = w
                .library()
                .motion(KEY, path, 1.)
                .ok_or("missingMotion")?
                .clock;
            if clip.path != path || clip.frames.len() != count {
                return Err("missingFrame");
            }
            let mut end = 0.;
            for (i, frame) in clip.frames.iter().enumerate() {
                let start = end;
                end += match (path, i) {
                    (HAPPY, _) => 140.,
                    (_, 0..6) => 60.,
                    (_, 6..41) => 80.,
                    _ => 100.,
                };
                if frame.frame != i as i32 || frame.start_ms != start || frame.end_ms != end {
                    return Err("missingFrame");
                }
            }
            if clip.duration_ms != end {
                return Err("missingFrame");
            }
            if !w.library().has_image(KEY, path) {
                return Err("missingImage");
            }
        }
        Ok(vec![
            Command::Set("liveHS1Start", now),
            Command::Set("liveHS1End", now + self.end),
            Command::Set("liveHS1X", p.x),
            Command::Set("liveHS1Y", p.y),
            Command::Set("liveHS1Z", p.z),
            Command::Set("liveHS1Dir", f64::from(p.dir)),
            Command::Set("liveHS1Empty", if empty { 1. } else { 0. }),
        ])
    }
}

impl Phase {
    fn valid(
        &self,
        state: u32,
        motion: &str,
        at: f64,
        end: f64,
        count: usize,
        interval: f64,
    ) -> bool {
        self.state == state
            && self.motion == motion
            && self.rate == 100.
            && self.at == at
            && (self.at + self.ms - end).abs() < 0.0001
            && self.frames.len() == count
            && self.frames[0].0 == 0.
            && self.frames.iter().enumerate().all(|(i, &(t, frame))| {
                let expected = match state {
                    8 => 140 * i,
                    _ => 60 * i.min(6) + 80 * i.saturating_sub(6),
                };
                frame == i as u32
                    && (t - expected as f64).abs() < interval
                    && t < self.frames.get(i + 1).map_or(self.ms, |row| row.0)
            })
            && self.positions.first().is_some_and(|p| p.0 == 0.)
            && self.positions.iter().all(|&(t, x, y, z)| {
                (0. ..self.ms).contains(&t)
                    && (-55..=180).contains(&x)
                    && (-10..=10).contains(&y)
                    && (80..=190).contains(&z)
            })
            && self.positions.windows(2).all(|p| {
                let [(t, a, b, c), (u, d, e, f)] = [p[0], p[1]];
                t < u && (a, b, c) != (d, e, f)
            })
    }
}

fn collision(obj: &Object, x: i32, y: i32, end: f64) -> bool {
    let layer = &obj.layer;
    let (Some(life), [hit]) = (layer.ms, obj.attacks.as_slice()) else {
        return false;
    };
    obj.id == 22214
        && layer.motion == TIMER
        && layer.rate == Some(100.)
        && layer.scale.unwrap_or(1.) == 1.
        && !layer.follow
        && !layer.reverse
        && !layer.target
        && !layer.on_hit
        && layer.pos == [f64::from(x), f64::from(y), 30.]
        && layer.at > end
        && obj.velocity == [0.; 3]
        && obj.path.is_empty()
        && obj.motion_end.is_none()
        && obj.fx.is_empty()
        && !obj.hit_end
        && !obj.exclude_hit
        && hit.slot == ATTACK
        && hit.object_slot.is_none()
        && (0. ..life).contains(&hit.at)
        && hit.end == Some(life)
        && hit.area.map(|area| area.map(|x| x as f32))
            == Some([-164.45, -101.2, -126.5, 328.9, 202.4, 253.])
        && hit.windows.is_empty()
        && hit.pulses.unwrap_or(1) == 1
        && !hit.grab
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_catalog::{Controls, six_profession_catalog};
    use dnf_sim::{
        Clip, ClipFrame, Pose,
        media::{AttackTable, Library, Motion, Sound},
        rule::{Plan, Rules},
        world::{Actor, Settings, Target},
    };
    use serde_json::{Value, json};
    use std::sync::Arc;

    // Synthetic keys test the two independent clocks without a local ANI pack.
    fn track(empty: bool) -> Value {
        let (x, z, y, end_x, end_z, n) = if empty {
            (-51, 83, -10, 160, 81, 42)
        } else {
            (47, 101, 10, 180, 101, 37)
        };
        let home = if empty { -55 } else { 45 };
        let out: Vec<_> = (0..8)
            .map(|i| {
                [
                    i * 20,
                    x + (end_x - x) * i / 7,
                    -10 + (y + 10) * i / 7,
                    z + (190 - z) * i / 7,
                ]
            })
            .collect();
        let back: Vec<_> = (0..n)
            .map(|i| {
                [
                    i * 32,
                    end_x - (end_x - home) * i / (n - 1),
                    y - (y + 10) * i / (n - 1),
                    190 - (190 - end_z) * i / (n - 1),
                ]
            })
            .collect();
        let frames: Vec<_> = (0..21)
            .map(|i| [60 * i.min(6) + 80 * (i - 6_i32).max(0), i])
            .collect();
        json!({"owner":119,"level":14,"object":25700,"unit":20,"token":100,
            "parent_unit":22,"child_unit":23,"notify_seq":3,"enter_seq":4,"call_seq":5,
            "key_seq":6,"request_seq":7,"return_seq":8,"registration":9,
            "restore_seq":10,"end_seq":11,"slot":usize::from(empty),"pos":[x,-10,z],
            "direction":1,"empty":empty,"enter":23,"restore":318,"end":1832,
            "body":[{"state":8,"motion":HAPPY,"at":23,"ms":295,"rate":100,
                "frames":[[0,0],[140,1]],"positions":out},
                {"state":2,"motion":HOLOGRAM,"at":318,"ms":1514,"rate":100,
                "frames":frames,"positions":back}]})
    }

    fn fixture(empty: bool) -> (SkillRecord, Delegated) {
        let mut s = six_profession_catalog().find(KEY).unwrap().clone();
        s.registration.as_mut().unwrap().controls = Some(Controls {
            tags: vec!["test".into()],
            ..Default::default()
        });
        let receipt = json!({"op":"cast","device":{"kind":"passive_call","skill":119,
            "input_seq":2,"notify_seq":3,"notify_ms":2,"seq":6,"registrations":[12],"releases":[13]}});
        s.manifest["live"] = if empty {
            json!({"empty":{}})
        } else {
            json!({})
        };
        s.manifest["observation"] = if empty {
            json!({"empty":receipt})
        } else {
            receipt
        };
        let pos = if empty { [160, -10, 30] } else { [180, 10, 30] };
        let mut d: Delegated = serde_json::from_value(json!({"passive":119,"notify_seq":3,
            "objects":[{"id":22214,"pos":pos,"rate":100,"at":7300,"ms":410,"motion":TIMER,
                "attacks":[{"slot":ATTACK,"at":4,"end":410,"box":[-164.45,-101.2,-126.5,328.9,202.4,253]}]}]}))
        .unwrap();
        d.controller = Controller::Passive {
            passive: 119,
            level: 14,
        };
        (s, d)
    }

    #[test]
    fn validates_the_selected_slot_and_two_independent_tracks() {
        for empty in [false, true] {
            let (s, d) = fixture(empty);
            let check = |v: &Value| {
                Hs1::deserialize(v).is_ok_and(|h| h.valid(&s, &d, six_profession_catalog(), empty))
            };
            assert!(check(&track(empty)));
            assert!(!check(&track(!empty)));
            for (path, value) in [
                ("/owner", json!(120)),
                ("/slot", json!(2)),
                ("/token", json!(0)),
                ("/child_unit", json!(22)),
                ("/key_seq", json!(7)),
                ("/registration", json!(10)),
                ("/pos/0", json!(45)),
                ("/direction", json!(-1)),
                ("/end", json!(1831)),
                ("/body/0/at", json!(24)),
                ("/body/0/motion", json!(HOLOGRAM)),
                ("/body/0/positions/1/0", json!(0)),
                ("/body/0/positions/1/1", json!(i32::MAX)),
                ("/body/0/frames/1/0", json!(1200)),
                ("/body/1/frames/20/1", json!(21)),
                ("/body/1/positions/0/3", json!(189)),
                ("/body/1/rate", json!(101)),
            ] {
                let mut v = track(empty);
                *v.pointer_mut(path).unwrap() = value;
                assert!(!check(&v), "{path}");
            }
            let mut forged = track(empty);
            forged["attacks"] = json!([]);
            assert!(!check(&forged));
        }
    }

    #[test]
    fn cannot_borrow_a_different_passive_receipt_or_timer() {
        let h = Hs1::deserialize(track(false)).unwrap();
        let valid = |s: &SkillRecord, d: &Delegated| h.valid(s, d, six_profession_catalog(), false);
        let (mut s, mut d) = fixture(false);
        assert!(valid(&s, &d));
        s.manifest["observation"]["device"]["seq"] = json!(7);
        assert!(!valid(&s, &d));
        let (s, _) = fixture(false);
        d.objects[0].layer.pos[0] = 160.;
        assert!(!valid(&s, &d));
        let (_, mut d) = fixture(false);
        d.controller = Controller::Passive {
            passive: 119,
            level: 13,
        };
        assert!(!valid(&s, &d));
    }

    struct Room(&'static str);
    impl Rules for Room {
        fn prepare(&self, _: &World, _: Request) -> Result<Plan, &'static str> {
            unreachable!()
        }
    }
    impl Library for Room {
        fn has_image(&self, _: SkillKey, name: &str) -> bool {
            self.0 != name && name != TIMER
        }
        fn motion(&self, _: SkillKey, name: &str, _: f64) -> Option<Motion> {
            let lengths = match name {
                HAPPY => vec![140.; 6],
                HOLOGRAM => [vec![60.; 6], vec![80.; 35], vec![100.; 3]].concat(),
                _ => return None,
            };
            let mut end = 0.;
            let frames = lengths
                .into_iter()
                .enumerate()
                .map(|(i, ms)| {
                    let start_ms = end;
                    end += ms;
                    ClipFrame {
                        frame: i as i32,
                        start_ms,
                        end_ms: end,
                        attack_boxes: vec![],
                        has_screen_events: false,
                    }
                })
                .collect();
            Some(Motion {
                clock: Clip::new(name, frames, false)?,
                cues: vec![],
                markers: vec![],
            })
        }
        fn table(&self, _: SkillKey, _: &str) -> Option<AttackTable> {
            None
        }
        fn object_motion(&self, _: u32, _: usize) -> Option<&str> {
            None
        }
        fn object_attack(&self, _: u32, _: usize) -> Option<&str> {
            None
        }
        fn object_cue(&self, _: u32) -> Option<&str> {
            None
        }
        fn cue(&self, _: SkillKey, _: &str, _: usize) -> Option<&str> {
            None
        }
        fn sound(&self, _: &str, _: u32) -> Option<Sound<'_>> {
            None
        }
    }

    fn settings(empty: bool) -> Settings {
        let mut actor = Actor::default();
        actor.passives.insert(KEY.id, 43);
        actor.passives.insert(OWNER.id, 14);
        let bag = Target::new(
            "bag".into(),
            Pose {
                x: actor.pose.x + 100.,
                ..actor.pose
            },
            1000,
            "lock".into(),
        );
        Settings {
            selection: Request {
                key: KEY,
                level: 43,
                variant: 0,
                linked: false,
                finish: false,
            },
            actor,
            targets: if empty { vec![] } else { vec![bag] },
            step_ms: 5.,
            update_steps: vec![],
            seed: 1,
            critical_chance: 0.,
            initial: Default::default(),
        }
    }

    #[test]
    fn input_origin_is_absolute_and_only_seven_variables_are_returned() {
        for empty in [false, true] {
            let h = Hs1::deserialize(track(empty)).unwrap();
            let mut w = World::new(Arc::new(Room("")), &Room(""), settings(empty));
            w.advance(55.);
            let commands = h.commands(&w, w.selection(), empty).unwrap();
            let p = w.actor().pose;
            let expected = [
                ("liveHS1Start", 55.),
                ("liveHS1End", 1887.),
                ("liveHS1X", p.x),
                ("liveHS1Y", p.y),
                ("liveHS1Z", p.z),
                ("liveHS1Dir", 1.),
                ("liveHS1Empty", if empty { 1. } else { 0. }),
            ];
            assert_eq!(commands.len(), expected.len());
            for (cmd, pair) in commands.iter().zip(expected) {
                assert!(matches!(cmd, Command::Set(k, v) if (*k, *v) == pair));
            }
            assert!(h.commands(&w, w.selection(), !empty).is_err());
        }
    }

    #[test]
    fn failed_preflight_does_not_start_the_excursion() {
        let h = Hs1::deserialize(track(false)).unwrap();
        for failure in ["preset", "moving", "active", "target", HAPPY, HOLOGRAM] {
            let mut s = settings(false);
            match failure {
                "preset" => {
                    s.actor.passives.remove(&119);
                }
                "moving" => s.actor.pose.z = 8.,
                "active" => {
                    s.initial.insert("liveHS1End", 10.);
                }
                "target" => s.targets[0].pose.x += 1.,
                _ => {}
            }
            let w = World::new(Arc::new(Room(failure)), &Room(""), s);
            assert!(h.commands(&w, w.selection(), false).is_err(), "{failure}");
            assert!(w.objects().is_empty() && w.effects().is_empty());
        }
    }
}
