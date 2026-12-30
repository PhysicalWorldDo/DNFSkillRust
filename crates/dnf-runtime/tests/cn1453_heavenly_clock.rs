//! 7142 Heavenly Combination. Do not round the last ATK stop and
//! recovery independently to the input step.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn play(vp: u32, step: f64, steps: &[u32], hit: bool) -> (Vec<f64>, f64) {
    let mut sc = Scenario::new(SkillKey::new(14, 5, 304), vp).unwrap();
    sc.options["stepMs"] = step.into();
    if !steps.is_empty() {
        sc.options["updateSteps"] = json!(steps);
    }
    sc.options["targets"] = if hit {
        json!([{"mode":"lock","dx":100}])
    } else {
        json!([])
    };
    let mut s = Session::new(MEDIA.clone(), sc).unwrap();
    s.play_to(1800.);
    let hits = s
        .events()
        .iter()
        .filter_map(|e| {
            matches!(
                e.kind,
                EventKind::Write {
                    damage_input: Some(_),
                    ..
                }
            )
            .then_some(e.time)
        })
        .collect();
    (hits, s.report().end[0].0)
}

#[test]
fn straight_uses_the_same_stop_and_recovery_across_update_steps() {
    for vp in 0..=2 {
        for (step, steps) in [
            (1., &[][..]),
            (2., &[][..]),
            (4., &[][..]),
            (4., &[2, 4, 4, 2][..]),
        ] {
            let (hits, idle) = play(vp, step, steps, true);
            assert_eq!(hits.len(), 3);
            // In the authored last pose, the punch opens 72 ms into
            // a 294 ms ANI and pays the 150 ms hit stop exactly once.
            let tail = idle - hits[2];
            assert!(
                (tail - (294. - 72. + 150.)).abs() < 0.01,
                "vp{vp} {step} {steps:?}: {hits:?} -> {idle}"
            );
            let (air, end) = play(vp, step, steps, false);
            assert!(air.is_empty());
            assert!(
                (end - (216. + 288. + 294.)).abs() < 0.01,
                "vp{vp} {steps:?} {end}"
            );
        }
    }
}

#[test]
fn full_actions_and_whiffs_cover_the_independent_terminal_windows() {
    // BAL123, ICE167, C03 and WORM270 bracket the observed hit recoveries.
    // MISS20, MISS55 and MISS68 independently cover whiffs.
    for (vp, reference, idle) in [
        (0, [37.4787, 379.7337, 757.9955], 1124.1385),
        (2, [38.3822, 380.6902, 760.0181], 1124.3896),
        (1, [44.1847, 385.3215, 765.947], 1130.1455),
        (2, [41.7553, 380.9948, 765.7258], 1140.1082),
    ] {
        let (hits, end) = play(vp, 4., &[], true);
        assert_eq!(hits.len(), 3);
        for (actual, source) in hits.iter().zip(reference) {
            assert!((actual - source).abs() <= 10.);
        }
        assert!((end - idle).abs() <= 10., "vp{vp} {end} vs {idle}");
    }
    for (vp, idle) in [(0, 790.9373), (1, 791.3457), (2, 794.576)] {
        let (air, end) = play(vp, 4., &[], false);
        assert!(air.is_empty());
        assert!((end - idle).abs() <= 10., "vp{vp} {end} vs {idle}");
    }
}
