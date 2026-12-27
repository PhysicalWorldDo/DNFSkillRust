//! In the 7142 preset, 91 contributes 485 to 174 before skill 67 hits.
//! Disabling 91, varying its rank and forcing criticals are practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const IRON: SkillKey = SkillKey::new(0, 1, 91);
const SLASH: SkillKey = SkillKey::new(0, 1, 67);
const BASIC: SkillKey = SkillKey::new(0, 1, 174);

fn start(scene: Scenario) -> Session {
    Session::new(crate::media(), scene).unwrap()
}

fn demo(variant: u32) -> Scenario {
    let mut scene = Scenario::new(IRON, variant).unwrap();
    scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    scene
}

fn attacks(s: &Session, skill: SkillKey, critical: bool) -> Vec<i64> {
    s.events()
        .iter()
        .filter_map(|e| {
            let EventKind::Write {
                critical: actual,
                damage_input,
                ..
            } = &e.kind
            else {
                return None;
            };
            assert_eq!((e.skill, *actual), (skill, critical));
            Some(damage_input.expect("missing attack coefficient").attack)
        })
        .collect()
}

#[test]
fn both_demos_use_the_same_slash_and_locked_follow_up() {
    // Group 4: 278.5 * (1500 * 1.485 * 1.32 * 1.10 * 1.26 / 1000)
    // becomes 1134.95886. The two scalar_begin records carry raw_6 = 1034.
    for (variant, rank, attack) in [(0, 23, 1034), (1, 0, 664)] {
        let mut s = start(demo(variant));
        assert!(!s.press_skill(IRON, variant));
        s.replay();
        let ranks = &s.world().actor().passives;
        assert_eq!([91, 112, 261, 38].map(|id| ranks[&id]), [rank, 7, 5, 10]);
        let r = s.report();
        assert_eq!(r.begin, [(0., 67)]);
        assert_eq!(r.costs, [(0., 6, 0, Some(0.))]);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 20029);
        assert_eq!(attacks(&s, SLASH, false), [attack; 2]);
        assert!(
            r.hits
                .iter()
                .all(|h| h.1 == "1" && h.2 == "attack1" && h.3 == 0)
        );
        assert_eq!(s.world().targets()[0].hp, 4_675_375_616);
        assert!(r.buffs.is_empty() && r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn manual_basic_and_slash_scale_before_the_critical_roll() {
    // X uses attack1.atk's 81% damage bonus on top of 174. The nested
    // calculation for 67 reads 174 directly, before this weapon table bonus.
    for (variant, level, basic, slash) in [
        (0, 23, 7276, 1034),
        (0, 1, 5090, 698),
        (0, 0, 4867, 664),
        (1, 23, 4867, 664),
    ] {
        for critical in [false, true] {
            let mut scene = demo(variant);
            scene.options["level"] = level.into();
            scene.options["criticalChance"] = u8::from(critical).into();
            // Isolate defence from the independent lightsabre shock roll.
            scene.options["passives"] = json!({"4":0});
            scene.options["targets"][0]["defence"] = 0.5.into();
            let mut s = start(scene);
            assert!(s.input("X", true));
            s.advance(39.);
            s.input("X", false);
            s.advance(546.);
            assert_eq!(attacks(&s, BASIC, critical), [basic]);
            s.drain_events();
            assert!(s.press_skill(SLASH, 0));
            s.advance(39.);
            s.input("A", false);
            s.advance(546.);
            assert_eq!(attacks(&s, SLASH, critical), [slash; 2]);
            let target = &s.world().targets()[0];
            assert_eq!(target.defence, Some(0.5));
            assert!(target.marks.is_empty() && target.statuses.is_empty());
            assert!(s.report().states.is_empty());
        }
    }
}

#[test]
fn both_targets_keep_their_own_defence_on_normal_and_critical_hits() {
    let mut damage = [[0; 2]; 2];
    for (variant, outcomes) in damage.iter_mut().enumerate() {
        for (critical, first) in outcomes.iter_mut().enumerate() {
            let mut scene = demo(variant as u32);
            scene.options["criticalChance"] = critical.into();
            // Remove the trial damage floor so full reduction stays observable.
            scene.options["stats"] = json!({"variation":0,"targetFactor":1,"finalFactor":0});
            scene.options["targets"] = json!([
                {"x":690,"defence":0.5}, {"x":713,"defence":1.0}
            ]);
            let mut s = start(scene);
            s.play_to(585.);
            let hits = s.report().hits;
            assert_eq!(hits.len(), 4);
            *first = hits[0].3;
            assert!(*first > 0);
            for pair in hits.chunks_exact(2) {
                assert_eq!((pair[0].1.as_str(), pair[0].3), ("1", *first));
                assert_eq!((pair[1].1.as_str(), pair[1].3), ("2", 0));
            }
            assert_eq!(s.world().targets()[0].defence, Some(0.5));
            assert_eq!(s.world().targets()[1].defence, Some(1.));
        }
    }
    let [[on, on_crit], [off, off_crit]] = damage;
    assert!(on > off && on_crit > off_crit);
    assert!(on_crit > on && off_crit > off);
}

#[test]
fn turning_away_from_the_fixed_target_keeps_the_modifier_on_both_hits() {
    // The rear portion of the blade still reaches the bag at x=713.
    for (variant, attack) in [(0, 1034), (1, 664)] {
        let mut scene = demo(variant);
        scene.options["dir"] = (-1).into();
        let mut s = start(scene);
        s.play_to(585.);
        assert_eq!(s.world().targets()[0].pose.x, 713.);
        assert_eq!(attacks(&s, SLASH, false), [attack; 2]);
    }
}

#[test]
fn missing_a_target_cannot_create_a_hit_or_a_debuff() {
    for variant in [0, 1] {
        for targets in [json!([]), json!([{"x":950,"mode":"lock"}])] {
            let mut scene = demo(variant);
            scene.options["targets"] = targets;
            let mut s = start(scene);
            s.play_to(585.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 67)]);
            assert!(r.contacts.is_empty() && r.hits.is_empty() && r.objects.is_empty());
            assert!(r.buffs.is_empty() && r.states.is_empty());
            assert!(s.world().active().is_none() && s.world().effects().is_empty());
        }
    }
}

#[test]
fn recasting_does_not_stack_and_reset_keeps_the_selected_rank() {
    for (variant, rank, attack) in [(0, 23, 1034), (1, 0, 664)] {
        let mut scene = demo(variant);
        scene.options["mp"] = 18.into();
        let mut s = start(scene);
        s.play_to(78.);
        assert_eq!(attacks(&s, SLASH, false), [attack]);
        s.reset();
        assert!(s.world().objects().is_empty() && s.events().is_empty());
        assert_eq!(s.world().actor().passives[&91], rank);
        // The native recasts at 590.679 and 588.089 ms both land on tick 30.
        // The final interval tests the old 30 s static value in Rust only.
        for at in [0., 585., 31785.] {
            s.advance(at - s.world().time());
            assert!(s.input("A", true));
            s.advance(39.);
            s.input("A", false);
            s.advance(546.);
            assert_eq!(attacks(&s, SLASH, false), [attack; 2]);
            assert_eq!(s.world().actor().passives[&91], rank);
            s.drain_events();
        }
        assert_eq!(s.world().actor().mp, 0);
        assert!(!s.input("A", true));
        assert_eq!(s.report().refused[0].1, "mp");
        assert!(s.report().hits.is_empty() && s.report().costs.is_empty());
    }
}
