//! PRE58/PRE59, CN trial 7142. The blue #29 icon persists through
//! a manual reapplication. The damage and off-state tests isolate the
//! SKL columns separately from the observed preset.
use super::{EventKind, REGISTRY, Rules, Session, SkillKey, json, scenario, start};

const BUFF: &str = "bodySpiritBecomeOne";

fn opening(level: u32, prepared: bool) -> Session {
    let mut scene = scenario(
        302,
        0,
        json!({
            "174":0, "284":0, "296":0, "299":level, "306":0, "310":0, "314":0
        }),
    );
    scene.options["prepared"] = prepared.into();
    scene.options["targets"] = json!([]);
    start(scene)
}

fn press(s: &mut Session, id: u32) -> bool {
    let ok = s.press_skill(SkillKey::new(14, 5, id), 0);
    s.input("A", false);
    ok
}

fn first_attack(s: &Session) -> i64 {
    let w = s.world();
    let mut r = w.selection();
    r.key.id = 174;
    r.level = 0;
    REGISTRY.damage_input(w, r, "attack1", 0.).unwrap().attack + 100
}

fn span(s: &mut Session, id: u32) -> f64 {
    let start = s.world().now();
    assert!(press(s, id));
    while s.world().active().is_some() && s.world().now() - start < 3000. {
        s.advance(2.);
    }
    assert!(s.world().active().is_none());
    s.world().now() - start
}

#[test]
fn spirit_uses_the_learned_columns_once_at_each_rank_and_clears_on_reset() {
    for (level, power, speed) in [
        (0, 0., 0.),
        (1, 0.22, 0.01),
        (10, 0.40, 0.10),
        (20, 0.60, 0.20),
    ] {
        for prepared in [true, false] {
            let mut s = opening(level, prepared);
            let pre = prepared && level > 0;
            assert_eq!(s.world().has(BUFF), pre);
            assert_eq!(
                s.world().var("bodySpiritSpeed"),
                if pre { speed } else { 0. }
            );
            assert_eq!(s.world().cooldown(299), 0.);
            assert_eq!(
                first_attack(&s),
                if pre {
                    (180.0_f32 * (1. + power) as f32) as i64
                } else {
                    180
                }
            );
            if level == 0 {
                assert!(!press(&mut s, 299));
                assert!(!s.world().has(BUFF));
                continue;
            }
            assert!(press(&mut s, 299));
            s.advance(340.);
            assert_eq!(s.world().has(BUFF), pre);
            s.advance(44.);
            assert!(s.world().has(BUFF));
            assert_eq!(s.world().var("bodySpiritPower"), power);
            assert_eq!(s.world().var("bodySpiritSpeed"), speed);
            assert_eq!(first_attack(&s), (180.0_f32 * (1. + power) as f32) as i64);
            let active = s.world().buffs().get(BUFF).unwrap();
            assert_eq!(active.origin.request.key.id, 299);
            assert!((active.start - 360.).abs() <= 10.);
            assert_eq!(
                s.events()
                    .iter()
                    .filter(|e| matches!(e.kind, EventKind::RefreshBuff { key: BUFF, .. }))
                    .count(),
                usize::from(pre)
            );
            s.advance(650.);
            assert!(s.report().hits.is_empty() && s.report().contacts.is_empty());
            s.reset();
            assert_eq!(s.world().has(BUFF), pre);
            assert_eq!(
                s.world().var("bodySpiritPower"),
                if pre { power } else { 0. }
            );
        }
    }
}

#[test]
fn no_second_attack_speed_increment_after_refreshing_the_7142_preset() {
    for (refresh, reference) in [(false, 1700.399), (true, 1697.775)] {
        let mut scene = scenario(302, 0, json!({}));
        scene.options["targets"] = json!([]);
        let mut s = start(scene);
        assert!(s.world().has(BUFF));
        if refresh {
            let ms = span(&mut s, 299);
            assert!((ms - 798.617).abs() <= 10., "299 {ms}");
        }
        span(&mut s, 315);
        assert!(s.world().flag("infighterAggressive"));
        let ms = span(&mut s, 302);
        assert!((ms - reference).abs() <= 10., "302 {ms}");
    }
    let durations = [(0, true), (10, false), (1, true), (10, true), (20, true)]
        .map(|(level, prepared)| span(&mut opening(level, prepared), 302));
    assert_eq!(durations[0], durations[1]);
    assert!(
        durations[1..].windows(2).all(|v| v[0] > v[1]),
        "{durations:?}"
    );
}
