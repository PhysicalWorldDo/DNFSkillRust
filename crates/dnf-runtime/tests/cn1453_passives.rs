//! CN 56.8.12.0, trial 7142. Exercise actual plans and resource checks
//! without replacing the actor or granting a hit.
#[path = "cn1453_passives/spirit.rs"]
mod spirit;

use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::{rule::Rules, world::EventKind};
use dnf_skills::registry::REGISTRY;
use serde_json::{Value, json};
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn scenario(id: u32, vp: u32, passives: Value) -> Scenario {
    let mut s = Scenario::new(SkillKey::new(14, 5, id), vp).unwrap();
    s.options["passives"] = passives;
    s
}

fn start(scene: Scenario) -> Session {
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

fn paid(mut s: Session) -> (i64, f64) {
    let before = s.world().actor().mp;
    s.play_to(8.);
    let (mp, cd) = s
        .events()
        .iter()
        .find_map(|e| match e.kind {
            EventKind::Cost { mp, cooldown, .. } => Some((mp, cooldown)),
            _ => None,
        })
        .unwrap();
    assert_eq!(before - s.world().actor().mp, mp);
    (mp, cd)
}

#[test]
fn trial_costs_match_the_equipped_skill_tooltips_before_resource_checks() {
    // CN 7142 PID 23016, K skill evolution and equipped shortcuts. These
    // are UI costs, distinct from HP writes on the infinite practice bag.
    for (id, vp, mp) in [
        (286, 0, 51),
        (288, 0, 2),
        // ke188-291p1: rank 53, no physical weapon modifier.
        (291, 0, 98),
        // kc187-288 is Holy Combo. kc187-297 and -298 are Fake Twist
        // and Holy Hammer respectively, identified by their panel title.
        (292, 0, 31),
        (293, 0, 122),
        // ki187-294p1: rank 48, 200 raw MP. Integer permille gives 189.
        (294, 0, 188),
        (295, 0, 220),
        (297, 0, 383),
        (298, 0, 201),
        (300, 0, 848),
        (301, 0, 243),
        (302, 0, 417),
        (302, 1, 208),
        (303, 0, 756),
        (304, 1, 756),
        (305, 2, 1551),
        (307, 0, 2291),
        (308, 0, 739),
        (309, 1, 1079),
        (309, 2, 539),
        (311, 1, 2343),
        (312, 2, 2349),
        (313, 0, 2789),
        (315, 0, 1594),
        (316, 0, 3834),
    ] {
        let mut scene = scenario(id, vp, json!({}));
        scene.options["mp"] = mp.into();
        let mut allowed = start(scene.clone());
        let key = allowed.scene().key;
        assert!(allowed.press_skill(key, vp), "{id}/{vp} with {mp} MP");
        assert_eq!(allowed.world().actor().mp, 0, "{id}/{vp}");
        assert_eq!(paid(start(scene.clone())).0, mp, "{id}/{vp}");
        scene.options["mp"] = (mp - 1).into();
        let mut denied = start(scene);
        let cubes = denied.world().actor().cubes;
        denied.play_to(8.);
        assert_eq!(denied.report().refused, [(0., "mp".to_owned())]);
        assert_eq!(denied.world().actor().mp, mp - 1);
        assert_eq!(denied.world().actor().cubes, cubes);
        assert_eq!(denied.world().cooldown(id), 0.);
    }
}

#[test]
fn tension_discounts_mp_for_all_skills_but_only_ordinary_cooldowns() {
    // Active, aggressive and awakening share the same resource check. The
    // first VP applies to a charge, the second to an aggressive charge.
    for (id, vp, base_cd, expected) in [
        (302, 0, 12000., 10800.),
        (302, 1, 6000., 5400.),
        (303, 2, 20000., 18000.),
        (304, 1, 20000., 18000.),
        (305, 0, 50000., 50000.),
        (308, 2, 30000., 27000.),
        (309, 2, 25000., 25000.),
        (311, 1, 50000., 50000.),
        (312, 2, 50000., 50000.),
        (315, 0, 60000., 54000.),
        (316, 0, 270000., 270000.),
    ] {
        let (base_mp, cd) = paid(start(scenario(id, vp, json!({"285":0}))));
        assert_eq!(cd, base_cd, "{id} vp{vp}");
        assert!(base_mp > 0);
        let (mp, cd) = paid(start(scenario(id, vp, json!({}))));
        let skill = dnf_catalog::six_profession_catalog()
            .find(SkillKey::new(14, 5, id))
            .unwrap();
        let raw = skill.cost[0]
            + (skill.cost[1] - skill.cost[0]) * (skill.level - 1) / (skill.maximum - 1);
        let charges = if matches!((id, vp), (302, 1) | (309, 2)) {
            2
        } else {
            1
        };
        assert_eq!(base_mp, i64::from(raw) * 105 / 100 / charges);
        assert_eq!(
            (mp, cd),
            (i64::from(raw) * 945 / 1000 / charges, expected),
            "{id} vp{vp}"
        );
    }
}

#[test]
fn two_charge_vps_pay_their_panel_mp_and_whole_cubes_on_each_use() {
    // ui8k-302p2/p4, kg190-309p1/p3. The second charge has its own
    // resource gate, even while the first one is recharging.
    for (id, vp, mp, cubes, recharge) in [(302, 1, 208, 1, 5400.), (309, 2, 539, 2, 25000.)] {
        for enough in [false, true] {
            let mut scene = scenario(id, vp, json!({}));
            scene.options["mp"] = (2 * mp).into();
            scene.options["cubes"] = (2 * cubes - i64::from(!enough)).into();
            let key = scene.key;
            let mut s = start(scene);
            assert!(s.press_skill(key, vp));
            s.input("A", false);
            assert_eq!(s.world().actor().mp, mp);
            assert_eq!(s.world().cooldown(id), 0.);
            s.advance(2500.);
            let before = s.world().actor().cubes;
            assert_eq!(before, cubes - i64::from(!enough));
            assert_eq!(s.press_skill(key, vp), enough, "{id} VP{vp}");
            let a = s.world().actor();
            if enough {
                assert_eq!((a.mp, a.cubes), (0, 0));
                assert_eq!(s.world().cooldown(id), recharge - 2500.);
            } else {
                assert_eq!((a.mp, a.cubes), (mp, before));
                assert_eq!(s.report().refused.last().unwrap().1, "cubes");
                assert_eq!(s.world().cooldown(id), 0.);
            }
        }
    }
}

#[test]
fn reduced_mp_is_checked_before_admission_and_only_paid_on_success() {
    let (required, _) = paid(start(scenario(304, 0, json!({}))));
    for (level, delta, allowed) in [(0, 0, false), (1, -1, false), (1, 0, true)] {
        let mut scene = scenario(304, 0, json!({"285": level}));
        scene.options["mp"] = (required + delta).into();
        let mut s = start(scene);
        let actor = s.world().actor();
        let initial = (actor.mp, actor.cubes);
        s.play_to(8.);
        if allowed {
            assert_eq!(s.world().actor().mp, 0);
            assert!(s.world().cooldown(304) > 0.);
        } else {
            assert_eq!(s.report().refused, [(0., "mp".to_owned())]);
            assert_eq!((s.world().actor().mp, s.world().actor().cubes), initial);
            assert_eq!(s.world().cooldown(304), 0.);
        }
    }
}

#[test]
fn training_modifies_the_physical_lane_without_mutating_equipped_stats() {
    for (level, pct) in [(0, 0.), (1, 7.), (10, 25.), (20, 45.)] {
        let mut scene = scenario(304, 0, json!({"296":level}));
        scene.options["stats"] = json!({"base": 100., "physical": 400., "strength": 82.});
        let s = start(scene);
        let w = s.world();
        let panel = REGISTRY.damage_stats(w, w.selection());
        assert!((panel.base + panel.physical - 5. * (100. + pct)).abs() < 0.001);
        assert_eq!(panel.strength, 82.);
        assert_eq!(w.actor().stats.base + w.actor().stats.physical, 500.);
    }
}

#[test]
fn tension_level_changes_walk_speed_and_zero_disables_it() {
    // K17-MoveR: +95 in 501.91 ms. K15-MoveR after release:
    // +102.08 in 515.33 ms. Other ranks follow the two SKL columns.
    for (level, base, released) in [
        (0, 180., 180.),
        (1, 190., 200.),
        (2, 191., 202.),
        (11, 200., 220.),
    ] {
        let mut s = start(scenario(315, 0, json!({"285":level})));
        assert_eq!(REGISTRY.walk_speed(s.world()), base);
        s.play_to(2600.);
        assert_eq!(s.world().flag("infighterAggressive"), level > 0);
        assert_eq!(REGISTRY.walk_speed(s.world()), released);
        s.reset();
        assert_eq!(REGISTRY.walk_speed(s.world()), base);
    }
}

#[test]
fn holy_fist_hit_and_dodge_use_separate_columns() {
    // The initial accuracy draw for this seed is 0.0895. At rank five
    // training gives +5% hit and +7.5% dodge. Rank ten gives +10% for both.
    for (level, hits, incoming) in [(0, 0, 100), (5, 0, 100), (10, 1, 0)] {
        let mut scene = scenario(303, 1, json!({"296":level}));
        scene.options["seed"] = 1966.into();
        scene.options["targets"][0]["evasion"] = 1.into();
        let mut s = start(scene);
        let w = s.world();
        let net = REGISTRY.incoming(w, 100, false, 0.0895, &mut vec![]);
        assert_eq!(net, incoming);
        s.play_to(800.);
        assert_eq!(s.report().contacts.len(), hits, "training {level}");
    }
}

#[test]
fn physical_critical_is_learned_only_on_the_infighter() {
    use dnf_skills::profile::critical_chance;
    for (level, expected) in [(0, 0.), (1, 0.20), (23, 0.42), (50, 0.69)] {
        let s = start(scenario(303, 1, json!({"306":level})));
        let actor = s.world().actor();
        assert_eq!(critical_chance(actor, s.scene().key), expected);
        assert_eq!(critical_chance(actor, SkillKey::new(14, 1, 3)), 0.);
    }
}

fn charge(s: &Session) -> u32 {
    s.world().var("infighterTension") as u32
}

#[test]
fn incomplete_combustion_sets_the_floor_and_a_discrete_one_second_pulse() {
    for (passives, initial, per_second) in [
        (json!({}), 3000, 200),
        (json!({"310":0}), 0, 0),
        (json!({"285":0}), 0, 0),
    ] {
        let mut s = start(scenario(309, 0, passives));
        assert_eq!(charge(&s), initial);
        s.advance(998.);
        assert_eq!(charge(&s), initial);
        s.advance(10.);
        assert_eq!(charge(&s), initial + per_second);
        s.advance(3000.);
        assert_eq!(charge(&s), initial + 4 * per_second);
        assert!(!s.world().flag("infighterAggressive"));
        s.advance(32000.);
        if per_second > 0 {
            assert_eq!(charge(&s), 10000);
            assert!(s.world().flag("infighterAggressive"));
            assert!(s.world().has("superArmor"));
            assert_eq!(REGISTRY.walk_speed(s.world()), 200.);
        } else {
            assert_eq!(charge(&s), 0);
            assert!(!s.world().has("superArmor"));
        }
        s.reset();
        assert_eq!(charge(&s), initial);
        assert!(!s.world().has("superArmor"));
    }
}

#[test]
fn tension_follows_each_settled_hit_including_objects_and_delayed_writes() {
    // A single press, with the 310 clock removed. Last column: integer
    // increase in the captured HUD after subtracting the +2 clock pulses.
    // The middle columns independently check the SKL trains, including
    // object damage not reported as separate hit_summary events.
    // 309 VP1 releases outright and has a separate transition test.
    for (id, vp, hits, raw, displayed) in [
        (302, 0, 8, 8 * 40, 3),
        (302, 1, 4, 4 * 40, 1),
        (302, 2, 9, 9 * 40, 3),
        (303, 0, 5, 5 * 86, 4),
        (303, 1, 4, 4 * 86, 3),
        (303, 2, 5, 5 * 86, 4),
        (304, 0, 3, 3 * 179, 5),
        (304, 1, 3, 3 * 179, 5),
        (304, 2, 3, 3 * 179, 5),
        (305, 0, 1, 714, 7),
        (305, 1, 1, 714, 7),
        (305, 2, 2, 714 + 595, 13),
        (308, 0, 11, 11 * 58, 6),
        (308, 1, 11, 11 * 87, 9),
        (308, 2, 5, 5 * 58, 2),
        (309, 0, 2, 2 * 714, 14),
        (309, 2, 1, 714, 7),
        (311, 0, 3, 3 * 238, 7),
        (311, 1, 2, 2 * 238, 4),
        (311, 2, 1, 238, 2),
        (312, 0, 3, 3 * 238, 7),
        (312, 1, 3, 3 * 238, 7),
        (312, 2, 1, 714, 7),
    ] {
        let mut scene = scenario(id, vp, json!({"310":0}));
        let mut s = start(scene.clone());
        s.play_to(scene.until);
        assert_eq!(s.report().hits.len(), hits, "settlements for {id} VP{vp}");
        assert_eq!(charge(&s), raw, "hundredths for {id} VP{vp}");
        assert_eq!(charge(&s) / 100, displayed, "HUD delta for {id} VP{vp}");
        scene.options["targets"] = json!([]);
        let mut empty = start(scene);
        empty.play_to(empty.scene().until);
        assert_eq!(charge(&empty), 0, "miss for {id} VP{vp}");
    }
}

#[test]
fn accel_drive_releases_on_cast_but_violent_crush_vp1_waits_for_the_slam() {
    for (id, vp, immediate) in [(315, 0, true), (309, 1, false)] {
        let mut scene = scenario(id, vp, json!({}));
        scene.options["targets"] = json!([]);
        let mut s = start(scene);
        s.play_to(16.);
        assert_eq!(s.world().flag("infighterAggressive"), immediate);
        s.play_to(500.);
        assert_eq!(charge(&s), 10000);
        assert!(s.world().flag("infighterAggressive"));
        assert!(s.world().has("superArmor"));
        // The launching skill itself retains its non-buffed clock.
        assert_eq!(
            s.world().active().unwrap().value("infighterAggressiveCast"),
            0.
        );
        s.advance(8000.);
        assert!(s.world().flag("infighterAggressive"));
        assert_eq!(s.world().var("infighterTensionDeadline"), 0.);
        let mut disabled = start(scenario(id, vp, json!({"285":0})));
        disabled.play_to(800.);
        assert_eq!(charge(&disabled), 0);
        assert!(!disabled.world().flag("infighterAggressive"));
    }
}

#[test]
fn only_an_eligible_aggressive_cast_starts_the_inactivity_buffer() {
    let mut s = start(scenario(315, 0, json!({})));
    s.play_to(3000.);
    for (id, vp) in [(309, 1), (311, 2), (311, 2)] {
        assert!(s.press_skill(SkillKey::new(14, 5, id), vp));
        assert_eq!(
            s.world().active().unwrap().value("infighterAggressiveCast"),
            1.
        );
        s.advance(1000.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().var("infighterTensionDeadline"), 0.);
    }
    // The third attack in the split VP is the first non-exempt skill.
    assert!(s.press_skill(SkillKey::new(14, 5, 311), 2));
    s.advance(1500.);
    let first = s.world().var("infighterTensionDeadline");
    assert!(first > s.world().now());
    assert!(s.press_skill(SkillKey::new(14, 5, 303), 0));
    assert_eq!(s.world().var("infighterTensionDeadline"), 0.);
    s.advance(1200.);
    let next = s.world().var("infighterTensionDeadline");
    assert!(next > first);
    s.advance(next - s.world().now() - 12.);
    assert_eq!(charge(&s), 10000);
    s.advance(20.);
    assert_eq!(charge(&s), 3000);
    assert!(!s.world().has("superArmor"));
    assert!(!s.world().flag("infighterAggressive"));
    s.advance(1000.);
    assert_eq!(charge(&s), 3200);
}

#[test]
fn release_expiry_preserves_the_dungeon_pulse_phase() {
    // C06x00t0, 315 -> 309. The HUD leaves release 5 s after recovery,
    // then reaches 32 before a full second has passed.
    let mut s = start(scenario(315, 0, json!({})));
    s.play_to(2800.);
    assert!(s.press_skill(SkillKey::new(14, 5, 312), 2));
    s.advance(1400.);
    let deadline = s.world().var("infighterTensionDeadline");
    let next = ((deadline / 1000.).floor() + 1.) * 1000.;
    assert!(next - deadline > 20. && next - deadline < 980.);
    s.advance(deadline - s.world().now() + 8.);
    assert_eq!(charge(&s), 3000);
    s.advance(next - s.world().now() - 8.);
    assert_eq!(charge(&s), 3000);
    s.advance(16.);
    assert_eq!(charge(&s), 3200);
    s.advance(1000.);
    assert_eq!(charge(&s), 3400);
}

#[test]
fn cannon_vp2_receives_mass_pistol_tension_only_when_the_linked_attack_lands() {
    // C03x05t2: the visible charge goes 32 -> 39 -> 45 in two separate
    // settlements. The following 45 -> 47 is the ordinary one-second pulse.
    for (vp, mass_level, expected) in [(0, 1, 714), (2, 0, 714), (2, 1, 1309)] {
        let mut scene = scenario(305, vp, json!({"310":0, "300":mass_level}));
        let mut s = start(scene.clone());
        s.play_to(scene.until);
        assert_eq!(charge(&s), expected);
        scene.options["targets"] = json!([]);
        let mut miss = start(scene);
        miss.play_to(miss.scene().until);
        assert_eq!(charge(&miss), 0);
    }
}

#[test]
fn release_hud_clock_marks_once_per_release_and_resets_between_sessions() {
    let mut s = start(scenario(315, 0, json!({})));
    assert_eq!(s.world().var("infighterBufferMs"), 5000.);
    s.advance(600.);
    let start = s.world().now();
    assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
    assert_eq!(s.world().var("infighterReleaseStart"), start);
    s.advance(3000.);
    assert!(s.press_skill(SkillKey::new(14, 5, 312), 2));
    s.advance(1500.);
    let end = s.world().var("infighterTensionDeadline");
    assert!(end > s.world().now());
    assert_eq!(s.world().var("infighterReleaseStart"), start);
    assert_eq!(s.world().var("infighterReleaseEnd"), 0.);
    s.advance(end - s.world().now() + 8.);
    assert!((s.world().var("infighterReleaseEnd") - end).abs() <= 10.);
    assert_eq!(s.world().var("infighterReleaseStart"), start);
    s.refresh_cooldowns();
    assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
    assert_eq!(s.world().var("infighterReleaseEnd"), 0.);
    assert_eq!(s.world().var("infighterReleaseStart"), s.world().now());
    s.reset();
    assert_eq!(s.world().var("infighterReleaseStart"), 0.);
    assert_eq!(s.world().var("infighterReleaseEnd"), 0.);
    s.play_to(8.);
    assert!(s.world().flag("infighterAggressive"));
    assert_eq!(s.world().var("infighterReleaseStart"), 0.);
}

#[test]
fn release_audio_belongs_to_the_transition_even_when_the_last_pulse_is_idle() {
    let cue_times = |s: &Session| {
        s.events()
            .iter()
            .filter_map(|e| match &e.kind {
                EventKind::Voice { key, actual, .. } if key == "R_INFIGHTER_F_TENSION" => {
                    assert!(matches!(
                        actual.strip_prefix("INFIGHTER_F_TENSION_"),
                        Some("01" | "02" | "03" | "04" | "05")
                    ));
                    Some(e.time)
                }
                _ => None,
            })
            .collect::<Vec<f64>>()
    };
    for (id, variant) in [(315, 0), (309, 1)] {
        let mut s = start(scenario(id, variant, json!({})));
        s.play_to(3000.);
        assert_eq!(cue_times(&s), [s.world().var("infighterReleaseStart")]);
        s.refresh_cooldowns();
        assert!(s.press_skill(SkillKey::new(14, 5, 315), 0));
        s.advance(3000.);
        assert_eq!(cue_times(&s).len(), 1);
    }
    let mut idle = start(scenario(315, 0, json!({})));
    idle.advance(34990.);
    assert!(cue_times(&idle).is_empty());
    idle.advance(2000.);
    assert_eq!(
        cue_times(&idle),
        [idle.world().var("infighterReleaseStart")]
    );
    let mut disabled = start(scenario(315, 0, json!({"285":0})));
    disabled.play_to(3000.);
    assert!(cue_times(&disabled).is_empty());
}

#[test]
fn awakening_object_pulses_use_their_own_rate_until_the_gauge_caps() {
    // The 316 cut-in obscures the gauge. C08 starts at 68, then shows
    // 82, 96 and release. The independent partial C10 also shows +14.
    let mut s = start(scenario(316, 0, json!({"310":0})));
    let mut hits = 0;
    let mut cursor = 0;
    for ms in (8..=7104).step_by(8) {
        s.play_to(f64::from(ms));
        for event in &s.events()[cursor..] {
            if matches!(event.kind, EventKind::Write { .. }) {
                hits += 1;
            }
        }
        cursor = s.events().len();
        assert_eq!(charge(&s), (hits * 1400).min(10000));
        assert_eq!(s.world().flag("infighterAggressive"), hits >= 8);
    }
    assert_eq!(hits, 11);
}
