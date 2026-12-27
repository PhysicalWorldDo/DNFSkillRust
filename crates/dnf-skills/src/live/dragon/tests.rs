//! Synthetic tracks exercise validation without a client or a resource pack.
use super::*;
use crate::live::Cast;
use dnf_sim::{
    Clip, ClipFrame, Pose,
    media::{AttackTable, Library, Motion, Sound},
    rule::{Plan, Rules},
    world::{Actor, EventKind, Settings, Target},
};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

static CATALOG: LazyLock<SkillCatalog> = LazyLock::new(|| {
    let skill = |id, level, action| {
        json!({"skill":id,"name":"input","kind":"active",
        "level":level,"action":action,"maximum":level,"required":1,"path":"test.skl",
        "cost":[20,20],"cooldown":[5000,5000],"manifest":{"route":"controller","preset":"learned"},
        "controls":{"selected":0,"tags":["test"],"notes":["test"],"speed":100}})
    };
    let batch = json!({"schema":1,"source":"test fixture","professions":[{"job":12,"branch":4,
        "name":"knight","slug":"test-knight","skills":[skill(129,52,124),skill(131,20,122)]}]});
    dnf_catalog::legacy_catalog()
        .clone()
        .with_extensions(&[("test", &batch.to_string())])
        .unwrap()
});

fn branch(empty: bool) -> (Value, Value) {
    let (x, n) = if empty { (16, 19) } else { (15, 18) };
    let approach: Vec<_> = (0..=n)
        .map(|i| [4 * i, -55 + (55 + x) * i / n, 1, 71 - 21 * i / n])
        .collect();
    let back: Vec<_> = (0..=62)
        .map(|i| [10 * i, x - (55 + x) * i / 62, 1, 50 + 21 * i / 62])
        .collect();
    let breath: Vec<_> = (0..10)
        .map(|i| [40 * i + 40 * (i - 4_i32).max(0), i])
        .collect();
    let rest: Vec<_> = (0..16).map(|i| [80 * i, i % 8]).collect();
    let body = json!([
        {"state":4,"motion":STAY,"at":8,"ms":80,"rate":100,"frames":[[0,1],[30,2]],"positions":approach},
        {"state":7,"motion":BREATH,"at":88,"ms":648,"rate":100,"frames":breath,"positions":[[0,x,1,50]]},
        {"state":3,"motion":STAY,"at":736,"ms":1280,"rate":100,"frames":rest,"positions":back}
    ]);
    let unit = if empty { 32 } else { 31 };
    let live = json!({"key":"12:4:129","level":52,"action":124,"stages":[],"dragon":{
        "owner":131,"level":20,"object":26360,"unit":unit,"token":25,"notify_seq":7,
        "enter_seq":9,"breath_seq":10,"restore_seq":13,"end_seq":14,
        "enter":8,"breath":88,"restore":736,"end":2016,"pos":HOME,"direction":1,"empty":empty,"body":body}});
    let obs = json!({"op":"cast","dragon":{"idle_seq":1,"queued_seq":2,"query_seq":3,
        "check_seq":4,"input_seq":5,"owner_seq":6,"notify_seq":7,"owner_key_seq":8,
        "enter_seq":9,"breath_seq":10,"key_seq":11,"descriptor_seq":12,"restore_seq":13,
        "end_seq":14,"cutoff_seq":15,"unit":unit,"token":25,"origin":120131}});
    (live, obs)
}

fn fixture() -> SkillRecord {
    let mut s = CATALOG.find(KEY).unwrap().clone();
    let (mut live, mut obs) = branch(false);
    let (alt, other) = branch(true);
    live["empty"] = alt;
    obs["empty"] = other;
    s.manifest["live"] = live;
    s.manifest["observation"] = obs;
    s
}

struct Scripts(&'static str);
impl Library for Scripts {
    fn has_image(&self, _: SkillKey, name: &str) -> bool {
        self.0 != name
    }
    fn motion(&self, _: SkillKey, name: &str, _: f64) -> Option<Motion> {
        let n = match name {
            STAY => 8,
            BREATH => 10,
            EFF1 | EFF2 => 9,
            _ => return None,
        };
        let mut t = 0.;
        let frames = (0..n)
            .map(|frame| {
                let start_ms = t;
                t += if name != STAY && frame < 4 { 40. } else { 80. };
                if self.0 == "wrongClock" && frame == 0 {
                    t += 1.;
                }
                ClipFrame {
                    frame,
                    start_ms,
                    end_ms: t,
                    attack_boxes: vec![],
                    has_screen_events: false,
                }
            })
            .collect();
        Some(Motion {
            clock: Clip::new(name, frames, name == STAY)?,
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
impl Trial {
    fn new(s: SkillRecord) -> Self {
        let cast = Cast::decode_in(&s, 0, &CATALOG).unwrap();
        Self(s, cast)
    }
}
impl Rules for Trial {
    fn training_defaults(&self, _: SkillKey) -> bool {
        false
    }
    fn prepare(&self, w: &World, r: Request) -> Result<Plan, &'static str> {
        self.1.prepare(w, r, &self.0)
    }
}
static TRIAL: LazyLock<Trial> = LazyLock::new(|| Trial::new(fixture()));

fn settings(empty: bool) -> Settings {
    let mut actor = Actor::default();
    actor.passives.insert(129, 52);
    actor.passives.insert(131, 20);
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
            level: 52,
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

fn exercise(trial: &'static Trial, empty: bool) {
    let branch = if empty {
        trial.1.empty.as_deref().unwrap()
    } else {
        &trial.1
    };
    let dragon = branch.dragon.as_ref().unwrap();
    let mut w = World::new(Arc::new(Scripts("ok")), trial, settings(empty));
    let pose = w.actor().pose;
    w.advance(55.);
    assert!(w.input("A", true));
    assert_eq!(w.actor().mp, 9980);
    assert_eq!(w.last_cast().unwrap().2, Some("autonomous"));
    assert!(w.input("left", true));
    assert_eq!(w.var("liveDragonStart"), 55.);
    assert_eq!(w.var("liveDragonRestore"), 55. + dragon.restore);
    assert_eq!(w.var("liveDragonEnd"), 55. + dragon.end);
    assert_eq!(w.flag("liveDragonEmpty"), empty);
    for step in 0..420 {
        let t = f64::from(step * 5);
        let phase = dragon.body.iter().rev().find(|p| p.at <= t);
        let (mut state, mut frame, mut pos) = (3, 1, HOME);
        if let Some(p) = phase {
            state = p.state;
            frame = p
                .frames
                .iter()
                .rev()
                .find(|(ms, _)| p.at + ms <= t)
                .unwrap()
                .1;
            let &(_, x, y, z) = p
                .positions
                .iter()
                .rev()
                .find(|(ms, ..)| p.at + ms <= t)
                .unwrap();
            pos = [x, y, z];
        }
        if t >= dragon.end {
            frame = 0;
        }
        assert_eq!(w.var("liveDragonState"), f64::from(state));
        assert_eq!(w.var("liveDragonFrame"), f64::from(frame));
        assert_eq!(
            [
                w.var("liveDragonDX"),
                w.var("liveDragonDY"),
                w.var("liveDragonDZ")
            ],
            pos.map(f64::from)
        );
        assert_eq!(w.var("liveDragonX"), pose.x);
        assert_eq!(w.var("liveDragonDir"), 1.);
        assert!(w.active().is_none() && w.objects().is_empty() && w.effects().is_empty());
        w.advance(5.);
    }
    assert_ne!(pose.x, w.actor().pose.x);
    assert!(w.targets().iter().all(|t| t.hp == 1000));
    for e in w.events() {
        assert!(!matches!(
            e.kind,
            EventKind::Register { .. }
                | EventKind::FxCreate { .. }
                | EventKind::Motion { .. }
                | EventKind::Accept { .. }
                | EventKind::Write { .. }
                | EventKind::Missing { .. }
        ));
    }
}

#[test]
fn independent_pose_and_frame_clocks_continue_through_the_return() {
    for empty in [false, true] {
        exercise(&TRIAL, empty);
    }
}

#[test]
fn only_complete_matched_active_and_empty_evidence_is_routable() {
    for (path, changed) in [
        ("/live/dragon/owner", json!(129)),
        ("/live/dragon/token", json!(0)),
        ("/live/dragon/direction", json!(-1)),
        ("/live/dragon/restore", json!(737)),
        ("/live/dragon/body/0/state", json!(7)),
        ("/live/dragon/body/1/motion", json!(STAY)),
        ("/live/dragon/body/1/frames/5/1", json!(4)),
        ("/live/dragon/body/1/positions/0/1", json!(18)),
        ("/live/dragon/body/2/positions/1/0", json!(0)),
        ("/live/dragon/body/2/positions/1/1", json!(i32::MIN)),
        ("/live/dragon/body/2/frames/8/1", json!(7)),
        ("/live/empty/dragon/body/2/frames", json!([])),
        ("/live/empty/dragon/empty", json!(false)),
        ("/live/empty/stages", json!([{}])),
        ("/observation/dragon/origin", json!(120129)),
        ("/observation/dragon/owner_key_seq", json!(1)),
        ("/observation/empty/dragon/unit", json!(31)),
        ("/observation/empty/dragon/cutoff_seq", json!(14)),
    ] {
        let mut s = fixture();
        *s.manifest.pointer_mut(path).unwrap() = changed;
        assert!(Cast::decode_in(&s, 0, &CATALOG).is_err(), "{path}");
    }
    let mut s = fixture();
    s.manifest["live"].as_object_mut().unwrap().remove("empty");
    assert!(Cast::decode_in(&s, 0, &CATALOG).is_err());
    for field in [
        "roar",
        "ring",
        "status",
        "delegated",
        "requires",
        "rx_visuals",
    ] {
        let mut s = fixture();
        s.manifest["live"][field] = Value::Null;
        assert!(Cast::decode_in(&s, 0, &CATALOG).is_err());
    }
    let mut s = fixture();
    s.manifest["live"]["dragon"]["attacks"] = json!([]);
    assert!(Cast::decode_in(&s, 0, &CATALOG).is_err());
    assert!(Cast::decode_in(CATALOG.find(OWNER).unwrap(), 0, &CATALOG).is_err());
}

#[test]
fn unavailable_resident_or_unverified_preset_cannot_spend_or_start() {
    for issue in [
        STAY,
        BREATH,
        EFF1,
        EFF2,
        "wrongClock",
        "owner",
        "input",
        "left",
        "air",
        "range",
        "free",
        "two",
        "mp",
    ] {
        let mut options = settings(false);
        match issue {
            "owner" => {
                options.actor.passives.remove(&131);
            }
            "input" => {
                options.actor.passives.insert(129, 1);
            }
            "left" => options.actor.pose.dir = -1,
            "air" => options.actor.pose.z = 50.,
            "range" => options.targets[0].pose.x += 1.,
            "free" => options.targets[0].fixed = false,
            "two" => options.targets.push(options.targets[0].clone()),
            "mp" => options.actor.mp = 0,
            _ => {}
        }
        let mp = options.actor.mp;
        let mut w = World::new(Arc::new(Scripts(issue)), &*TRIAL, options);
        assert!(!w.input("A", true), "{issue}");
        w.advance(500.);
        assert_eq!(w.actor().mp, mp);
        assert!(!w.flag("liveDragonEnd") && w.effects().is_empty() && w.objects().is_empty());
    }
}

#[test]
fn local_compiler_manifests_when_supplied() {
    static CASES: LazyLock<Vec<Trial>> = LazyLock::new(|| {
        let Some(path) = std::env::var_os("DNF_DRAGON_MANIFESTS") else {
            return vec![];
        };
        let data: Vec<Value> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(data.len(), 2);
        data.into_iter()
            .map(|manifest| {
                let mut s = fixture();
                s.manifest = manifest;
                Trial::new(s)
            })
            .collect()
    });
    for trial in CASES.iter() {
        exercise(trial, false);
        exercise(trial, true);
    }
}
