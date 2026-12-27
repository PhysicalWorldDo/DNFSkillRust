use dnf_sim::control::ControlArena;
use dnf_skills::LeapScript;

fn run_leap() -> ControlArena {
    let mut arena = LeapScript::create_arena(2, 1, 0, 148.5).unwrap();
    let inputs = [(0.0, "A", true), (39.0, "A", false)];
    for (at, key, down) in inputs {
        let wait: f64 = (at - arena.now_ms - arena.pending_ms).max(0.0);
        arena.advance(wait).unwrap();
        arena.input(key, down);
    }
    let remaining: f64 = (7000.0 - arena.now_ms - arena.pending_ms).max(0.0);
    arena.advance(remaining).unwrap();
    arena
}

#[test]
fn leap_activates_buff_and_matches_legacy_cast_timeline() {
    let arena = run_leap();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 613.0);
    assert_eq!(arena.actor.mp, 9_987);
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(399.75));
    assert_eq!(arena.casts[0].reason.as_deref(), Some("complete"));
    let motion = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "motion")
        .unwrap();
    assert_eq!(
        motion.fields["path"],
        "character/swordman/animation/summon2.ani"
    );
    assert_eq!(motion.fields["rate"], 1.485);
    let buff = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "buff" && event.fields["key"] == "leap")
        .unwrap();
    assert_eq!(buff.time_ms, 0.0);
    assert_eq!(buff.fields["duration"], 20_000.0);
    assert_eq!(buff.fields["jumpRate"], 1.2);
    let frames: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "frame")
        .map(|event| (event.time_ms, event.frame.unwrap()))
        .collect();
    assert_eq!(
        frames,
        vec![
            (0.0, 0),
            (34.125, 1),
            (68.25, 2),
            (102.375, 3),
            (136.5, 4),
            (165.75, 5),
            (199.875, 6),
            (234.0, 7),
            (268.125, 8),
            (297.375, 9),
            (331.5, 10),
            (365.625, 11),
        ]
    );
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 399.75);
    assert_eq!(end.fields["reason"], "complete");
}

#[test]
fn leap_recast_while_live_toggles_the_buff_off() {
    let mut arena = LeapScript::create_arena(2, 1, 0, 148.5).unwrap();
    arena.input("A", true);
    arena.advance(400.0).unwrap();
    arena.input("A", false);
    arena.advance(5_000.0).unwrap();
    arena.input("A", true);
    let buffs: usize = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "buff" && event.fields["key"] == "leap")
        .count();
    let removed: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "removeBuff" && event.fields["key"] == "leap")
        .collect();
    assert_eq!(buffs, 1);
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].fields["reason"], "toggle");
}
