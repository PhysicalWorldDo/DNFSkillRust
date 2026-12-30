//! Charge indicators read the actual paid timers, even when the hotkey is ready.
use dnf_catalog::SkillKey;
use dnf_runtime::{Media, Scenario, Session};
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

fn start(tension: bool) -> Session {
    let mut scene = Scenario::new(SkillKey::new(14, 5, 302), 1).unwrap();
    scene.options["targets"] = json!([]);
    if !tension {
        scene.options["passives"] = json!({"285": 0});
    }
    Session::new(MEDIA.clone(), scene).unwrap()
}

#[test]
fn both_stocks_recover_in_order_without_restarting_the_previous_timer() {
    // K138 GG, empty, 7142. HUD transitions at +32.67, +1665.98, +5424.26,
    // +10828.34 ms relative to the first key. Use the first paid frame as zero.
    for (tension, period) in [(true, 5400.), (false, 6000.)] {
        let key = SkillKey::new(14, 5, 302);
        let mut s = start(tension);
        s.play_to(1636.);
        let first = s.world().recharge(302).unwrap();
        assert_eq!(first.pending, 1);
        assert_eq!(first.period_ms, period);
        assert_eq!(s.world().cooldown(302), 0.);
        let t0 = s.world().last_cast_start(302).unwrap();
        assert_eq!(first.remaining_ms, t0 + period - s.world().now());
        assert!(s.press_skill(key, 1));
        s.input("A", false);
        let queued = s.world().recharge(302).unwrap();
        assert_eq!(queued.pending, 2);
        assert_eq!(queued.remaining_ms, first.remaining_ms);
        s.advance(1620.);
        assert!(!s.press_skill(key, 1));
        s.play_to(t0 + period - 4.);
        assert_eq!(s.world().recharge(302).unwrap().pending, 2);
        assert_eq!(s.world().cooldown(302), 4.);
        s.advance(4.);
        let second = s.world().recharge(302).unwrap();
        assert_eq!(second.pending, 1);
        assert_eq!(second.remaining_ms, period);
        assert_eq!(s.world().cooldown(302), 0.);
        s.advance(period);
        assert!(s.world().recharge(302).is_none());
        if tension {
            for (observed, n) in [(5424.26, 1.), (10828.34, 2.)] {
                assert!((observed - 32.67 - n * period).abs() <= 10.);
            }
        }
    }
}

#[test]
fn training_refresh_clears_both_occupied_and_queued_slots() {
    let mut s = start(true);
    s.play_to(1660.);
    assert!(s.press_skill(SkillKey::new(14, 5, 302), 1));
    assert_eq!(s.world().recharge(302).unwrap().pending, 2);
    s.refresh_cooldowns();
    assert!(s.world().recharge(302).is_none());
    assert_eq!(s.world().ready_at(302), None);
    s.advance(2400.);
    assert!(s.world().recharge(302).is_none());
}
