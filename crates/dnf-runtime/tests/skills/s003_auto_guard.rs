use dnf_core::SkillKey;
use dnf_runtime::{Scenario, Session};
use dnf_sim::world::EventKind;

const AUTO_GUARD: SkillKey = SkillKey::new(0, 1, 3);

#[test]
fn auto_guard_keeps_the_start_layer_until_the_loop_takes_over() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut scene = Scenario::new(AUTO_GUARD, 0).unwrap();
        scene.options["dir"] = dir.into();
        scene.options["targets"] = if empty {
            serde_json::json!([])
        } else {
            serde_json::json!([{"x":713, "mode":"lock"}])
        };
        let mut s = Session::new(media.clone(), scene).unwrap();
        let pose = s.world().actor().pose;
        assert!(s.press_skill(AUTO_GUARD, 0));
        s.advance(39.);
        s.input("A", false);
        // In both 7142 takes the five 80 ms frames play at 90.4%.
        // The old 100% layer had already disappeared by this tick.
        s.advance(390.);
        let [start] = s.world().effects() else {
            panic!("missing start layer at 429 ms")
        };
        assert!(
            start
                .track
                .motion
                .clock
                .path
                .ends_with("/selfbuff_start.ani")
        );
        assert_eq!((start.track.rate, start.track.frame), (0.904, 4));
        assert!(!s.world().has("autoGuard"));
        s.advance(19.5);
        let [next] = s.world().effects() else {
            panic!("expected only the loop layer")
        };
        assert!(next.track.motion.clock.path.ends_with("/selfbuff_loop.ani"));
        assert_eq!(next.track.rate, 0.904);
        s.advance(214.5);
        assert!(s.world().active().is_none() && s.world().effects().is_empty());
        let buff = s.world().buffs()["autoGuard"];
        assert_eq!((buff.start, buff.until - buff.start), (663., 120000.));
        s.advance(3000.);
        let r = s.report();
        assert_eq!(r.effects.len(), 2);
        assert_eq!(r.releases.len(), 2);
        assert_eq!(r.releases[0].0, r.effects[1].0);
        assert_eq!(r.releases[0].0, 443.625);
        assert_eq!(r.releases[1].0, buff.start);
        assert_eq!(s.world().actor().pose, pose);
        assert_eq!(r.begin, [(0., 3)]);
        assert!(r.contacts.is_empty() && r.objects.is_empty() && r.hits.is_empty());
        assert!(r.refused.is_empty() && r.missing.is_empty());
    }
}

#[test]
fn upper_slash_owns_the_hit_and_preserves_auto_guard() {
    let media = crate::media();
    let upper = SkillKey::new(0, 1, 46);
    for at in [1691.584, 1661.872] {
        let mut scene = Scenario::new(AUTO_GUARD, 0).unwrap();
        scene.options["targets"] = serde_json::json!([{"x":713, "mode":"lock"}]);
        let mut s = Session::new(media.clone(), scene).unwrap();
        assert!(s.press_skill(AUTO_GUARD, 0));
        s.input("A", false);
        s.advance(at);
        let guard = s.world().buffs()["autoGuard"];
        assert!(s.press_skill(upper, 0));
        s.input("A", false);
        s.advance(4200.);
        let hits: Vec<_> = s
            .events()
            .iter()
            .filter(|e| matches!(e.kind, EventKind::Accept { .. }))
            .map(|e| e.skill)
            .collect();
        assert_eq!(hits, [upper]);
        let active = s.world().buffs()["autoGuard"];
        assert_eq!(
            (active.origin.cast, active.until),
            (guard.origin.cast, guard.until)
        );
        assert!(s.world().active().is_none());
        assert!(s.report().missing.is_empty());
    }
}

#[test]
fn interrupted_cast_drops_the_layer_without_granting_the_buff() {
    let media = crate::media();
    for delay in [100., 500.] {
        let mut s = Session::new(media.clone(), Scenario::new(AUTO_GUARD, 0).unwrap()).unwrap();
        assert!(s.press_skill(AUTO_GUARD, 0));
        s.input("A", false);
        s.advance(delay);
        assert_eq!(s.world().effects().len(), 1);
        assert!(s.input("shift", true));
        assert!(s.world().effects().is_empty());
        s.advance(800.);
        assert!(!s.world().has("autoGuard"));
        assert_eq!(s.world().actor().hp, 9500);
        assert_eq!(s.report().end[0].2, "interrupted");
    }
}

#[test]
fn practice_hit_direction_matters_even_at_full_guard_chance() {
    let media = crate::media();
    // The stock level-10 demo seed happens to miss the frontal guard roll.
    for (variant, hp, hits) in [(0, 9764, 1), (1, 9500, 0)] {
        let mut scene = Scenario::new(AUTO_GUARD, variant).unwrap();
        scene.options["level"] = 20.into();
        let mut s = Session::new(media.clone(), scene).unwrap();
        s.replay();
        let r = s.report();
        assert_eq!(s.world().actor().hp, hp);
        assert_eq!(r.contacts.len(), hits);
        assert_eq!(r.costs.len(), 1);
        assert_eq!(
            r.voices.iter().filter(|(_, v)| v == "SWD_GUARDED").count(),
            hits
        );
        assert!(s.world().has("autoGuard") && !s.world().has("guardArmor"));
        assert!(r.missing.is_empty() && r.refused.is_empty());
    }
}

#[test]
fn auto_guard_expires_and_can_be_cast_again_before_reset() {
    let media = crate::media();
    let mut scene = Scenario::new(AUTO_GUARD, 0).unwrap();
    scene.options["mp"] = 460.into();
    let mut s = Session::new(media, scene).unwrap();
    assert!(s.press_skill(AUTO_GUARD, 0));
    s.input("A", false);
    s.advance(900.);
    assert!(!s.press_skill(AUTO_GUARD, 0));
    assert_eq!(s.world().actor().mp, 230);
    let expiry = s.world().buffs()["autoGuard"].until;
    let step = s.world().base_step();
    s.advance(expiry - s.world().time() - step);
    assert!(s.world().has("autoGuard"));
    s.advance(2. * step);
    assert!(!s.world().has("autoGuard"));
    assert!(s.press_skill(AUTO_GUARD, 0));
    s.advance(900.);
    assert_eq!(s.world().actor().mp, 0);
    assert!(s.world().has("autoGuard"));
    s.reset();
    assert!(!s.world().has("autoGuard") && s.world().effects().is_empty());
    assert_eq!(s.world().cooldown(3), 0.);
    assert_eq!(s.world().actor().mp, 460);
}
