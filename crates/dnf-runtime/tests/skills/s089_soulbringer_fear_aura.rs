//! 7142 exposed the Lv23 damage source on 111 and its nested 174 calculation.
//! The other ranks, slow switch, radius and timing below are practice controls.
//! An unnamed range poll or a status on a locked bag cannot prove movement speed.
use dnf_catalog::SkillKind;
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::{rule::Rules, world::EventKind};
use dnf_skills::registry::{REGISTRY, linked, registered};
use serde_json::json;

const AURA: SkillKey = SkillKey::new(0, 2, 89);
const WHIP: SkillKey = SkillKey::new(0, 2, 111);

fn scene(variant: u32) -> Scenario {
    let mut sc = Scenario::new(AURA, variant).unwrap();
    // The bag stays at world x=713 even when facing left.
    sc.options["targets"] =
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    sc
}

fn attack(s: &Session, id: u32, key: &str) -> i64 {
    let w = s.world();
    let request = linked(w, id, Some(0)).unwrap();
    REGISTRY.damage_input(w, request, key, 0.).unwrap().attack
}

fn whip_writes(s: &Session) -> Vec<(&str, i64)> {
    s.events()
        .iter()
        .filter_map(|e| {
            let EventKind::Write {
                target,
                key,
                net,
                damage_input,
                ..
            } = &e.kind
            else {
                return None;
            };
            // Kalla's later ticks have a separate owner. Slot 82 on the
            // actor's attack record still belongs to skill 111.
            if e.skill == SkillKey::new(0, 2, 82) {
                return None;
            }
            assert_eq!(e.skill, WHIP);
            assert_eq!((e.entity, target.as_str(), *net), (0, "1", 0));
            Some((key.as_str(), damage_input.unwrap().attack))
        })
        .collect()
}

fn slows(s: &Session) -> Vec<(f64, &str)> {
    s.events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Status {
                name: "slow",
                target,
                duration,
            } => {
                assert_eq!(*duration, 2000.);
                Some((e.time, target.as_str()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn passive_demos_share_whip_and_keep_the_observed_modifier_sources() {
    let aura = registered(AURA).unwrap();
    assert_eq!(aura.kind, SkillKind::Passive);
    assert_eq!(aura.controls().tags.len(), 3);
    for variant in 0..3 {
        assert_eq!(aura.controls().demonstration(variant), Some(WHIP.id));
    }
    for (id, rank, column, raw) in [
        (25, 11, 2_usize, 150),
        (89, 23, 3, 450),
        (244, 14, 8, 480),
        (341, 7, 0, 320),
    ] {
        let source = registered(SkillKey::new(0, 2, id)).unwrap();
        assert_eq!(source.level, rank);
        assert_eq!(source.manifest["levelRows"][rank as usize - 1][column], raw);
    }
}

#[test]
fn only_disabling_the_whole_passive_removes_the_bonus_from_both_whip_writes() {
    let media = crate::media();
    // Probe 174 separately. Only attack1 and attack2 reach the actor's HP writes.
    for (variant, rank, mastery, first, second) in [
        (0, 23, 4786, 68639, 160445),
        (1, 0, 3269, 47306, 110621),
        (2, 23, 4786, 68639, 160445),
    ] {
        let mut s = Session::new(media.clone(), scene(variant)).unwrap();
        let levels = &s.world().actor().passives;
        let preset = [25, 89, 244, 341, 111].map(|id| levels[&id]);
        assert_eq!(preset, [11, rank, 14, 7, 29]);
        let before = s.events().len();
        assert!(!s.press_skill(AURA, variant));
        assert_eq!(s.events().len(), before);
        assert!(!s.world().held("A"));
        assert_eq!(attack(&s, 174, "attack"), mastery);
        assert_eq!(attack(&s, 111, "attack1"), first);
        assert_eq!(attack(&s, 111, "attack2"), second);

        s.play_to(7000.);
        let r = s.report();
        assert!(r.missing.is_empty() && r.refused.is_empty());
        assert_eq!(r.begin, [(0., WHIP.id)]);
        assert_eq!(r.end.len(), 1);
        assert_eq!((r.end[0].1, r.end[0].2.as_str()), (WHIP.id, "complete"));
        assert_eq!(r.costs.len(), 1);
        assert_eq!(s.world().ready_at(AURA.id), None);
        let request = s.world().last_cast().unwrap().0;
        assert!(request.linked && request.key == WHIP && request.level == 29);
        assert_eq!(whip_writes(&s), [("attack1", first), ("attack2", second)]);
        assert_eq!(s.world().targets()[0].hp, 4_675_375_616);
        if variant == 0 {
            assert_eq!(slows(&s).first().copied(), Some((4.875, "1")));
        } else {
            assert!(slows(&s).is_empty());
            assert!(!s.world().targets()[0].statuses.contains_key("slow"));
        }
    }
}

#[test]
fn one_aura_factor_applies_to_other_skills_even_with_no_target_or_cast() {
    let media = crate::media();
    // 7142 supplied the enabled values. Remove 1.45 before the final -100
    // and truncation, then apply the simulated rank to that same input.
    for (rank, factor) in [(23, 1.45), (1, 1.12), (0, 1.)] {
        let mut sc = Scenario::new(WHIP, 0).unwrap();
        sc.options["passives"] = json!({"89":rank});
        sc.options["targets"] = json!([]);
        let mut s = Session::new(media.clone(), sc).unwrap();
        for (id, key, observed) in [
            (174, "attack", 4786.44238_f64),
            (111, "attack1", 68639.875),
            (111, "attack2", 160445.891),
            (5, "awakeattack", 92284.9219),
            (5, "awakedrive", 82253.4609),
            (36, "attack", 17999.0527),
            (77, "awakeattack1", 34241.082),
        ] {
            if id != 174 {
                assert!(s.select(SkillKey::new(0, 2, id), 0));
            }
            let expected = ((observed + 100.) / 1.45 * factor - 100.) as i64;
            assert_eq!(attack(&s, id, key), expected, "{id}.{key} Lv{rank}");
        }
        assert!(s.report().begin.is_empty());
        s.reset();
        s.play_to(2500.);
        let r = s.report();
        assert_eq!(r.begin, [(0., WHIP.id)]);
        assert!(r.contacts.is_empty() && r.hits.is_empty() && slows(&s).is_empty());
    }
}

#[test]
fn facing_away_misses_whip_but_only_the_aura_switches_gate_slow() {
    let media = crate::media();
    for variant in 0..3 {
        let mut sc = scene(variant);
        sc.options["dir"] = (-1).into();
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.play_to(800.);
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        let r = s.report();
        assert_eq!(r.begin, [(0., WHIP.id)]);
        assert!(r.contacts.is_empty() && r.hits.is_empty());
        assert_eq!(slows(&s).len(), usize::from(variant == 0));

        // Reset during startup clears the cast, timer and target state
        // while keeping the selected practice option.
        s.reset();
        s.play_to(39.);
        assert!(s.world().active().is_some());
        s.reset();
        assert!(s.world().active().is_none() && s.world().last_cast().is_none());
        assert!(s.world().targets()[0].statuses.is_empty());
        assert_eq!(s.world().ready_at(WHIP.id), None);
        assert_eq!(s.world().var("nextAura"), 0.);
        assert_eq!(s.world().actor().mp, 10000);
        s.advance(19.5);
        assert!(s.report().begin.is_empty() && s.report().hits.is_empty());
        assert_eq!(slows(&s).len(), usize::from(variant == 0));
        let rank = if variant == 1 { 0 } else { 23 };
        assert_eq!(s.world().actor().passives[&89], rank);
    }
}

#[test]
fn radius_uses_world_distance_and_separates_hp_lock_from_control_immunity() {
    let media = crate::media();
    let mut sc = scene(0);
    // From (613,255), (264,77) is exactly 275 units. All points are in bounds.
    sc.options["targets"] = json!([
        {"id":"inside","x":887,"y":255,"mode":"mobile"},
        {"id":"edge","x":888,"y":255,"mode":"lock"},
        {"id":"beyond","x":889,"y":255,"mode":"lock"},
        {"id":"back","x":338,"y":255,"mode":"lock"},
        {"id":"diagonal","x":877,"y":332,"mode":"lock"},
        {"id":"outside","x":877,"y":333,"mode":"lock"},
        {"id":"resist","x":713,"y":255,"mode":"lock","controlImmune":true},
        {"id":"immune","x":713,"y":255,"mode":"immune"}
    ]);
    let mut s = Session::new(media, sc).unwrap();
    s.advance(19.5);
    assert_eq!(
        slows(&s),
        [
            (19.5, "inside"),
            (19.5, "edge"),
            (19.5, "back"),
            (19.5, "diagonal")
        ]
    );
    let targets = s.world().targets();
    assert!(!targets[0].fixed && targets[1].fixed);
    assert_eq!(targets[1].statuses["slow"], 2019.5);
    assert!(targets[6].control_immune);
    assert!(s.report().begin.is_empty() && s.report().costs.is_empty());
}

#[test]
fn only_a_due_tick_can_affect_new_arrivals_and_death_stops_refresh() {
    let media = crate::media();
    let mut sc = scene(0);
    // Use an exact 10 ms update grid, independent of animation substeps.
    sc.options["stepMs"] = 10.into();
    sc.options["targets"] = json!([
        {"id":"out","x":888,"mode":"lock"},
        {"id":"in","x":889,"mode":"lock"},
        {"id":"stay","x":713,"mode":"lock"}
    ]);
    sc.inputs.clear();
    for (id, x) in [("out", 889), ("in", 888)] {
        let mut movement = Input::new(1000., "target", true);
        movement.params = json!({"id":id,"x":x,"y":255});
        sc.inputs.push(movement);
    }
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(10.);
    assert_eq!(slows(&s), [(10., "out"), (10., "stay")]);
    s.play_to(2000.);
    let targets = s.world().targets();
    assert_eq!((targets[0].pose.x, targets[1].pose.x), (889., 888.));
    assert_eq!(targets[0].statuses["slow"], 2010.);
    assert!(!targets[1].statuses.contains_key("slow"));
    s.play_to(2010.);
    let targets = s.world().targets();
    assert!(!targets[0].statuses.contains_key("slow"));
    assert_eq!(targets[1].statuses["slow"], 4010.);
    assert_eq!(targets[2].statuses["slow"], 4010.);
    assert_eq!(
        slows(&s),
        [(10., "out"), (10., "stay"), (2010., "in"), (2010., "stay")]
    );
    assert!(s.input("death", true));
    s.advance(2000.);
    assert_eq!(slows(&s).len(), 4);
    assert!(
        s.world()
            .targets()
            .iter()
            .all(|t| !t.statuses.contains_key("slow"))
    );
}

#[test]
fn slow_only_switch_is_local_to_the_demo_and_failed_whip_does_not_gate_the_aura() {
    let media = crate::media();
    for (variant, rank) in [(1, 0), (2, 23)] {
        let mut s = Session::new(media.clone(), scene(variant)).unwrap();
        s.advance(19.5);
        assert!(slows(&s).is_empty());
        assert!(s.press_skill(WHIP, 0));
        s.advance(39.);
        assert!(s.input("A", false));
        s.advance(700.);
        assert!(!s.world().last_cast().unwrap().0.linked);
        assert_eq!(s.world().actor().passives[&89], rank);
        assert_eq!(slows(&s).len(), usize::from(rank > 0));
        let (a, b) = if rank == 0 {
            (47306, 110621)
        } else {
            (68639, 160445)
        };
        assert_eq!(whip_writes(&s), [("attack1", a), ("attack2", b)]);
    }

    let mut sc = scene(0);
    sc.options["mp"] = 0.into();
    let mut s = Session::new(media, sc).unwrap();
    s.play_to(800.);
    let r = s.report();
    assert_eq!(r.refused, [(0., "mp".to_owned())]);
    assert!(r.begin.is_empty() && r.costs.is_empty() && r.hits.is_empty());
    assert_eq!(s.world().ready_at(WHIP.id), None);
    assert_eq!(slows(&s), [(19.5, "1")]);
}
