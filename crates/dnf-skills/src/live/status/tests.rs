//! Synthetic inputs for status transitions. Local receipts can additionally
//! exercise the compiler-to-rule boundary without shipping any recordings.
use super::*;
use crate::live::Cast;
use dnf_sim::{
    Clip, ClipFrame,
    media::{AttackTable, Library, Motion, Sound},
    rule::{Plan, Rules},
    world::{Actor, EventKind, Settings, Target},
};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

static CATALOG: LazyLock<SkillCatalog> = LazyLock::new(|| {
    let skill = |skill, level, action| {
        json!({
        "skill":skill,"name":"status","kind":"active","level":level,"action":action,
        "required":1,"maximum":level,"path":"test.skl",
        "manifest":{"route":"controller","preset":"learned"},
        "controls":{"tags":["status"],"selected":0,"speed":100,"notes":["test"]}})
    };
    let owner = json!({"skill":40,"name":"owner","kind":"passive","level":34,"action":68,
        "required":1,"maximum":34,"path":"owner.skl","manifest":{"route":"passive","preset":"learned"}});
    let batch = json!({"schema":1,"source":"test fixture","professions":[
        {"job":1,"branch":1,"slug":"test-nen","name":"nen","skills":[skill(40,10,106)]},
        {"job":7,"branch":1,"slug":"test-at-nen","name":"at-nen","skills":[skill(40,25,107)]},
        {"job":16,"branch":1,"slug":"test-archer","name":"archer",
        "skills":[owner,skill(41,1,69),skill(42,1,70)]}
    ]});
    dnf_catalog::legacy_catalog()
        .clone()
        .with_extensions(&[("test", &batch.to_string())])
        .unwrap()
});

fn record(key: SkillKey) -> SkillRecord {
    let mut s = CATALOG.find(key).unwrap().clone();
    let status = if s.skill == 40 {
        let (count, object, motion, timer) = if s.job == 1 {
            (2, 21007, BALL, None)
        } else {
            (5, 21085, AT_BALL, Some(4))
        };
        let orbs: Vec<_> = (0..count)
            .map(|i| {
                json!({"unit_id":100+i,"request_seq":10+i,
            "before_seq":30+i*2,"after_seq":31+i*2,"end_seq":50+i,"request_ms":0.07+0.001*i as f64,
            "end_ms":5.+0.1*i as f64,"dx":1,"dy":2,"dz":45,"frame":i%2,"direction":i%2})
            })
            .collect();
        json!({"kind":"retire","controller_seq":1,"queued_seq":2,"query_seq":3,"input_seq":20,
            "step_ms":4.167,"timer_seq":timer,"object":object,"motion":motion,"objects":orbs})
    } else {
        let (color, count, dx, positions) = if s.skill == 41 {
            ("red", 4, 61, json!([[2, 61, 0, 45], [10, 60, 0, 45]]))
        } else {
            ("blue", 5, 60, json!([[2, 60, 0, 45]]))
        };
        let motion = |i| format!("{ROOT}{color}_{i:02}.ani");
        let children: Vec<_> = (1..=count).map(motion).collect();
        json!({"kind":"visual","controller_seq":1,"queued_seq":2,"query_seq":3,"input_seq":5,
           "step_ms":4.167,"check_seq":4,"notify_seq":6,"marker_seq":7,"visual_skill":40,"visual_level":34,
           "effect":{"visual_seq":9,"seq":11,"registered_seq":12,"release_seq":90,"at":1.3,
           "ms":694.25,"layer":1,"rate":100,"dx":dx,"dy":0,"dz":45,"motion":motion(0),
           "positions":positions,"children":children}})
    };
    s.manifest["live"] = json!({"key":key.to_string(),"action":s.action,"level":s.level,
        "stages":[],"status":status,"mp":15,"cooldown":50});
    let evidence = if s.skill == 40 {
        let ends: Vec<_> = (50..if s.job == 1 { 52 } else { 55 }).collect();
        json!({"kind":"retire","queued_seq":2,"query_seq":3,"input_seq":20,"end_seqs":ends})
    } else {
        json!({"kind":"visual","queued_seq":2,"query_seq":3,"input_seq":5,
            "notify_seq":6,"seq":11,"release_seq":90})
    };
    s.manifest["observation"] = json!({"op":"cast","status":evidence});
    s
}

#[test]
fn effector_passive_is_bound_to_one_visual_and_its_actual_input() {
    for id in [41, 42] {
        let mut input = record(SkillKey::new(16, 1, id));
        let mut owner = CATALOG.find(SkillKey::new(16, 1, 40)).unwrap().clone();
        let status: Status =
            serde_json::from_value(input.manifest["live"]["status"].clone()).unwrap();
        input.manifest["observation"]["sha256"] = json!("a".repeat(64));
        let proof = json!({"primary":id,"kind":"visual_begin","seq":9,"sha256":"a".repeat(64)});
        owner.manifest["live_passive"] = proof.clone();
        assert!(status.demonstrates(&owner, &input));
        for (field, changed) in [
            ("primary", json!(83 - id)),
            ("seq", json!(11)),
            ("kind", json!("fx_register")),
            ("sha256", json!("b".repeat(64))),
        ] {
            owner.manifest["live_passive"] = proof.clone();
            owner.manifest["live_passive"][field] = changed;
            assert!(!status.demonstrates(&owner, &input));
        }
        owner.manifest["live_passive"] = proof;
        let other = record(SkillKey::new(1, 1, 40));
        let retire: Status =
            serde_json::from_value(other.manifest["live"]["status"].clone()).unwrap();
        assert!(!retire.demonstrates(&owner, &input));
        owner.action = Some(69);
        assert!(!status.demonstrates(&owner, &input));
    }
}

struct Scripts(&'static str);
impl Library for Scripts {
    fn has_image(&self, _: SkillKey, name: &str) -> bool {
        !name.ends_with(self.0)
    }
    fn motion(&self, _: SkillKey, name: &str, _: f64) -> Option<Motion> {
        let mut delays = if matches!(name, BALL | AT_BALL) {
            vec![100.; 2]
        } else {
            let (middle, tail) = match name.rsplit_once('_')?.1 {
                "00.ani" | "01.ani" => (6, 7),
                "02.ani" | "03.ani" => (15, 1),
                "04.ani" if name.contains("blue") => (10, 1),
                "04.ani" | "05.ani" => (9, 1),
                _ => return None,
            };
            [vec![30.], vec![40.; middle], vec![60.; tail]].concat()
        };
        if self.0 == "truncated" {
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

struct Trial;
impl Rules for Trial {
    fn training_defaults(&self, _: SkillKey) -> bool {
        false
    }
    fn prepare(&self, w: &World, r: Request) -> Result<Plan, &'static str> {
        let s = record(r.key);
        Cast::decode_in(&s, r.variant, &CATALOG)?.prepare(w, r, &s)
    }
}

fn settings(job: u32, id: u32, dir: i32) -> Settings {
    let key = SkillKey::new(job, 1, id);
    let level = CATALOG.find(key).unwrap().level;
    let mut actor = Actor::default();
    actor.pose.dir = dir;
    actor.passives.insert(id, level);
    if job == 16 {
        actor.passives.insert(40, 34);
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
            key,
            level,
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

fn check_events(w: &World, expected: usize) {
    let (mut created, mut released) = (0, 0);
    for e in w.events() {
        match e.kind {
            EventKind::FxCreate { .. } => created += 1,
            EventKind::FxRelease { .. } => released += 1,
            EventKind::Register { .. }
            | EventKind::Accept { .. }
            | EventKind::Write { .. }
            | EventKind::Missing { .. }
            | EventKind::Motion { .. } => panic!("unexpected {:?}", e.kind),
            _ => {}
        }
    }
    assert_eq!((created, released), (expected, expected));
    assert!(w.objects().is_empty() && w.effects().is_empty() && w.active().is_none());
}

#[test]
fn independent_retirement_cutoffs_survive_selection_and_event_drains() {
    for (job, count, object) in [(1, 2, 21007), (7, 5, 21085)] {
        let mut w = World::new(Arc::new(Scripts("ok")), &Trial, settings(job, 40, -1));
        let r = w.selection();
        let pose = w.actor().pose;
        w.advance(55.);
        assert!(w.input("A", true));
        assert_eq!(w.actor().mp, 9985);
        assert_eq!(w.last_cast().unwrap().2, Some("autonomous"));
        assert_eq!(w.var("liveNenStart"), 55.);
        assert_eq!(w.var("liveNenX"), pose.x);
        assert_eq!(w.var("liveNenDir"), -1.);
        assert_eq!(w.var("liveNenCount"), f64::from(count));
        assert_eq!(w.var("liveNenObject"), f64::from(object));
        for i in 0..count {
            let value = |suffix| w.var(&format!("liveNen{i}{suffix}"));
            assert_eq!(value("End"), 5. + 0.1 * f64::from(i));
            assert_eq!((value("X"), value("Y"), value("Z")), (1., 2., 45.));
            assert_eq!(
                (value("Dir"), value("Frame")),
                (if i % 2 == 1 { 1. } else { -1. }, f64::from(i % 2))
            );
        }
        check_events(&w, 0);
        w.take_events();
        assert!(w.select(Request {
            key: SkillKey::new(job, 1, 5),
            ..r
        }));
        w.advance(500.);
        assert!(w.flag("liveNenOff"));
        assert!(!w.press_skill(r));
        assert_eq!(w.actor().mp, 9985);
        check_events(&w, 0);
    }
}

#[test]
fn one_effector_family_uses_the_cast_pose_and_registration_relative_clock() {
    for (id, dir, dx) in [(41, -1, 61.), (42, 1, 60.)] {
        let mut w = World::new(Arc::new(Scripts("ok")), &Trial, settings(16, id, dir));
        w.advance(55.);
        let pose = w.actor().pose;
        assert!(w.input("A", true));
        assert_eq!(w.last_cast().unwrap().2, Some("autonomous"));
        assert!(w.active().is_none() && w.effects().is_empty());
        assert_eq!(w.actor().mp, 9985);
        assert!(w.input(if dir == 1 { "left" } else { "right" }, true));
        w.advance(5.);
        assert_eq!(w.effects().len(), 1);
        let placed = w.effects()[0].track.pose;
        assert_eq!(
            (placed.x, placed.y, placed.z, placed.dir),
            (pose.x + dx * f64::from(dir), pose.y, 45., dir)
        );
        w.advance(10.);
        let x = pose.x + 60. * f64::from(dir);
        assert_eq!(w.effects()[0].track.pose.x, x);
        w.advance(680.);
        assert_ne!(w.actor().pose.x, pose.x);
        assert_eq!(w.effects()[0].track.pose.x, x);
        w.advance(5.);
        check_events(&w, 1);
    }
}

#[test]
fn missing_evidence_or_payment_cannot_change_the_scene() {
    for (job, id, missing) in [
        (1, 40, "spiralnen.ani"),
        (16, 41, "red_04.ani"),
        (16, 42, "blue_05.ani"),
    ] {
        for failure in ["preset", "target", "mp", "variant", "truncated", missing] {
            let mut setup = settings(job, id, 1);
            match failure {
                "preset" => {
                    setup.actor.passives.remove(&40);
                }
                "target" => setup.targets.clear(),
                "mp" => setup.actor.mp = 0,
                "variant" => setup.selection.variant = 1,
                _ => {}
            }
            let mp = setup.actor.mp;
            let mut w = World::new(Arc::new(Scripts(failure)), &Trial, setup);
            assert!(!w.input("A", true), "{job} {id} {failure}");
            w.advance(1000.);
            assert_eq!(w.actor().mp, mp);
            assert!(!w.flag("liveNenOff"));
            assert!(w.last_cast().is_none());
            check_events(&w, 0);
        }
    }
}

#[test]
fn invalid_identity_order_and_timing_are_rejected() {
    for (job, id, path, value) in [
        (1, 40, "/status/object", json!(21085)),
        (1, 40, "/status/timer_seq", json!(4)),
        (7, 40, "/status/timer_seq", Value::Null),
        (7, 40, "/status/objects/1/unit_id", json!(100)),
        (7, 40, "/status/objects/1/after_seq", json!(32)),
        (1, 40, "/status/objects/0/end_ms", json!(0.01)),
        (1, 40, "/status/objects/0/frame", json!(2)),
        (1, 40, "/status/step_ms", json!(10)),
        (7, 40, "/status/objects/0/request_ms", json!(-1)),
        (16, 41, "/status/visual_level", json!(33)),
        (16, 42, "/status/effect/ms", json!(1000)),
        (16, 41, "/status/effect/children", json!([])),
        (16, 42, "/status/effect/at", json!(-1)),
        (16, 41, "/status/effect/positions/1/0", json!(2)),
        (16, 41, "/status/effect/dx", json!(60)),
        (16, 41, "/status/effect/release_seq", json!(11)),
        (16, 42, "/status/notify_seq", json!(1)),
        (
            16,
            42,
            "/status/effect/motion",
            json!(format!("{ROOT}red_00.ani")),
        ),
        (1, 40, "/stages", json!([{"motion":"unexpected.ani"}])),
    ] {
        let mut s = record(SkillKey::new(job, 1, id));
        *s.manifest["live"].pointer_mut(path).unwrap() = value;
        assert!(
            Cast::decode_in(&s, 0, &CATALOG).is_err(),
            "{job} {id} {path}"
        );
    }
    for (key, value) in [
        ("empty", json!({})),
        ("status", Value::Null),
        ("hp", json!(1)),
        ("air", json!(true)),
    ] {
        let mut s = record(SkillKey::new(1, 1, 40));
        s.manifest["live"][key] = value;
        assert!(Cast::decode_in(&s, 0, &CATALOG).is_err(), "{key}");
    }
    for (job, id, field, bad) in [
        (1, 40, "end_seqs", json!([51, 50])),
        (7, 40, "input_seq", json!(19)),
        (16, 41, "seq", json!(12)),
        (16, 42, "release_seq", json!(91)),
    ] {
        let mut s = record(SkillKey::new(job, 1, id));
        s.manifest["observation"]["status"][field] = bad;
        assert!(Cast::decode_in(&s, 0, &CATALOG).is_err(), "{field}");
    }
}

#[test]
fn local_compiler_output_is_accepted_when_supplied() {
    let Ok(path) = std::env::var("DNF_STATUS_RULES") else {
        return;
    };
    let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let mut routes = BTreeSet::new();
    for mut row in rows {
        let mut s = CATALOG
            .find_text(row["live"]["key"].as_str().unwrap())
            .unwrap()
            .clone();
        s.manifest["live"] = row["live"].take();
        s.manifest["observation"] = row["observation"].take();
        let rule = Cast::decode_in(&s, 0, &CATALOG).unwrap();
        let w = World::new(Arc::new(Scripts("ok")), &Trial, settings(s.job, s.skill, 1));
        let plan = rule.prepare(&w, w.selection(), &s).unwrap();
        assert!(!plan.autonomous.is_empty() && plan.stages.is_empty());
        routes.insert(s.key());
    }
    assert_eq!(routes.len(), 4);
}
