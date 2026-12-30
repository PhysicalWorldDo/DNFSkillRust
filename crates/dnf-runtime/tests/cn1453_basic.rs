//! Basic Training and the passive dash-attack continuation in the CN trial.
#[path = "cn1453_basic/combo.rs"]
mod combo;
#[path = "cn1453_basic/dash.rs"]
mod dash_motion;

use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::rule::Rules;
use dnf_skills::registry::REGISTRY;
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn start(passives: Value) -> Session {
    let mut scene = Scenario::new(SkillKey::new(14, 5, 304), 0).unwrap();
    // Isolate Basic Training from the 7142 opening buff.
    scene.options["prepared"] = false.into();
    scene.options["passives"] = passives;
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

fn coefficient(s: &Session, id: u32, name: &str) -> Option<i64> {
    let w = s.world();
    let mut r = w.selection();
    r.key.id = id;
    r.level = w.actor().passives[&id];
    REGISTRY
        .damage_input(w, r, name, 0.)
        .map(|d| d.attack + 100)
}

#[test]
fn essential_training_affects_six_basic_slots_without_creating_a_tool_attack() {
    for (level, per_mille) in [(0, 1000.), (1, 1500.), (2, 1587.), (200, 27395.)] {
        let s = start(json!({"174":level,"284":0,"306":0,"310":0,"314":0}));
        for (key, base) in [
            ("attack1", 180.),
            ("attack2", 220.),
            ("attack3", 260.),
            ("attack4", 340.),
            ("dash_attack", 500.),
            ("jump_attack", 1500.),
        ] {
            let expected = (base * per_mille / 1000.) as i64;
            assert_eq!(coefficient(&s, 174, key), Some(expected), "{key} Lv{level}");
        }
        assert_eq!(coefficient(&s, 174, "tool_data"), None);
    }
}

#[test]
fn second_upper_uses_uppercut_rank_instead_of_its_own_passive_rank() {
    for uppercut in [1, 10, 20] {
        let s = start(json!({"174":1,"284":0,"287":uppercut,"306":0,"310":0,"314":0}));
        let direct = coefficient(&s, 287, "attack").unwrap();
        assert_eq!(coefficient(&s, 289, "attack"), Some(direct));
        assert_eq!(coefficient(&s, 289, "dash_attack"), None);
        if uppercut == 1 {
            assert_eq!(direct, 282);
        }
    }
    for passives in [json!({"287":0}), json!({"289":0})] {
        assert_eq!(coefficient(&start(passives), 289, "attack"), None);
    }
}

fn practice(passives: Value) -> Session {
    let mut scene = Scenario::new(SkillKey::new(14, 5, 304), 2).unwrap();
    scene.options["passives"] = passives;
    scene.options["targets"] = json!([{"dx":80., "mode":"lock", "fixed":true}]);
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

fn tap(s: &mut Session, key: &str) {
    assert!(s.input(key, true), "{key} {:?}", s.report().refused);
    s.input(key, false);
}

fn hits(s: &Session) -> Vec<(u32, &str)> {
    use dnf_sim::world::EventKind;
    s.events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write {
                key,
                damage_input: Some(_),
                ..
            } => Some((e.skill.id, key.as_str())),
            _ => None,
        })
        .collect()
}

fn recover(s: &mut Session) {
    for _ in 0..250 {
        if s.world().active().is_none() {
            return;
        }
        s.advance(8.);
    }
    panic!(
        "did not recover: {:?}",
        s.world()
            .active()
            .map(|t| (&t.stage.motion, t.frame, t.pose))
    );
}

#[test]
fn grounded_punches_cycle_once_per_press_and_do_not_consume_the_selected_vp() {
    let mut s = practice(json!({}));
    let resources = (s.world().actor().mp, s.world().actor().cubes);
    for slot in ["attack1", "attack2", "attack3", "attack4", "attack1"] {
        tap(&mut s, "X");
        let t = s.world().active().unwrap();
        assert_eq!(
            (t.skill(), t.variant(), t.stage.motion.as_str()),
            (174, 0, slot)
        );
        recover(&mut s);
        assert_eq!(hits(&s).last(), Some(&(174, slot)));
    }
    assert_eq!(hits(&s).len(), 5);
    assert_eq!(resources, (s.world().actor().mp, s.world().actor().cubes));
    assert_eq!(s.world().selection().key.id, 304);
    assert_eq!(s.world().selection().variant, 2);
    assert_eq!(s.world().cooldown(304), 0.);
    s.advance(800.);
    tap(&mut s, "X");
    assert_eq!(s.world().active().unwrap().stage.motion, "attack1");
}

#[test]
fn basic_hits_carry_fractional_tension_into_the_next_punch_and_uppercut() {
    // K03-37404-holdx: +1 at 2301.854, 4743.483 and 7410.109 ms
    // in addition to 310's natural +2 pulses. Isolate the hit component.
    let mut s = practice(json!({"310":0}));
    for count in 1..=30 {
        tap(&mut s, "X");
        recover(&mut s);
        assert_eq!(hits(&s).len(), count);
        let charge = s.world().var("infighterTension") as usize;
        assert_eq!(charge, 10 * count);
        assert_eq!(charge / 100, count / 10);
    }
    s.reset();
    for _ in 0..6 {
        tap(&mut s, "X");
        recover(&mut s);
    }
    // K01: six punches, then dash + Second Upper cross one integer.
    dash(&mut s);
    s.advance(80.);
    tap(&mut s, "X");
    recover(&mut s);
    assert_eq!(s.world().var("infighterTension"), 7. * 10. + 75.);

    let mut scene = Scenario::new(SkillKey::new(14, 5, 304), 0).unwrap();
    scene.options["passives"] = json!({"310":0});
    scene.options["targets"] = json!([]);
    let mut empty = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    tap(&mut empty, "X");
    recover(&mut empty);
    assert!(hits(&empty).is_empty());
    assert_eq!(empty.world().var("infighterTension"), 0.);
}

#[test]
fn trial_walk_and_double_tap_run_use_distinct_7142_speeds() {
    let mut s = practice(json!({}));
    let x = s.initial_pose().x;
    assert!(s.input("right", true));
    s.advance(100.);
    let walked = s.world().actor().pose.x - x;
    assert!((walked - 19.).abs() < 0.1);
    s.input("right", false);
    s.advance(20.);
    assert!(s.input("right", true));
    s.advance(100.);
    let ran = s.world().actor().pose.x - x - walked;
    assert!((ran - 38.).abs() < 0.1);
}

fn dash(s: &mut Session) {
    tap(s, "right");
    s.advance(20.);
    assert!(s.input("right", true));
    tap(s, "X");
    s.input("right", false);
    assert_eq!(s.world().active().unwrap().stage.motion, "dashAttack");
}

#[test]
fn second_upper_spends_its_own_cooldown_with_the_tension_discount() {
    // CN 7142 ke188-289 shows 1.8 s. The parent Uppercut is still ready.
    for (tension, expected) in [(0, 2000.), (1, 1800.)] {
        let mut s = practice(json!({"285":tension}));
        dash(&mut s);
        s.advance(80.);
        tap(&mut s, "X");
        recover(&mut s);
        let began = s
            .events()
            .iter()
            .find(|e| {
                e.skill.id == 289 && matches!(e.kind, dnf_sim::world::EventKind::Begin { .. })
            })
            .unwrap()
            .time;
        assert_eq!(s.world().cooldown(289) + s.world().now() - began, expected);
        assert_eq!(s.world().cooldown(287), 0.);
    }
}

#[test]
fn second_upper_needs_its_dash_marker_a_second_press_and_both_learned_skills() {
    for (levels, press, expected) in [
        (json!({}), true, true),
        (json!({}), false, false),
        (json!({"289":0}), true, false),
        (json!({"287":0}), true, false),
    ] {
        let mut s = practice(levels);
        let mp = s.world().actor().mp;
        dash(&mut s);
        s.advance(80.);
        if press {
            assert_eq!(s.input("X", true), expected);
            s.input("X", false);
        }
        assert_eq!(s.world().active().unwrap().skill(), 174);
        recover(&mut s);
        assert_eq!(hits(&s).first(), Some(&(174, "dash_attack")));
        assert_eq!(hits(&s).contains(&(289, "attack")), expected);
        assert_eq!(s.world().cooldown(289) > 0., expected);
        assert_eq!(s.world().cooldown(287), 0.);
        assert_eq!(s.world().actor().mp, mp);
    }
}

#[test]
fn aerial_punch_keeps_the_takeoff_clock_and_hands_back_control_at_landing() {
    for attack in [false, true] {
        let mut s = practice(json!({}));
        tap(&mut s, "jump");
        assert_eq!(s.world().actor().pose.z, 0.);
        s.advance(180.);
        let height = s.world().actor().pose.z;
        assert!(height > 0.);
        if attack {
            tap(&mut s, "X");
            assert_eq!(s.world().actor().pose.z, height);
            assert_eq!(s.world().active().unwrap().stage.motion, "jumpAttack");
        }
        s.advance(150.);
        assert!(s.world().actor().pose.z > height);
        assert!(!s.press_skill(SkillKey::new(14, 5, 304), 0));
        recover(&mut s);
        assert_eq!(s.world().actor().pose.z, 0.);
        assert_eq!(hits(&s).contains(&(174, "jump_attack")), attack);
        assert!(s.world().now() < 1200.);
    }
}

#[test]
fn missed_air_punch_returns_to_descent_without_losing_the_flight_clock() {
    let mut scene = Scenario::new(SkillKey::new(14, 5, 304), 0).unwrap();
    scene.options["targets"] = json!([]);
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    let x0 = s.world().actor().pose.x;
    assert!(s.input("right", true));
    tap(&mut s, "jump");
    s.advance(125.);
    s.input("right", false);
    let x = s.world().actor().pose.x;
    assert!((x - x0 - 5.).abs() < 1.);
    tap(&mut s, "X");
    let start = s.world().now();
    while s
        .world()
        .active()
        .is_some_and(|t| t.stage.motion == "jumpAttack")
    {
        s.advance(4.);
        assert!(s.world().now() < 550.);
    }
    assert!((s.world().now() - start - 362.5).abs() <= 10.);
    assert_eq!(s.world().active().unwrap().frame, 5);
    assert!(!s.input("X", true));
    s.input("X", false);
    s.advance(544. - s.world().now());
    assert!((s.world().actor().pose.z - 148.5).abs() < 1.);
    while s.world().actor().pose.z > 0. {
        s.advance(4.);
        assert!(s.world().now() < 1100.);
    }
    assert!((s.world().now() - 988.).abs() <= 10.);
    assert_eq!(s.world().actor().pose.x, x);
    recover(&mut s);
    assert!(hits(&s).is_empty());
}

#[test]
fn ground_and_dash_cancels_obey_executable_states_and_cost_gates() {
    let mut s = practice(json!({}));
    dash(&mut s);
    assert!(!s.press_skill(SkillKey::new(14, 5, 299), 0));
    assert_eq!(s.world().active().unwrap().stage.motion, "dashAttack");
    assert!(s.press_skill(SkillKey::new(14, 5, 304), 0));
    assert_eq!(s.world().active().unwrap().skill(), 304);
    s.reset();
    tap(&mut s, "X");
    assert!(s.press_skill(SkillKey::new(14, 5, 299), 0));
    assert_eq!(s.world().active().unwrap().skill(), 299);
    let mut unavailable = practice(json!({"303":0}));
    tap(&mut unavailable, "X");
    assert!(!unavailable.press_skill(SkillKey::new(14, 5, 303), 0));
    assert_eq!(unavailable.world().active().unwrap().skill(), 174);
}

fn backstep(s: &mut Session) -> bool {
    assert!(s.input("down", true));
    let accepted = s.input("jump", true);
    s.input("jump", false);
    s.input("down", false);
    accepted
}

#[test]
fn ordinary_backstep_needs_one_mp_and_neither_invincibility_nor_escape_cooldown() {
    for passives in [json!({}), json!({"170":0})] {
        let mut s = practice(passives);
        let mp = s.world().actor().mp;
        let start = s.initial_pose();
        assert!(backstep(&mut s));
        let t = s.world().active().unwrap();
        assert_eq!(t.skill(), 169);
        assert_eq!(s.world().actor().mp, mp - 1);
        assert!(!s.world().has("invincible"));
        assert!(!backstep(&mut s));
        s.advance(204.);
        assert_eq!(s.world().active().unwrap().frame, 5);
        assert!((s.world().actor().pose.z - 30.75).abs() < 1.);
        recover(&mut s);
        assert!((s.world().now() - 408.3).abs() <= 10.);
        let end = s.world().actor().pose;
        assert_eq!(end.x, start.x - 153. * f64::from(start.dir));
        assert_eq!((end.y, end.z, end.dir), (start.y, 0., start.dir));
        assert_eq!(s.world().cooldown(170), 0.);
        assert!(hits(&s).is_empty());
        assert!(s.report().missing.is_empty());
    }
    assert!(!backstep(&mut practice(json!({"169":0}))));
    let mut scene = Scenario::new(SkillKey::new(14, 5, 304), 0).unwrap();
    scene.options["mp"] = 0.into();
    let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    assert!(!backstep(&mut s));
    assert!(s.world().active().is_none());
}

#[test]
fn escape_backstep_interrupts_skills_with_an_unreduced_independent_cooldown() {
    let mut s = practice(json!({"296":0}));
    tap(&mut s, "A");
    let cost = s.world().actor().mp;
    let cd = s.world().cooldown(304);
    assert!(backstep(&mut s));
    assert_eq!(s.world().active().unwrap().skill(), 170);
    assert_eq!(s.world().actor().mp, cost - 1);
    assert_eq!(s.world().cooldown(170), 40000.);
    assert_eq!(s.world().cooldown(304), cd);
    let hp = s.world().actor().hp;
    s.advance(790.);
    assert!(s.world().has("invincible"));
    tap(&mut s, "damage");
    assert_eq!(s.world().actor().hp, hp);
    assert!(!s.world().has("infighterHurt"));
    assert!(backstep(&mut s));
    assert_eq!(s.world().active().unwrap().skill(), 169);
    recover(&mut s);
    assert!(!s.world().has("invincible"));
    tap(&mut s, "damage");
    assert_eq!(s.world().actor().hp, hp - 100);
    assert!(!backstep(&mut s));
    assert!(s.world().active().is_none());
}

#[test]
fn hurt_or_knockdown_opens_the_shorter_escape_once_and_requires_a_real_hit() {
    let mut s = practice(json!({"296":0}));
    tap(&mut s, "damage");
    s.advance(300.);
    assert!(backstep(&mut s));
    assert_eq!(s.world().cooldown(170), 30000.);
    assert!(!s.world().has("infighterHurt"));
    s.reset();
    tap(&mut s, "damage");
    s.advance(520.);
    assert!(backstep(&mut s));
    assert_eq!(s.world().active().unwrap().skill(), 169);
    let mut scene = Scenario::new(SkillKey::new(14, 5, 304), 0).unwrap();
    scene.options["state"] = "down".into();
    let mut fallen = Session::new(Arc::clone(&MEDIA), scene).unwrap();
    assert!(backstep(&mut fallen));
    assert!(!fallen.world().flag("down"));
    assert_eq!(fallen.world().cooldown(170), 30000.);
    let mut armored = practice(json!({"296":0}));
    assert!(armored.press_skill(SkillKey::new(14, 5, 315), 0));
    assert!(armored.world().has("superArmor"));
    tap(&mut armored, "damage");
    assert!(!armored.world().has("infighterHurt"));
}

#[test]
fn escape_backstep_refuses_awakening_air_and_unlearned_without_interrupting() {
    for (id, levels) in [
        (316, json!({})),
        (304, json!({"170":0})),
        (304, json!({"169":0})),
    ] {
        let mut s = practice(levels);
        assert!(s.press_skill(SkillKey::new(14, 5, id), 0));
        let mp = s.world().actor().mp;
        assert!(!backstep(&mut s));
        assert_eq!(s.world().active().unwrap().skill(), id);
        assert_eq!(s.world().actor().mp, mp);
        assert_eq!(s.world().cooldown(170), 0.);
    }
    let mut airborne = practice(json!({}));
    tap(&mut airborne, "jump");
    airborne.advance(250.);
    assert!(!backstep(&mut airborne));
    assert!(airborne.world().actor().pose.z > 0.);
}
