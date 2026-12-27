//! Simulator fixtures for two independent RX-78 routes, not client captures.
use super::*;

const BODY: &str = "monster/gunner/robot/rx78_ani/boom.ani";
const OTHER: &str = "monster/character/atgunner/rx78_ani/boom.ani";
const TIMER: &str = "passiveobject/common/animation/fireexplosion.ani";

fn male(left: bool) -> SkillRecord {
    let mut objects = Vec::new();
    let mut visuals = Vec::new();
    for (i, (x, y, at)) in [(145, 10, 840), (164, 1, 1875)].into_iter().enumerate() {
        let reverse = left && i == 1;
        objects.push(
            json!({"id":22214,"motion":TIMER,"pos":[x,y,20],"at":at as f64+0.25,
            "ms":405,"reverse":reverse,"rate":100,
            "attacks":[{"at":1,"end":405,"box":[-65,-20,-20,130,40,60]}]}),
        );
        if !reverse {
            visuals.push(
                json!({"template":60002,"registration":31-i,"release_seq":61+10*i,
                "child_index":i,"unit":101-i,"child_unit":102+i,"motion":BODY,
                "pos":[x-40,y,0],"reverse":false,"depth":1,"at":at-290,
                "frame":4,"ms":290,"end":at+410}),
            );
        }
    }
    visuals.reverse();
    let mut s = fixture(
        json!({"key":"2:3:27","action":130,"level":56,"stages":[],"mp":13,
        "delegated":{"passive":119,"notify_seq":10,"objects":objects,"rx_visuals":visuals}}),
    );
    (s.job, s.branch, s.skill, s.level, s.maximum, s.action) = (2, 3, 27, 56, 60, Some(130));
    s.manifest["observation"] = json!({"device":{"kind":"passive_call","skill":119,
        "input_seq":5,"notify_seq":10,"seq":20,"registrations":[40,65],"releases":[60,70]}});
    s
}

fn female() -> SkillRecord {
    let mut s = fixture(json!({"key":"5:1:27","action":99,"level":56,"mp":13,
        "stages":[{"motion":"character/gunner/atanimation/setrobot.ani","rate":60.299999,"ms":255}],
        "rx_visuals":[{"template":914,"registration":30,"release_seq":95,"unit":100,
        "motion":OTHER,"pos":[88,0,0],"reverse":false,"depth":1,"at":410,"end":795,
        "frame":4,"ms":290}]}));
    (s.job, s.branch, s.skill, s.level, s.maximum, s.action) = (5, 1, 27, 56, 60, Some(99));
    s
}

fn decode(s: SkillRecord) -> Result<Trial, &'static str> {
    let (_, mut catalog) = passive_catalog(s.clone());
    let p = &mut catalog.professions[0];
    (p.job, p.branch) = (s.job, s.branch);
    let passive = &mut p.skills[1];
    (
        passive.job,
        passive.branch,
        passive.skill,
        passive.level,
        passive.maximum,
    ) = (s.job, s.branch, 119, 14, 20);
    let cast = Cast::decode_in(&s, 0, &catalog)?;
    Ok(Trial(s, cast))
}

static PAIR: LazyLock<Trial> = LazyLock::new(|| decode(male(false)).unwrap());
static SINGLE: LazyLock<Trial> = LazyLock::new(|| decode(male(true)).unwrap());
static ACTOR: LazyLock<Trial> = LazyLock::new(|| decode(female()).unwrap());

#[test]
fn rejects_incomplete_device_and_rebound_or_modified_visuals() {
    for (path, bad) in [
        ("/observation/device/input_seq", json!(11)),
        ("/observation/device/registrations", json!([40])),
        ("/observation/device/releases", json!([60, 60])),
        ("/live/delegated/rx_visuals", json!([])),
        ("/live/delegated/rx_visuals/1/template", json!(914)),
        ("/live/delegated/rx_visuals/1/unit", json!(100)),
        ("/live/delegated/rx_visuals/1/registration", json!(40)),
        ("/live/delegated/rx_visuals/0/release_seq", json!(70)),
        ("/live/delegated/rx_visuals/1/release_seq", json!(71)),
        ("/live/delegated/rx_visuals/0/child_index", json!(0)),
        ("/live/delegated/rx_visuals/0/child_unit", json!(100)),
        ("/live/delegated/rx_visuals/0/pos", json!([105, 10, 0])),
        ("/live/delegated/rx_visuals/0/reverse", json!(true)),
        ("/live/delegated/rx_visuals/0/motion", json!(OTHER)),
        ("/live/delegated/rx_visuals/0/end", json!(1880)),
        ("/live/delegated/rx_visuals/1/at", json!(551)),
        ("/live/delegated/rx_visuals/1/ms", json!(450)),
        ("/live/delegated/rx_visuals/1/frame", json!(0)),
        ("/live/delegated/objects/0/id", json!(22305)),
        ("/live/delegated/objects/1/motion", json!("shot.ani")),
        ("/live/delegated/objects/1/reverse", json!(true)),
        ("/live/delegated/objects/0/attacks", json!([])),
    ] {
        let mut s = male(false);
        *s.manifest.pointer_mut(path).unwrap() = bad;
        assert!(decode(s).is_err(), "{path}");
    }
    let mut partial = male(true);
    partial.manifest["live"]["delegated"]["objects"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(decode(partial).is_err());
    let mut hidden = male(true);
    hidden.manifest["live"]["delegated"]["objects"][1]["reverse"] = json!(false);
    assert!(decode(hidden).is_err());
    let mut mix = male(false);
    mix.manifest["live"]["delegated"]["summon_visuals"] = json!([]);
    assert!(decode(mix).is_err());
}

#[test]
fn rejects_other_skills_false_child_ownership_and_wrong_actor_route() {
    for (path, bad) in [
        ("/rx_visuals", json!([])),
        ("/rx_visuals/0/template", json!(60002)),
        ("/rx_visuals/0/pos", json!([30, 0, 0])),
        ("/rx_visuals/0/motion", json!(BODY)),
        ("/rx_visuals/0/depth", json!(-1)),
        ("/rx_visuals/0/at", json!(550)),
        ("/rx_visuals/0/end", json!(700)),
        ("/rx_visuals/0/frame", json!(5)),
        ("/rx_visuals/0/ms", json!(160)),
        ("/stages/0/motion", json!("other.ani")),
        ("/stages/0/rate", json!(100)),
    ] {
        let mut s = female();
        *s.manifest["live"].pointer_mut(path).unwrap() = bad;
        assert!(decode(s).is_err(), "{path}");
    }
    for name in ["child_index", "child_unit", "damage"] {
        let mut s = female();
        s.manifest["live"]["rx_visuals"][0][name] = json!(1);
        assert!(decode(s).is_err(), "{name}");
    }
    let mut other = female();
    other.branch = 2;
    other.manifest["live"]["key"] = json!("5:2:27");
    assert!(decode(other).is_err());
    let mut old = female();
    old.manifest["live"]
        .as_object_mut()
        .unwrap()
        .remove("rx_visuals");
    assert!(decode(old).is_ok());
}

#[derive(Clone, Copy, PartialEq)]
enum Scripts {
    Valid,
    MissingBody,
    MissingOverlay,
    BadBody,
    BadOverlay,
    VisibleTimer,
}

impl Library for Scripts {
    fn has_image(&self, _: SkillKey, name: &str) -> bool {
        match name {
            TIMER => *self == Self::VisibleTimer,
            BODY | OTHER => *self != Self::MissingBody,
            _ if name.ends_with("/boomeffect.ani") => *self != Self::MissingOverlay,
            _ => true,
        }
    }

    fn motion(&self, key: SkillKey, name: &str, rate: f64) -> Option<Motion> {
        let mut motion = Media.motion(key, name, rate)?;
        if !name.contains("/rx78_ani/") {
            return Some(motion);
        }
        let edges: &[f64] = match (name, self) {
            (BODY | OTHER, Self::BadBody) => &[0., 40., 80., 120., 150., 200., 450., 450.],
            (BODY | OTHER, _) => &[0., 40., 80., 120., 160., 200., 450., 450.],
            (_, Self::BadOverlay) => &[0., 160., 200., 450.],
            _ => &[0., 160., 200., 450., 450.],
        };
        let frames = edges
            .windows(2)
            .enumerate()
            .map(|(i, x)| ClipFrame {
                frame: i as i32,
                start_ms: x[0],
                end_ms: x[1],
                attack_boxes: vec![],
                has_screen_events: false,
            })
            .collect();
        motion.clock = Clip::new(name, frames, false)?.at_rate(rate)?;
        Some(motion)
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

fn room(trial: &'static Trial, dir: i32, scripts: Scripts) -> World {
    let mut config = settings(dir, &[145.], None);
    config.selection.key = trial.0.key();
    config.selection.level = trial.0.level;
    config.actor.passives.insert(119, 14);
    World::new(Arc::new(scripts), trial, config)
}

fn check_pose(w: &World, name: &str, pose: Pose, dx: f64, dy: f64, ms: f64) {
    assert_eq!(w.effects().len(), 1);
    let t = &w.effects()[0].track;
    assert_eq!(t.motion.clock.path, name);
    assert_eq!(t.rate, 1.);
    assert_eq!(t.elapsed, 160. + ms);
    assert_eq!(t.frame, if ms < 40. { 4 } else { 5 });
    assert_eq!(t.pose.x, pose.x + f64::from(pose.dir) * dx);
    assert_eq!(t.pose.y, pose.y + dy);
    assert_eq!(t.pose.dir, pose.dir);
}

#[test]
fn independent_pair_clocks_survive_actor_turn_and_keep_both_contacts() {
    for trial in [&*PAIR, &*SINGLE] {
        for dir in [-1, 1] {
            let mut w = room(trial, dir, Scripts::Valid);
            w.advance(95.);
            let pose = w.actor().pose;
            assert!(w.input("A", true));
            assert!(w.active().is_none());
            assert!(w.input(if dir == 1 { "left" } else { "right" }, true));
            w.advance(545.);
            assert_ne!(w.actor().pose.x, pose.x);
            assert_eq!(w.actor().pose.dir, -dir);
            assert!(w.effects().is_empty() && w.objects().is_empty());
            w.advance(5.);
            check_pose(&w, BODY, pose, 105., 10., 0.);
            w.advance(40.);
            check_pose(&w, BODY, pose, 105., 10., 40.);
            w.advance(245.);
            check_pose(&w, BODY, pose, 105., 10., 285.);
            w.advance(5.);
            assert!(w.effects().is_empty() && w.objects().is_empty());
            w.advance(5.);
            assert_eq!(w.objects().len(), 1);
            assert_eq!(w.objects()[0].track.object, Some(22214));
            w.advance(740.);
            if std::ptr::eq(trial, &*PAIR) {
                check_pose(&w, BODY, pose, 124., 1., 0.);
            } else {
                assert!(w.effects().is_empty());
            }
            w.advance(750.);
            assert!(w.effects().is_empty() && w.objects().is_empty());
            assert_eq!(contacts(&w), vec!["t0", "t0"]);
            assert_eq!(w.actor().mp, 9987);
        }
    }
}

#[test]
fn setrobot_keeps_its_stage_and_rebuilds_the_observed_tail_after_recovery() {
    for dir in [-1, 1] {
        for chunks in [vec![410.], vec![100., 155., 150., 5.]] {
            let mut w = room(&ACTOR, dir, Scripts::Valid);
            w.advance(65.);
            let pose = w.actor().pose;
            assert!(w.input("A", true));
            assert_eq!(
                w.active().unwrap().stage.motion,
                "character/gunner/atanimation/setrobot.ani"
            );
            assert!(w.input(if dir == 1 { "left" } else { "right" }, true));
            for dt in chunks {
                w.advance(dt);
                if w.now() < 475. {
                    assert!(w.effects().is_empty());
                }
            }
            assert!(w.active().is_none());
            assert_ne!(w.actor().pose.x, pose.x);
            check_pose(&w, OTHER, pose, 88., 0., 0.);
            w.advance(35.);
            check_pose(&w, OTHER, pose, 88., 0., 35.);
            w.advance(5.);
            check_pose(&w, OTHER, pose, 88., 0., 40.);
            w.advance(250.);
            assert!(w.effects().is_empty() && w.objects().is_empty() && contacts(&w).is_empty());
            assert_eq!(w.actor().mp, 9987);
            assert_eq!(
                w.events()
                    .iter()
                    .filter(|e| matches!(e.kind, EventKind::FxCreate { .. }))
                    .count(),
                1
            );
            assert_eq!(
                w.events()
                    .iter()
                    .filter(|e| matches!(e.kind, EventKind::FxRelease { .. }))
                    .count(),
                1
            );
        }
    }
}

#[test]
fn invalid_media_or_visible_timer_refuse_before_payment() {
    for trial in [&*ACTOR, &*PAIR] {
        for scripts in [
            Scripts::MissingBody,
            Scripts::MissingOverlay,
            Scripts::BadBody,
            Scripts::BadOverlay,
            Scripts::VisibleTimer,
        ] {
            if trial.0.job == 5 && scripts == Scripts::VisibleTimer {
                continue;
            }
            let mut w = room(trial, 1, scripts);
            assert!(!w.input("A", true));
            w.advance(1600.);
            assert_eq!(w.actor().mp, 10000);
            assert!(w.last_cast().is_none() && w.effects().is_empty() && w.objects().is_empty());
        }
    }
}
