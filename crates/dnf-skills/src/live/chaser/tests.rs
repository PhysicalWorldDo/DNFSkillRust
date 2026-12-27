use super::*;
use crate::live::{Cast, needs_rule};
use dnf_sim::{
    Clip, ClipFrame,
    media::{AttackTable, Library, Motion, Sound},
    rule::{Plan, Rules},
    world::{Actor, EventKind, Settings, Target},
};
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

static CATALOG: LazyLock<SkillCatalog> = LazyLock::new(|| {
    let mk = |id, level, action| {
        json!({"skill":id,"name":"input","kind":"active","level":level,"maximum":level,
        "required":1,"action":action,"path":"test.skl","manifest":{"route":"controller","preset":"learned"},
        "controls":{"selected":0,"tags":["test"],"notes":["test"],"speed":100}})
    };
    let ext = json!({"schema":1,"source":"test fixture","professions":[{"job":3,"branch":3,
        "slug":"test-mage","name":"mage","skills":[mk(123,43,190),mk(320,1,189)]}]});
    dnf_catalog::legacy_catalog()
        .clone()
        .with_extensions(&[("test", &ext.to_string())])
        .unwrap()
});

fn fixture() -> SkillRecord {
    let mut s = CATALOG.find_text("3:3:123").unwrap().clone();
    let o = json!({"id":23003,"motion":START,"pos":[-78,1,50],"at":2,"ms":1410,"motion_end":144,"rate":320,
        "path":[[0,[0,0,0]],[144,[16,0,18]],[444,[178,0,61]]],
        "fx":[{"motion":LOOP,"rate":100,"follow":true,"at":144,"ms":300},
              {"motion":BURST,"rate":100,"follow":true,"at":444,"ms":966,"scale":1.19999993}],
        "attacks":[{"slot":ATK,"stagger":3,"at":448,"end":688,"box":AREA}]});
    let c = json!({"count":1,"target":[100,0,0],"retire_seq":30,"retire_ms":157,"contact_seq":40,
        "resolution_seq":41,"refill_seq":45,"refill_controller_seq":47,"refill_after_hit_ms":4.5,
        "loop_ms":303,"fx_at":124,"fx_end":688,
        "pull":[[0,[-30,5,61],6],[4,[-31,4,61],0],[80,[-40,3,63],1],[152,[-60,0,70],2]],
        "visuals":[{"motion":FUSION,"pos":[-62,1,68],"at":146.1,"ms":724,"depth":1,"rate":100},
                   {"motion":MARKER,"pos":[100,0,111],"at":146.2,"ms":383,"depth":1,"rate":100}]});
    s.manifest["live"] = json!({"key":"3:3:123","level":43,"action":190,"mp":15,"stages":[],
        "delegated":{"active":123,"notify_seq":10,"controller_seq":13,"objects":[o],"chaser":c}});
    s.manifest["observation"] = json!({"op":"cast","device":{"kind":"active_object","skill":123,"input_seq":1,
        "notify_seq":10,"seq":13,"registrations":[11],"releases":[90],"visuals":[[15,80],[17,60]]}});
    s
}

struct Scripts(&'static str);
impl Library for Scripts {
    fn has_image(&self, _: SkillKey, name: &str) -> bool {
        !name.ends_with(self.0)
    }
    fn motion(&self, _: SkillKey, name: &str, rate: f64) -> Option<Motion> {
        let duration = match name {
            START => 480.,
            LOOP | BURST => 960.,
            FUSION => 720.,
            MARKER => 380.,
            _ => return None,
        } / rate;
        let frame = ClipFrame {
            frame: 0,
            start_ms: 0.,
            end_ms: duration,
            attack_boxes: vec![],
            has_screen_events: false,
        };
        Some(Motion {
            clock: Clip::new(name, vec![frame], false)?,
            markers: vec![],
            cues: vec![],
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
    fn event(&self, w: &World, t: &Track, s: Signal<'_>, out: &mut Vec<Command>) {
        if needs_rule(t, s) {
            self.1.event(w, t, s, out)
        }
    }
}
static TRIAL: LazyLock<Trial> = LazyLock::new(|| Trial::new(fixture()));

fn setup() -> Settings {
    let mut actor = Actor::default();
    actor.passives.insert(123, 43);
    actor.passives.insert(320, 1);
    let bag = Target::new(
        "bag".into(),
        Pose {
            x: 713.,
            ..actor.pose
        },
        1000,
        "lock".into(),
    );
    Settings {
        selection: Request {
            key: SkillKey::new(3, 3, 123),
            level: 43,
            variant: 0,
            linked: false,
            finish: false,
        },
        actor,
        targets: vec![bag],
        step_ms: 5.,
        seed: 1,
        update_steps: vec![],
        critical_chance: 0.,
        initial: Default::default(),
    }
}

fn simulate(trial: &'static Trial, evade: bool) {
    let mut options = setup();
    if evade {
        options.targets[0].evasion = 1.;
    }
    let mut w = World::new(Arc::new(Scripts("ok")), trial, options);
    w.advance(50.);
    assert!(w.input("A", true));
    assert_eq!(w.last_cast().unwrap().2, Some("autonomous"));
    assert!(w.active().is_none() && w.flag("liveChaser"));
    assert_eq!(w.var("liveChaserStart"), 50.);
    assert!((-30. ..=-29.).contains(&w.var("liveChaserBallX")));
    assert_eq!(w.var("liveChaserBorn"), -1.);
    w.advance(170.);
    assert_eq!(w.var("liveChaserBallX"), -60.);
    assert!(w.var("liveChaserEnd") < 170.);
    assert_eq!(w.objects().len(), 1);
    assert!(w.objects()[0].track.hidden);
    assert_eq!(w.effects().len(), 3);
    assert!(
        w.effects()
            .iter()
            .any(|f| f.track.pose.x == 713. && f.track.pose.z == 111.)
    );
    assert!(w.select(Request {
        key: SkillKey::new(3, 3, 320),
        level: 1,
        ..w.selection()
    }));
    w.advance(255.);
    assert_eq!(w.var("liveChaserBorn"), -1.);
    w.advance(55.);
    assert_eq!(w.objects()[0].track.pose.x, 713.);
    w.advance(1500.);
    assert!(w.effects().is_empty() && w.objects().is_empty());
    assert_eq!(w.targets()[0].hp, 1000);
    let (mut hits, mut count, mut fx, mut released) = (0, 0, 0, 0);
    for e in w.take_events() {
        match e.kind {
            EventKind::Accept { .. } => hits += 1,
            EventKind::Register { object: 23003, .. } => count += 1,
            EventKind::FxCreate { .. } => fx += 1,
            EventKind::FxRelease { .. } => released += 1,
            EventKind::Motion { .. }
            | EventKind::Register { .. }
            | EventKind::Missing { .. }
            | EventKind::Write { .. } => panic!("{:?}", e.kind),
            _ => {}
        }
    }
    assert_eq!((count, fx, released, hits), (1, 4, 4, usize::from(!evade)));
    if evade {
        assert_eq!(w.var("liveChaserBorn"), -1.)
    } else {
        assert!((500. ..520.).contains(&w.var("liveChaserBorn")));
    }
}

#[test]
fn refill_requires_an_accepted_contact_even_after_selection_changes() {
    simulate(&TRIAL, false);
    simulate(&TRIAL, true);
}

#[test]
fn exact_target_and_one_resident_are_required_before_payment() {
    for reason in [
        "empty", "moved", "other", "extra", "air", "left", "mp", "preset", "missing",
    ] {
        let mut options = setup();
        match reason {
            "empty" => options.targets.clear(),
            "moved" => options.targets[0].pose.x += 1.,
            "extra" => options.targets.push(options.targets[0].clone()),
            "other" => options.targets[0].fixed = false,
            "air" => options.actor.pose.z = 30.,
            "left" => options.actor.pose.dir = -1,
            "mp" => options.actor.mp = 0,
            "preset" => {
                options.actor.passives.remove(&320);
            }
            _ => {}
        }
        let mp = options.actor.mp;
        let mut w = World::new(
            Arc::new(Scripts(if reason == "missing" { MARKER } else { "ok" })),
            &*TRIAL,
            options,
        );
        assert!(!w.input("A", true), "{reason}");
        w.advance(1000.);
        assert_eq!(w.actor().mp, mp);
        assert!(!w.flag("liveChaser") && w.objects().is_empty() && w.effects().is_empty());
    }
}

#[test]
fn forged_sequences_and_mixed_forms_are_refused() {
    for (path, bad) in [
        ("/live/delegated/chaser/count", json!(3)),
        ("/live/delegated/chaser/target/0", json!(-100)),
        ("/live/delegated/chaser/retire_ms", json!(120)),
        ("/live/delegated/chaser/refill_after_hit_ms", json!(0)),
        ("/live/delegated/chaser/pull/0/0", json!(1)),
        ("/live/delegated/chaser/visuals/1/pos/0", json!(50)),
        ("/live/delegated/chaser", Value::Null),
        ("/live/delegated/objects/0/attacks/0/box/1", json!(-300)),
        ("/live/delegated/objects/0/rate", json!(100)),
        ("/live/delegated/objects/0/path/2/1/0", json!(150)),
        ("/observation/device/seq", json!(1)),
        ("/observation/device/visuals/1/1", json!(44)),
        ("/live/delegated/chaser/retire_seq", json!(7)),
    ] {
        let mut s = fixture();
        *s.manifest.pointer_mut(path).unwrap() = bad;
        assert!(Cast::decode_in(&s, 0, &CATALOG).is_err(), "{path}");
    }
}

#[test]
fn local_one_orb_routes_when_supplied() {
    let Ok(path) = std::env::var("DNF_CHASER_RULES") else {
        return;
    };
    let rows: Vec<Value> = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(!rows.is_empty());
    for mut row in rows {
        let mut s = fixture();
        s.manifest["live"] = row["live"].take();
        s.manifest["observation"] = row["observation"].take();
        let trial = Box::leak(Box::new(Trial::new(s)));
        simulate(trial, false);
        simulate(trial, true);
    }
}
