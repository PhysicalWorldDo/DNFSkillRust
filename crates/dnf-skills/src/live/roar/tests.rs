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
    let owner = json!({"skill":369,"name":"owner","kind":"passive","level":34,"action":140,
        "maximum":70,"required":15,"path":"owner.skl","manifest":{"route":"passive","preset":"learned"}});
    let input = json!({"skill":346,"name":"roar","kind":"active","level":23,"action":160,
        "maximum":50,"required":70,"path":"roar.skl","manifest":{"route":"controller","preset":"learned"},
        "cost":[15,15],"cooldown":[40000,40000],
        "controls":{"selected":0,"tags":["test"],"notes":["test"],"speed":100}});
    let batch = json!({"schema":1,"source":"test fixture","professions":[{"job":3,"branch":5,
        "name":"mage","slug":"test-mage","skills":[owner,input]}]});
    dnf_catalog::legacy_catalog()
        .clone()
        .with_extensions(&[("test", &batch.to_string())])
        .unwrap()
});

fn phase(i: usize, at: u32, durations: &[u32]) -> Value {
    let mut ms = 0;
    let mut frames = Vec::new();
    for (j, dt) in durations.iter().enumerate() {
        frames.push([ms, if i == 2 { j as u32 % 4 } else { j as u32 }]);
        ms += dt;
    }
    json!({"motion":BODY[i],"at":at,"ms":ms,"rate":100,"frames":frames})
}

fn branch(empty: bool) -> (Value, Value) {
    let mut start = vec![61; 19];
    start[16] = 34;
    start[18] = 69;
    let roof = if empty {
        [[60, 60, 80, 80].repeat(5), vec![60, 40]].concat()
    } else {
        [
            vec![80, 60, 100, 100],
            [60, 80, 80, 100].repeat(3),
            vec![80, 70, 50],
        ]
        .concat()
    };
    let body = [
        phase(0, 130, &start),
        phase(1, 1270, &[40, 50]),
        phase(2, 1360, &roof),
        phase(3, 2860, &[60, 60, 60, 70]),
    ];
    let mut fx = Vec::new();
    let mut wave = 0;
    for (i, (name, _, ms)) in layout(empty).into_iter().enumerate() {
        if name == "waveroof_hit01_00" {
            wave += 1;
        }
        let at = match i {
            0 => 125,
            1 => 313,
            2 => 1358,
            _ => 1360 + body[2]["frames"][4 * (wave - 1)][0].as_u64().unwrap(),
        };
        let dy = if i == 0 {
            1
        } else if name == "waveroofsmoke" {
            2
        } else {
            0
        };
        fx.push(
            json!({"seq":20+i,"release_seq":500+i,"motion":format!("{ROOT}{name}.ani"),
            "at":at,"ms":ms,"rate":100,"scale":if i==0 {1.10000002} else {1.},
            "depth":if i==0 {2} else {1},"pos":[70,dy,0]}),
        );
    }
    let contacts:Vec<_>=(0..if empty {0} else {10}).map(|i| {
        let seq = 100+4*i;
        json!({"seq":seq,"resolution_seq":seq+1,"repeat_seq":seq+2,"end_seq":seq+3,"at":1360+150*i})
    }).collect();
    let count = fx.len();
    let receipt = json!({"op":"cast","roar":{"queued_seq":1,"query_seq":2,"check_seq":3,
        "input_seq":4,"owner_seq":5,"notify_seq":6,"enter_seq":7,"restore_seq":490,
        "contacts":contacts,"registrations":(20..20+count).collect::<Vec<_>>(),
        "releases":(500..500+count).collect::<Vec<_>>()}});
    let live = json!({"key":"3:5:346","level":23,"action":160,"stages":[],
        "roar":{"owner":369,"level":34,"object":26710,"unit":1200,"token":1234,"notify_seq":6,
            "enter_seq":7,"restore_seq":490,"enter":5,"restore":3110,"pos":[70,1,0],
            "empty":empty,"body":body,"fx":fx}});
    (live, receipt)
}

fn fixture() -> SkillRecord {
    let mut s = CATALOG.find(KEY).unwrap().clone();
    let (mut live, mut obs) = branch(false);
    let (empty, other) = branch(true);
    live["empty"] = empty;
    obs["empty"] = other;
    s.manifest["live"] = live;
    s.manifest["observation"] = obs;
    s
}

struct Scripts(&'static str);
impl Library for Scripts {
    fn has_image(&self, _: SkillKey, name: &str) -> bool {
        !name.ends_with(self.0)
    }
    fn motion(&self, _: SkillKey, name: &str, _: f64) -> Option<Motion> {
        let mut count = if name == IDLE {
            18
        } else if let Some(i) = BODY.iter().position(|p| *p == name) {
            [19, 2, 4, 4][i]
        } else {
            layout(true)
                .into_iter()
                .find(|(p, _, _)| format!("{ROOT}{p}.ani") == name)?
                .1
        };
        if self.0 == "short" {
            count -= 1;
        }
        let frames = (0..count)
            .map(|i| ClipFrame {
                frame: i as i32,
                start_ms: 60. * i as f64,
                end_ms: 60. * (i + 1) as f64,
                attack_boxes: vec![],
                has_screen_events: false,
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
impl Trial {
    fn new(s: SkillRecord) -> Self {
        let c = Cast::decode_in(&s, 0, &CATALOG).unwrap();
        Self(s, c)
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
    actor.passives.insert(346, 23);
    actor.passives.insert(369, 34);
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
            level: 23,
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
    let mut w = World::new(Arc::new(Scripts("ok")), trial, settings(empty));
    let branch = if empty {
        trial.1.empty.as_deref().unwrap()
    } else {
        &trial.1
    };
    let route = branch.roar.as_ref().unwrap();
    w.advance(55.);
    let pose = w.actor().pose;
    assert!(w.input("A", true));
    assert_eq!(w.last_cast().unwrap().2, Some("autonomous"));
    assert!(w.active().is_none() && w.objects().is_empty());
    assert_eq!(w.var("liveRoarStart"), 55.);
    assert_eq!(w.var("liveRoarEnd"), 55. + route.restore);
    assert_eq!(w.flag("liveRoarEmpty"), empty);
    assert_eq!((w.var("liveRoarX"), w.var("liveRoarY")), (pose.x, pose.y));
    assert_eq!(w.actor().mp, 9985);
    assert!(w.input("left", true));
    let mut seen = Vec::new();
    for _ in 0..740 {
        w.advance(5.);
        let marker = (
            w.var("liveRoarBody") as usize,
            w.var("liveRoarFrame") as usize,
        );
        if seen.last() != Some(&marker) {
            seen.push(marker);
        }
        if w.now() == 215. {
            let floor = &w.effects()[0];
            let point = floor.track.pose;
            assert_eq!(
                (point.x, point.y, point.z, point.dir),
                (pose.x + 70., pose.y + 1., 0., 1)
            );
            assert_eq!(floor.track.scale, 1.10000002);
            assert_ne!(point.x, w.actor().pose.x + 70.);
        }
        if w.now() == 3230. {
            assert_eq!(marker, (0, 0));
            assert!(!w.effects().is_empty());
        }
    }
    let mut expected = vec![(0, 0)];
    for (i, p) in route.body.iter().enumerate() {
        expected.extend(p.frames.iter().map(|(_, f)| (i + 1, *f)));
    }
    expected.push((0, 0));
    assert_eq!(seen, expected);
    let (mut created, mut released) = (0, 0);
    let mut pending = std::collections::BTreeMap::new();
    for e in w.events() {
        match e.kind {
            EventKind::FxCreate { ref path } => {
                let v = &route.fx[created];
                assert_eq!(*path, v.motion);
                assert!((0.0..5.0).contains(&(e.time - 55. - v.at)));
                assert!(pending.insert(e.entity, v).is_none());
                created += 1;
            }
            EventKind::FxRelease { ref path } => {
                let v = pending.remove(&e.entity).unwrap();
                assert_eq!(*path, v.motion);
                assert!((0.0..5.0).contains(&(e.time - 55. - v.at - v.ms)));
                released += 1;
            }
            EventKind::Register { .. }
            | EventKind::Missing { .. }
            | EventKind::Motion { .. }
            | EventKind::Accept { .. }
            | EventKind::Write { .. } => panic!("unexpected {:?}", e.kind),
            _ => {}
        }
    }
    assert_eq!((created, released), (route.fx.len(), route.fx.len()));
    assert!(w.effects().is_empty() && w.objects().is_empty() && w.active().is_none());
    assert!(w.targets().iter().all(|t| t.hp == 1000));
}

#[test]
fn two_room_clocks_are_locked_at_input_without_actor_motion_or_damage() {
    for empty in [false, true] {
        exercise(&TRIAL, empty);
    }
}

#[test]
fn mismatched_branch_evidence_and_unrelated_actions_are_rejected() {
    for (path, changed) in [
        ("/live/roar/owner", json!(346)),
        ("/live/empty/roar/empty", json!(false)),
        ("/live/empty/roar/body/2/frames/4/1", json!(3)),
        ("/live/roar/body/1/at", json!(1350)),
        ("/live/roar/body/1/ms", json!(99)),
        ("/live/roar/body/2/motion", json!(BODY[3])),
        ("/live/roar/fx/1/seq", json!(0)),
        ("/live/roar/fx/7/pos", json!([70, 0, 0])),
        ("/live/roar/fx/3/ms", json!(1)),
        ("/live/empty/roar/fx/28/motion", json!(BODY[2])),
        ("/live/empty/stages", json!([{}])),
        ("/observation/roar/contacts/1/repeat_seq", json!(0)),
        ("/observation/empty/roar/contacts", json!([{}])),
        ("/observation/roar/releases/0", json!(123)),
        ("/live/roar/restore_seq", json!(900)),
    ] {
        let mut s = fixture();
        *s.manifest.pointer_mut(path).unwrap() = changed;
        assert!(Cast::decode_in(&s, 0, &CATALOG).is_err(), "{path}");
    }
    let mut s = fixture();
    s.manifest["live"].as_object_mut().unwrap().remove("empty");
    assert!(Cast::decode_in(&s, 0, &CATALOG).is_err());
    for field in ["ring", "status", "requires", "delegated", "rx_visuals"] {
        let mut s = fixture();
        s.manifest["live"][field] = Value::Null;
        assert!(Cast::decode_in(&s, 0, &CATALOG).is_err());
    }
}

#[test]
fn failed_preflight_never_moves_the_resident_or_spends_resources() {
    for issue in [
        "short",
        IDLE,
        "start_mad.ani",
        "wavefloor02.ani",
        "owner",
        "level",
        "direction",
        "moving",
        "range",
        "additional",
        "air",
        "mp",
    ] {
        let mut options = settings(false);
        match issue {
            "owner" => {
                options.actor.passives.remove(&369);
            }
            "level" => {
                options.actor.passives.insert(346, 22);
            }
            "direction" => options.actor.pose.dir = -1,
            "moving" => options.targets[0].fixed = false,
            "range" => options.targets[0].pose.x += 1.,
            "additional" => options.targets.push(options.targets[0].clone()),
            "air" => options.actor.pose.z = 20.,
            "mp" => options.actor.mp = 0,
            _ => {}
        }
        let mp = options.actor.mp;
        let mut w = World::new(Arc::new(Scripts(issue)), &*TRIAL, options);
        assert!(!w.input("A", true), "{issue}");
        w.advance(500.);
        assert_eq!(w.actor().mp, mp);
        assert!(!w.flag("liveRoarEnd") && w.effects().is_empty() && w.objects().is_empty());
    }
}

#[test]
fn optional_local_manifests() {
    let Some(path) = std::env::var_os("DNF_ROAR_MANIFESTS") else {
        return;
    };
    let manifests: Vec<Value> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(manifests.len(), 2);
    for manifest in manifests {
        let mut s = fixture();
        s.manifest = manifest;
        let trial = Box::leak(Box::new(Trial::new(s)));
        exercise(trial, false);
        exercise(trial, true);
    }
}
