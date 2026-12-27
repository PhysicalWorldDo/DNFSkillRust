//! Hypervigilance (0:1:239). The 7142 preset has rank 14. Other ranks and
//! the off switch are practice controls. Compare attack inputs before the bag
//! locks HP, and keep the owner of each write distinct from the demo key.
use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const LIMIT: SkillKey = SkillKey::new(0, 1, 239);
const DRAW: SkillKey = SkillKey::new(0, 1, 9);

fn scene(skill: u32, variant: u32, level: u32) -> Scenario {
    let mut s = Scenario::new(SkillKey::new(0, 1, skill), variant).unwrap();
    s.options["targets"] = json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}]);
    if skill == LIMIT.id {
        s.options["level"] = level.into();
    } else {
        s.options["passives"] = json!({"239":level});
    }
    s
}

fn attacks(s: &Session, key: &str) -> Vec<(u32, i64)> {
    s.events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::Write {
                key: k,
                damage_input,
                ..
            } if k == key => Some((e.skill.id, damage_input.expect("attack coefficient").attack)),
            _ => None,
        })
        .collect()
}

#[test]
fn both_demo_choices_use_the_same_draw_and_keep_deft_grips_own_attack() {
    let media = crate::media();
    for (choice, rank, main) in [(0, 14, 349_715), (1, 0, 233_110)] {
        let mut s = Session::new(media.clone(), scene(239, choice, 14)).unwrap();
        assert!(!s.press_skill(LIMIT, choice));
        assert!(s.events().is_empty());
        assert_eq!(s.world().actor().passives[&239], rank);
        assert_eq!(s.world().actor().passives[&112], 7);
        s.play_to(1600.);
        let demo = s.report();
        assert_eq!(demo.begin, [(0., 9)]);
        assert_eq!(demo.costs, [(0., 581, 1, Some(13500.))]);
        assert_eq!(s.world().cooldown(239), 0.);
        assert!(s.world().cooldown(9) > 0.);
        assert_eq!(attacks(&s, "attack1"), [(9, main), (246, 12_305)]);
        assert_eq!(demo.hits.len(), 2);
        assert!(demo.hits.iter().all(|h| h.1 == "1" && h.3 == 0));
        assert!(demo.missing.is_empty() && demo.refused.is_empty());
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());

        // Repeat through the free-practice shortcut after a reset. The
        // passive's off choice must never turn into the primary's VP index.
        s.reset();
        assert_eq!(s.world().cooldown(9), 0.);
        assert!(s.press_skill(DRAW, 1));
        s.advance(39.);
        s.input("A", false);
        s.advance(1560.);
        let manual = s.report();
        assert_eq!(manual.motions, demo.motions);
        assert_eq!(manual.objects, demo.objects);
        assert_eq!(manual.hits, demo.hits);
        assert_eq!(manual.costs, demo.costs);
        assert_eq!(attacks(&s, "attack1"), [(9, main), (246, 12_305)]);
    }
}

#[test]
fn unlearned_first_adjacent_and_max_ranks_scale_only_the_draw_input() {
    let media = crate::media();
    // Column 45 gives +240 at rank 1 and +20 per subsequent rank.
    // The rank-14 native attack1 is 349715.188 after the -100 offset.
    // Rank 13 rounds to 345051.0 in f32 before the integer conversion.
    for (rank, main) in [
        (0, 233_110),
        (1, 289_080),
        (13, 345_051),
        (14, 349_715),
        (15, 354_379),
        (50, 517_626),
    ] {
        for (id, v) in [(239, 0), (9, 1)] {
            let mut s = Session::new(media.clone(), scene(id, v, rank)).unwrap();
            s.play_to(1600.);
            assert_eq!(s.world().actor().passives[&239], rank);
            assert_eq!(
                attacks(&s, "attack1"),
                [(9, main), (246, 12_305)],
                "{id} rank {rank}"
            );
        }
    }
}

#[test]
fn removing_state_of_incorporeity_does_not_remove_hypervigilance() {
    let media = crate::media();
    for (choice, attack) in [(0, 264_911), (1, 176_574)] {
        let mut sc = scene(239, choice, 14);
        sc.options["passives"] = json!({"112":0});
        let mut s = Session::new(media.clone(), sc).unwrap();
        s.play_to(1600.);
        assert_eq!(s.world().actor().passives[&112], 0);
        assert_eq!(attacks(&s, "attack1"), [(9, attack), (246, 9_297)]);
        assert_eq!(s.report().costs.len(), 1);
    }
}

#[test]
fn a_rejected_demo_and_a_whiff_never_grant_the_hit_dependent_wave() {
    let media = crate::media();
    for v in [0, 1] {
        for (mp, cubes, reason) in [
            (580, 1, Some("mp")),
            (581, 0, Some("cubes")),
            (581, 1, None),
        ] {
            let mut sc = scene(239, v, 14);
            sc.options["mp"] = mp.into();
            sc.options["cubes"] = cubes.into();
            sc.options["targets"] = json!([]);
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(1600.);
            let r = s.report();
            assert!(r.contacts.is_empty() && r.hits.is_empty() && r.buffs.is_empty());
            assert_eq!(s.world().cooldown(239), 0.);
            if let Some(reason) = reason {
                assert_eq!(r.refused, [(0., reason.into())]);
                assert!(r.costs.is_empty() && r.begin.is_empty() && r.objects.is_empty());
                assert_eq!(s.world().cooldown(9), 0.);
                assert_eq!((s.world().actor().mp, s.world().actor().cubes), (mp, cubes));
            } else {
                assert_eq!(r.begin, [(0., 9)]);
                assert_eq!(r.objects.len(), 1);
                assert_eq!(r.objects[0].1, 109133604);
                assert_eq!(s.world().actor().mp, 0);
                assert_eq!(s.world().actor().cubes, 0);
                assert!(s.world().cooldown(9) > 0.);
            }
        }
    }
}

#[test]
fn backstep_gust_reads_the_learned_wave_rank_after_switching_shortcuts() {
    let media = crate::media();
    // In practice, Cutter's attack2 redirects to 239/wave_bc. Use the
    // learned level of 239, independent of Cutter's own single rank.
    for (choice, level, expected) in [
        (1, 14, None),
        (0, 1, Some(2_139)),
        (0, 14, Some(6_781)),
        (0, 50, Some(19_634)),
    ] {
        let mut s = Session::new(media.clone(), scene(239, choice, level)).unwrap();
        assert!(s.press_skill(SkillKey::new(0, 1, 169), 0));
        s.advance(39.);
        s.input("A", false);
        s.advance(39.);
        assert!(s.press_skill(SkillKey::new(0, 1, 49), 1));
        s.advance(39.);
        s.input("A", false);
        s.advance(1200.);
        let r = s.report();
        assert_eq!(r.begin, [(0., 169), (78., 49)]);
        assert_eq!(
            r.objects.iter().filter(|o| o.1 == 25533).count(),
            usize::from(expected.is_some())
        );
        assert_eq!(
            attacks(&s, "attack2"),
            expected.map(|input| (49, input)).as_slice()
        );
        assert!(s.world().objects().is_empty());
    }
}

#[test]
fn tempest_keeps_its_ring_and_finisher_when_only_the_passive_rank_changes() {
    let media = crate::media();
    // Each of the 26 native computations has one 239 (+500) and one
    // independent 112 (+320). The final 1.1 multiplier belongs to 86.
    for (rank, first, sweep, last) in [
        (0, 85_619, 40_713, 159_093),
        (1, 106_192, 50_508, 197_299),
        (14, 128_479, 61_120, 238_689),
        (50, 190_196, 90_506, 353_308),
    ] {
        let mut s = Session::new(media.clone(), scene(86, 0, rank)).unwrap();
        s.play_to(7300.);
        let r = s.report();
        assert_eq!(attacks(&s, "attack1"), [(86, first)], "rank {rank}");
        assert_eq!(attacks(&s, "attack2"), [(86, sweep); 24]);
        assert_eq!(attacks(&s, "attack3"), [(86, last)]);
        assert_eq!(r.contacts.len(), 26);
        assert_eq!(r.hits.len(), 26);
        assert_eq!(r.objects.len(), 1);
        assert_eq!(r.objects[0].1, 20051);
        assert_eq!(r.removals.len(), 1);
        assert_eq!(r.effects.len(), r.releases.len());
    }
}

#[test]
fn lightning_draw_scales_the_blade_and_shock_input_once_per_vp() {
    let media = crate::media();
    // Groups 2/5/8. The native blade and wave each compute attack3.
    // Only the blade connects at x=713, followed by one series of 20 writes.
    for v in 0..=2 {
        for (rank, blade, shock) in [
            (0, [849_325, 849_325, 424_612], 261),
            (14, [1_274_038, 1_274_038, 636_969], 441),
        ] {
            let mut s = Session::new(media.clone(), scene(97, v, rank)).unwrap();
            s.play_to(11500.);
            assert_eq!(attacks(&s, "attack1"), [(97, blade[v as usize])]);
            assert!(attacks(&s, "attack2").is_empty());
            assert_eq!(attacks(&s, "attack3"), [(97, shock); 20]);
            let r = s.report();
            assert_eq!(r.contacts.len(), 1);
            assert_eq!(r.hits.len(), 21);
            assert_eq!(r.costs.len(), 1);
            assert!(r.hits.iter().all(|h| h.1 == "1" && h.3 == 0));
        }
    }
}

#[test]
fn charge_crash_scales_only_the_blade_that_reaches_a_pushed_target() {
    let media = crate::media();
    // 7142 registers 25536 but the locked target stays out of its reach.
    // Moving the target with the dash exercises the extra input in practice.
    for (rank, blade) in [(0, None), (1, Some(36_772)), (14, Some(84_705))] {
        for mobile in [false, true] {
            let mut sc = scene(68, 0, rank);
            if mobile {
                sc.options["targets"][0]["mode"] = "mobile".into();
            }
            let mut s = Session::new(media.clone(), sc).unwrap();
            s.play_to(1600.);
            let r = s.report();
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 25536).count(),
                usize::from(rank > 0)
            );
            assert_eq!(attacks(&s, "attack2"), [(68, 92_080)]);
            let extra = attacks(&s, "attack_sol");
            if let Some(input) = blade.filter(|_| mobile) {
                assert_eq!(extra, [(68, input)]);
            } else {
                assert!(extra.is_empty());
            }
        }
    }
}

#[test]
fn dragon_twister_rank_changes_its_scale_without_changing_the_vp_hit_count() {
    let media = crate::media();
    // 239 column 14 plus static 17 yields 2.1 at rank 1 and 4.7 at 14.
    // All three native groups use 4.7 despite their different divisors.
    for (v, hits, first, preset) in [
        (0, 4, 22_898, 51_372),
        (1, 11, 5_475, 12_378),
        (2, 4, 45_897, 102_845),
    ] {
        for (rank, attack) in [(1, first), (14, preset)] {
            let mut s = Session::new(media.clone(), scene(72, v, rank)).unwrap();
            s.play_to(3000.);
            let r = s.report();
            assert_eq!(r.objects.iter().filter(|o| o.1 == 25534).count(), 1);
            assert_eq!(attacks(&s, "attack_sol"), vec![(72, attack); hits]);
            assert!(r.voices.iter().any(|v| v.1 == "MENGRYONG_TORNADO"));
            assert_eq!(r.costs.len(), 1);
            assert!(s.world().objects().is_empty());
        }
        let mut off = Session::new(media.clone(), scene(72, v, 0)).unwrap();
        off.play_to(3000.);
        let r = off.report();
        assert_eq!(r.begin, [(0., 72)]);
        assert!(
            r.hits
                .iter()
                .any(|h| matches!(h.2.as_str(), "attack1" | "attack2"))
        );
        assert!(!r.objects.iter().any(|o| o.1 == 25534));
        assert!(!r.hits.iter().any(|h| h.2 == "attack_sol"));
        assert!(!r.voices.iter().any(|v| v.1 == "MENGRYONG_TORNADO"));
    }
}

#[test]
fn dance_scales_the_shadow_slashes_and_waves_separately_from_the_bodies() {
    let media = crate::media();
    for (v, bodies, slashes, waves) in [(0, 4, 4, 2), (1, 4, 17, 3), (2, 3, 4, 2)] {
        for (rank, slash, wave) in [
            (1, if v == 1 { 3_158 } else { 13_749 }, 55_548),
            (14, if v == 1 { 7_010 } else { 30_117 }, 121_315),
        ] {
            let mut s = Session::new(media.clone(), scene(73, v, rank)).unwrap();
            s.play_to(3600.);
            let r = s.report();
            assert_eq!(
                r.objects.iter().filter(|o| o.1 == 109050167).count(),
                bodies
            );
            assert_eq!(r.objects.iter().filter(|o| o.1 == 25535).count(), slashes);
            assert_eq!(attacks(&s, "attack1"), [(73, 25_073); 24]);
            assert_eq!(attacks(&s, "attack1_sol"), vec![(73, slash); slashes]);
            assert_eq!(attacks(&s, "attack2"), vec![(73, 100_958); waves]);
            assert_eq!(attacks(&s, "attack2_sol"), vec![(73, wave); waves]);
            // VP1 silhouettes can touch the bag but never add another write.
            assert_eq!(
                r.contacts.len(),
                r.hits.len() + if v == 1 { bodies } else { 0 }
            );
            assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        }
        // Some VP groups require 239. Check passive effects only when
        // disabled, without assuming a native fallback damage group.
        let mut off = Session::new(media.clone(), scene(73, v, 0)).unwrap();
        off.play_to(3600.);
        let r = off.report();
        assert_eq!(r.begin, [(0., 73)]);
        assert!(r.hits.iter().any(|h| h.2 == "attack1"));
        assert!(!r.objects.iter().any(|o| matches!(o.1, 109050167 | 25535)));
        assert!(!r.hits.iter().any(|h| h.2.ends_with("_sol")));
    }
}
