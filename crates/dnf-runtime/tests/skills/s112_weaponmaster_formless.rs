//! State of Incorporeity. The 7142 preset reads rank 7, column 20 for Clash.
//! Disabling the passive and changing ranks are local practice controls.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const FORM: SkillKey = SkillKey::new(0, 1, 112);
const CLASH: SkillKey = SkillKey::new(0, 1, 107);
const SWIFT: SkillKey = SkillKey::new(0, 1, 108);
const RISE: SkillKey = SkillKey::new(0, 1, 109);

fn demo(variant: u32) -> Scenario {
    let mut scene = Scenario::new(FORM, variant).unwrap();
    scene.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    scene
}

fn start(scene: Scenario) -> Session {
    Session::new(crate::media(), scene).unwrap()
}

fn attacks(s: &Session, skill: SkillKey) -> Vec<i64> {
    s.events()
        .iter()
        .filter_map(|e| {
            let EventKind::Write {
                damage_input, net, ..
            } = &e.kind
            else {
                return None;
            };
            assert_eq!((e.skill, *net), (skill, 0));
            Some(damage_input.expect("missing attack coefficient").attack)
        })
        .collect()
}

// The 7142 coefficient_end values below include the rank 7 modifier.
// For the local off control, remove it before subtracting 100 and truncating.
fn scalar(coefficient: f64, variant: u32) -> i64 {
    let factor = if variant == 1 { 1.32 } else { 1. };
    (coefficient / factor - 100.) as i64
}

#[test]
fn switching_off_the_passive_preserves_the_entire_remaining_loadout() {
    let on = start(demo(0));
    let off = start(demo(1));
    let mut ranks = on.world().actor().passives.clone();
    assert_eq!(ranks.insert(112, 0), Some(7));
    assert_eq!(ranks, off.world().actor().passives);
    assert_eq!(
        [107, 108, 109, 110, 239].map(|id| ranks[&id]),
        [48, 46, 43, 10, 14]
    );
    assert_eq!([319, 324, 329].map(|id| ranks[&id]), [0; 3]);
}

#[test]
fn demo_and_manual_clash_use_the_selected_rank_once_across_resets() {
    // The nested 174 vector includes +320. Clash itself only receives
    // the weapon-specific 132% factor, with four equal raw_6 inputs.
    for (variant, rank, attack) in [(0, 7, 56954), (1, 0, 43123)] {
        let mut s = start(demo(variant));
        assert!(!s.press_skill(FORM, variant));
        s.replay();
        let r = s.report();
        assert_eq!(r.begin, [(0., 107)]);
        assert_eq!(r.costs, [(0., 200, 0, Some(7200.))]);
        assert_eq!(attacks(&s, CLASH), [attack; 4]);
        assert!(r.objects.is_empty() && r.refused.is_empty() && r.missing.is_empty());
        s.reset();
        assert_eq!(s.world().actor().passives[&112], rank);
        assert!(s.press_skill(CLASH, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(975.);
        assert_eq!(s.report().hits, r.hits);
        assert_eq!(attacks(&s, CLASH), [attack; 4]);
        assert!(s.world().cooldown(107) > 0.);
        assert_eq!(s.world().cooldown(112), 0.);
        s.reset();
        assert!(s.events().is_empty());
        assert_eq!(s.world().selection().key, FORM);
        assert_eq!(s.world().cooldown(107), 0.);
        s.play_to(1100.);
        assert_eq!(attacks(&s, CLASH), [attack; 4]);
    }
}

#[test]
fn denied_demo_has_no_independent_passive_cost_or_trigger() {
    for variant in [0, 1] {
        let mut scene = demo(variant);
        scene.options["mp"] = 199.into();
        let mut s = start(scene);
        s.play_to(1100.);
        let r = s.report();
        assert_eq!(r.refused, [(0., "mp".into())]);
        assert!(r.begin.is_empty() && r.costs.is_empty() && r.objects.is_empty());
        assert!(r.contacts.is_empty() && r.hits.is_empty() && r.buffs.is_empty());
        assert_eq!(s.world().actor().mp, 199);
        assert_eq!(s.world().cooldown(107), 0.);
        assert_eq!(s.world().cooldown(112), 0.);
    }
}

#[test]
fn the_basic_modifier_does_not_leak_into_an_unrelated_wave() {
    let basic = SkillKey::new(0, 1, 174);
    let wave = SkillKey::new(0, 1, 20);
    let mut powers = Vec::new();
    for variant in [0, 1] {
        let mut s = start(demo(variant));
        assert!(s.input("X", true));
        s.advance(39.);
        s.input("X", false);
        s.advance(546.);
        // The 174 coefficient can appear inside other skills' calculations.
        // A direct X also uses the lightsabre attack table's 81% bonus.
        assert_eq!(attacks(&s, basic), [scalar(4075.2561 * 1.81, variant)]);
        s.drain_events();
        assert!(s.press_skill(wave, 0));
        s.advance(507.);
        for e in s.events() {
            if let EventKind::Write { damage_input, .. } = &e.kind {
                assert_eq!(e.skill, wave);
                powers.push(damage_input.unwrap().power.unwrap());
            }
        }
        assert_eq!(powers.len(), variant as usize + 1);
    }
    assert!(powers[0] > 0.);
    assert_eq!(powers[0], powers[1]);
}

#[test]
fn swift_without_a_follow_up_never_settles_a_sword_hit() {
    for variant in [0, 1] {
        let mut s = start(demo(variant));
        assert!(s.press_skill(SWIFT, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(702.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 108)]);
        assert!(r.motions.last().unwrap().1.ends_with("/flowmindstay.ani"));
        assert!(r.objects.is_empty() && r.contacts.is_empty() && r.hits.is_empty());
        assert!(r.states.is_empty() && r.refused.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn rise_creates_its_extra_sword_even_without_a_target_and_reset_clears_it() {
    for variant in [0, 1] {
        let mut scene = demo(variant);
        scene.options["targets"] = json!([]);
        let mut s = start(scene);
        for reset in [true, false] {
            assert!(s.press_skill(RISE, 0));
            s.advance(39.);
            s.input("A", false);
            s.advance(234.);
            let r = s.report();
            assert_eq!(r.begin, [(0., 109)]);
            let expected = usize::from(variant == 0);
            assert_eq!(r.objects.len(), expected);
            assert_eq!(s.world().objects().len(), expected);
            if variant == 0 {
                assert_eq!(r.objects[0].1, 109061806);
            }
            if reset {
                s.reset();
                assert!(s.events().is_empty() && s.world().objects().is_empty());
                assert_eq!(
                    s.world().actor().passives[&112],
                    if variant == 0 { 7 } else { 0 }
                );
            } else {
                s.advance(1560.);
                let r = s.report();
                assert_eq!(r.removals.len(), expected);
                assert!(r.contacts.is_empty() && r.hits.is_empty());
                assert!(s.world().objects().is_empty() && s.world().active().is_none());
                assert!(r.missing.is_empty() && r.refused.is_empty());
            }
        }
    }
}

#[test]
fn ethereal_slash_keeps_the_modifier_on_both_objects_after_the_actor_recovers() {
    // The 113 vector contains 112 once for each of the three damage specs.
    // Disabled inputs remove just that factor before the scalar truncation.
    let slash = SkillKey::new(0, 1, 113);
    for variant in [0, 1] {
        let [first, pulse, last] = [351617.094, 50231.0156, 669746.812].map(|c| scalar(c, variant));
        let mut s = start(demo(variant));
        assert!(s.press_skill(slash, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(546.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().objects().len(), 1);
        s.advance(2730.);
        let r = s.report();
        assert_eq!(
            r.objects.iter().map(|x| x.1).collect::<Vec<_>>(),
            [109054733, 109054734]
        );
        let mut expected = vec![first];
        expected.extend([pulse; 13]);
        expected.push(last);
        assert_eq!(attacks(&s, slash), expected);
        assert!(s.world().objects().is_empty());
        assert_eq!(s.world().targets()[0].hp, 4_675_375_616);
    }
}

#[test]
fn pentastrike_applies_the_passive_once_on_each_independent_blade() {
    // Binding selection here is a Rust control. The preset supplies the
    // five active vectors and fourteen bag scalars, with no binding switch.
    let strike = SkillKey::new(0, 1, 114);
    for variant in [0, 1] {
        let coefficients = [583357.125, 762851.75, 104705.133, 143595.609, 1794945.25];
        let mut s = start(demo(variant));
        assert!(s.press_skill(strike, 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(7761.);
        let mut expected = Vec::new();
        for (coefficient, count) in coefficients.into_iter().zip([1, 1, 6, 5, 1]) {
            expected.extend(std::iter::repeat_n(scalar(coefficient, variant), count));
        }
        assert_eq!(attacks(&s, strike), expected);
        let r = s.report();
        assert_eq!(
            r.objects.iter().map(|x| x.1).collect::<Vec<_>>(),
            [109062055; 5]
        );
        assert!(s.world().objects().is_empty());
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}
