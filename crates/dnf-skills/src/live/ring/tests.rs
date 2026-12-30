//! Constructed clocks and bindings for the autonomous route.
use super::*;
use crate::live::{Cast, needs_rule};
use dnf_sim::{
    Clip, ClipFrame,
    media::{AttackTable, Library, Motion, Sound},
    rule::{Plan, Rules},
    world::{Actor, EventKind, Settings, Target},
};
use serde_json::json;
use std::sync::{Arc, LazyLock};

static CATALOG: LazyLock<SkillCatalog> = LazyLock::new(|| {
    let mut skills = Vec::new();
    for (id, ..) in SOURCES {
        skills.push(
            json!({"skill":id,"name":"link","kind":"active","action":null,
            "level":2,"required":1,"maximum":10,"path":"linked.skl",
            "manifest":{"route":"no-cast-route","preset":"learned"}}),
        );
    }
    skills.push(
        json!({"skill":310,"name":"ring","kind":"active","action":113,
        "level":1,"required":1,"maximum":1,"path":"ring.skl",
        "manifest":{"route":"controller","preset":"learned"},
        "controls":{"tags":["ring"],"selected":0,"speed":100,"notes":["test"]}}),
    );
    let batch = json!({"schema":1,"source":"test fixture","professions":[
        {"job":3,"branch":2,"slug":"test-mage","name":"mage","skills":skills}
    ]});
    dnf_catalog::legacy_catalog()
        .clone()
        .with_extensions(&[("test", &batch.to_string())])
        .unwrap()
});

fn record() -> SkillRecord {
    let mut s = CATALOG.find_text("3:2:310").unwrap().clone();
    let mut circles = vec![];
    let mut registrations = vec![];
    for (i, (source, template, family, z)) in SOURCES.into_iter().enumerate() {
        let born = 100 + 5 * i;
        let placed = 900 - 5 * i;
        let registration = 400 - i;
        registrations.push(registration);
        let layers = if family.is_empty() {
            vec![
                json!({"motion":format!("{CIRCLE}back.ani"),"rate":100,"depth":-100,
                "at":born,"ms":1600}),
                json!({"motion":format!("{CIRCLE}front.ani"),
                "rate":100,"depth":100,"at":born,"ms":1600}),
            ]
        } else {
            vec![]
        };
        let motion = if family.is_empty() {
            format!("{CIRCLE}.ani")
        } else {
            format!("monster/spirit/mage{family}spirit/animation/summon.ani")
        };
        circles.push(
            json!({"source":source,"level":2,"notify_seq":100+i,"id":48024,
            "unit":2000+i,"born_at":born,"at":born,"ms":1600,"motion":motion,"rate":100,
            "frame":usize::from(matches!(source,21..=24)),"layers":layers,
            "summon":{"template":template,"unit":4000+i,"registration":registration,
                "at":placed-1,"placed_at":placed,"pos":[250,50,z],"reverse":false}}),
        );
    }
    s.manifest["live"] = json!({"key":"3:2:310","level":1,"action":113,"stages":[],"mp":15,
        "ring":{"notify_seq":4,"pos":[250,50,0],"reverse":false,"circles":circles,
          "effect":{"motion":format!("{ROOT}01.ani"),"rate":100,"depth":1,"at":4,"ms":1260}}});
    s.manifest["observation"] = json!({"ring":{"body_action":null,"anchor_seq":1,"check_seq":3,
        "notify_seq":4,"marker_seq":5,"visual_seq":6,"release_seq":430,"end_seq":500,
        "cutoff_ms":2200,"registrations":registrations,"later_submissions":0}});
    s
}

struct Scripts(&'static str);
impl Library for Scripts {
    fn has_image(&self, _: SkillKey, name: &str) -> bool {
        !name.is_empty() && !name.ends_with(self.0)
    }
    fn motion(&self, _: SkillKey, name: &str, _: f64) -> Option<Motion> {
        if name.is_empty() {
            return None;
        }
        let mut delays = if name.contains("higherspirit") {
            vec![500.; 2]
        } else if name.starts_with("monster/") {
            let n = if name.contains("dark") {
                8
            } else if name.contains("fire") {
                11
            } else {
                9
            };
            let mut times = vec![100.; n + 1];
            times[0] = 0.;
            times
        } else if name.starts_with(CIRCLE) {
            vec![80.; 20]
        } else {
            vec![
                60.;
                if name.ends_with("01.ani") {
                    21
                } else if name.ends_with("02.ani") {
                    14
                } else {
                    8
                }
            ]
        };
        if self.0 == "truncated" && name.contains("magewaterspirit/") {
            delays.pop();
        }
        let mut t = 0.;
        let frames = delays
            .into_iter()
            .enumerate()
            .map(|(i, ms)| {
                let start_ms = t;
                t += ms;
                ClipFrame {
                    frame: i as i32,
                    start_ms,
                    end_ms: t,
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

struct Trial(SkillRecord, Cast);
impl Rules for Trial {
    fn training_defaults(&self, _: SkillKey) -> bool {
        false
    }
    fn prepare(&self, w: &World, r: Request) -> Result<Plan, &'static str> {
        self.1.prepare(w, r, &self.0)
    }
    fn event(&self, w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
        if needs_rule(t, s) {
            self.1.event(w, t, s, out);
        }
    }
}

static TRIAL: LazyLock<Trial> = LazyLock::new(|| {
    let s = record();
    let cast = Cast::decode_in(&s, 0, &CATALOG).unwrap();
    Trial(s, cast)
});

fn settings(dir: i32) -> Settings {
    let mut actor = Actor::default();
    actor.pose.dir = dir;
    actor.passives.insert(310, 1);
    for (skill, ..) in SOURCES {
        actor.passives.insert(skill, 2);
    }
    let target = Target::new(
        "bag".into(),
        Pose {
            x: actor.pose.x + 100. * f64::from(dir),
            ..actor.pose
        },
        120,
        "bag".into(),
    );
    Settings {
        selection: Request {
            key: SkillKey::new(3, 2, 310),
            level: 1,
            variant: 0,
            linked: false,
            finish: false,
        },
        actor,
        targets: vec![target],
        step_ms: 5.,
        update_steps: vec![],
        seed: 1,
        critical_chance: 0.,
        initial: Default::default(),
    }
}

#[test]
fn body_stays_idle_and_preparations_retire_without_removing_the_summons() {
    for dir in [1, -1] {
        let mut w = World::new(Arc::new(Scripts("none")), &*TRIAL, settings(dir));
        w.advance(100.);
        let pose = w.actor().pose;
        assert!(w.input("A", true));
        assert!(w.active().is_none());
        assert_eq!(w.actor().mp, 9985);
        assert_eq!(w.last_cast().unwrap().2, Some("autonomous"));
        w.advance(5.);
        assert_eq!(w.effects().len(), 1);
        let x = pose.x + 250. * f64::from(dir);
        assert_eq!(w.effects()[0].track.pose.x, x);
        assert!(w.input(if dir > 0 { "left" } else { "right" }, true));
        w.advance(175.);
        assert_eq!(w.objects().len(), 15);
        assert_eq!(w.effects().len(), 15);
        assert_ne!(w.actor().pose.x, pose.x);
        for (i, o) in w.objects().iter().enumerate() {
            let t = &o.track;
            assert_eq!(t.object, Some(PREPARATION));
            assert_eq!((t.pose.x, t.pose.y, t.pose.dir), (x, pose.y + 50., dir));
            let first = w.events().iter().find_map(|e| match e.kind {
                EventKind::Frame { frame } if e.entity == t.origin.entity => Some(frame),
                _ => None,
            });
            let start = i32::from(matches!(SOURCES[i].0, 21..=24));
            assert_eq!(first, Some(start));
            assert_eq!(t.frame, if i == 0 { 1 } else { start });
        }
        w.advance(650.);
        assert_eq!(w.objects().len(), 16);
        assert_eq!(w.objects().last().unwrap().track.object, Some(900));
        w.advance(3000.);
        assert!(w.effects().is_empty());
        assert_eq!(w.objects().len(), 15);
        for (o, (_, id, _, z)) in w.objects().iter().zip(SOURCES.into_iter().rev()) {
            assert!(o.hidden && o.track.stage.summon && o.track.strike().is_none());
            assert_eq!(o.track.object, Some(id));
            assert_eq!(
                (o.track.pose.x, o.track.pose.y, o.track.pose.z),
                (x, pose.y + 50., z)
            );
        }
        let mut counts = [0; 5];
        for e in w.events() {
            match e.kind {
                EventKind::Register {
                    object: PREPARATION,
                    ..
                } => counts[0] += 1,
                EventKind::Remove {
                    object: PREPARATION,
                } => counts[1] += 1,
                EventKind::Summon { .. } => counts[2] += 1,
                EventKind::FxCreate { .. } => counts[3] += 1,
                EventKind::FxRelease { .. } => counts[4] += 1,
                EventKind::Motion { .. }
                | EventKind::Missing { .. }
                | EventKind::Write { .. }
                | EventKind::Accept { .. }
                | EventKind::Remove { .. }
                | EventKind::Register { .. } => panic!("unexpected {:?}", e.kind),
                _ => {}
            }
        }
        assert_eq!(counts, [15; 5]);
    }
}

#[test]
fn fractional_registrations_do_not_round_the_same_lifetime_twice() {
    static FRACTIONAL: LazyLock<Trial> = LazyLock::new(|| {
        let mut s = record();
        let ring = &mut s.manifest["live"]["ring"];
        ring["effect"]["at"] = json!(1.25);
        ring["effect"]["ms"] = json!(1261.25);
        let first = &mut ring["circles"][0];
        first["born_at"] = json!(100.125);
        first["at"] = json!(100.25);
        first["ms"] = json!(1600.5);
        for layer in first["layers"].as_array_mut().unwrap() {
            layer["at"] = json!(100.25);
            layer["ms"] = json!(1600.5);
        }
        let cast = Cast::decode_in(&s, 0, &CATALOG).unwrap();
        Trial(s, cast)
    });
    let mut w = World::new(Arc::new(Scripts("none")), &*FRACTIONAL, settings(1));
    w.advance(55.);
    assert!(w.input("A", true));
    w.advance(1260.);
    assert_eq!(w.effects().len(), 15);
    w.advance(5.);
    assert_eq!(w.effects().len(), 14);
    w.advance(435.);
    assert_eq!((w.objects().len(), w.effects().len()), (30, 14));
    w.advance(5.);
    // Observed end 1700.75 ms and the second end at exactly 1705 ms
    // must both land on the same update in this 5 ms room.
    assert_eq!((w.objects().len(), w.effects().len()), (28, 10));
}

#[test]
fn linked_demo_must_identify_the_internal_notification() {
    let ring = TRIAL.1.ring.as_ref().unwrap();
    let mut linked = CATALOG.find_text("3:2:311").unwrap().clone();
    linked.manifest["live_linked"] = json!({"kind":"summon","seq":100});
    assert!(ring.includes(&linked));
    linked.manifest["live_linked"]["seq"] = json!(101);
    assert!(!ring.includes(&linked));
    linked.manifest["live_linked"] = json!({"kind":"modifier","seq":100});
    assert!(!ring.includes(&linked));
}

#[test]
fn empty_room_still_registers_the_summons() {
    let mut config = settings(1);
    config.targets.clear();
    let mut w = World::new(Arc::new(Scripts("none")), &*TRIAL, config);
    assert!(w.input("A", true));
    w.advance(2500.);
    assert_eq!(
        w.objects().iter().filter(|o| o.track.stage.summon).count(),
        15
    );
}
#[test]
fn preset_and_every_reachable_motion_are_required_before_payment() {
    for missing in [
        "level",
        "truncated",
        "p04.ani",
        "summoncirclefront.ani",
        "magefirespirit/animation/summon.ani",
    ] {
        let mut config = settings(1);
        if missing == "level" {
            config.actor.passives.remove(&47);
        }
        let mut w = World::new(Arc::new(Scripts(missing)), &*TRIAL, config);
        assert!(!w.input("A", true));
        w.advance(2500.);
        assert_eq!(w.actor().mp, 10000);
        assert!(w.last_cast().is_none() && w.objects().is_empty() && w.effects().is_empty());
    }
}

#[test]
fn incomplete_birth_chains_and_invented_actions_cannot_be_registered() {
    for (path, bad) in [
        ("observation/ring/body_action", json!(113)),
        ("observation/ring/registrations/0", json!(99)),
        ("live/stages", json!([{"motion":"actor"}])),
        ("live/ring/effect/at", json!(-1)),
        ("live/ring/circles/1/unit", json!(2000)),
        ("live/ring/circles/0/layers", json!([])),
        ("live/ring/circles/0/level", json!(0)),
        ("live/ring/circles/0/source", json!(47)),
        ("live/ring/circles/10/frame", json!(0)),
        ("live/ring/circles/5/ms", json!(1)),
        ("live/ring/circles/1/summon/template", json!(917)),
        ("live/ring/circles/0/summon/placed_at", json!(3)),
        ("live/ring/circles/0/summon/pos/1", json!(51)),
    ] {
        let mut s = record();
        *s.manifest.pointer_mut(&format!("/{path}")).unwrap() = bad;
        assert!(Cast::decode_in(&s, 0, &CATALOG).is_err(), "{path}");
    }
    for extra in ["motion", "attacks", "end", "ms"] {
        let mut s = record();
        s.manifest["live"]["ring"]["circles"][0]["summon"][extra] = json!(1);
        assert!(Cast::decode_in(&s, 0, &CATALOG).is_err());
    }
}
