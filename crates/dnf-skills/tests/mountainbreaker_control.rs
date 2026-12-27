use dnf_sim::control::ControlArena;
use dnf_skills::MountainBreakerScript;

fn run_mountain_breaker() -> ControlArena {
    let mut arena = MountainBreakerScript::create_arena(2, 53, 0, 148.5).unwrap();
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
fn mountain_breaker_matches_legacy_hop_multi_hit_timeline() {
    let arena = run_mountain_breaker();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 661.0);
    assert_eq!(arena.actor.z, 0.0);
    assert_eq!(arena.actor.mp, 9_883);
    assert_eq!(arena.targets[0].hp, 4_736_410_108);
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(682.5));
    assert_eq!(arena.casts[0].reason.as_deref(), Some("complete"));

    let motions: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "motion")
        .map(|event| {
            (
                event.time_ms,
                event.fields["path"].as_str().unwrap(),
                event.fields["rate"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        motions,
        vec![
            (
                0.0,
                "character/swordman/animation/hopsmashready_body.ani",
                1.0
            ),
            (
                58.5,
                "character/swordman/animation/hopsmashattack_body.ani",
                2.227
            ),
        ]
    );
    let installs: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "install")
        .collect();
    assert_eq!(installs.len(), 2);
    assert_eq!(installs[0].time_ms, 253.5);
    assert_eq!(installs[0].fields["slot"], 24);
    assert_eq!(installs[1].time_ms, 468.0);
    assert_eq!(installs[1].fields["slot"], 25);
    let clears: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "clear" && event.fields["reason"] == "multi")
        .collect();
    assert_eq!(clears.len(), 1);
    assert_eq!(clears[0].time_ms, 370.5);
    let writes: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(writes.len(), 3);
    assert_eq!(
        writes.iter().map(|event| event.time_ms).collect::<Vec<_>>(),
        vec![253.5, 370.5, 468.0]
    );
    assert!(writes.iter().all(|event| event.fields["net"] == 1));
    let pauses: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "pause")
        .map(|event| event.time_ms)
        .collect();
    assert_eq!(pauses, vec![253.5, 370.5, 468.0]);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 682.5);
}

#[test]
fn mountain_breaker_is_airborne_during_attack_and_lands_before_finish() {
    let mut arena = MountainBreakerScript::create_arena(2, 53, 0, 148.5).unwrap();
    arena.input("A", true);
    arena.advance(39.0).unwrap();
    arena.input("A", false);
    // Advance to an airborne sample after the motion has started.
    arena.advance(150.0).unwrap();
    assert!(arena.active.is_some());
    assert!(arena.actor.z > 0.0);
    arena.advance(100.0).unwrap();
    assert!(arena.targets[0].hp < 4_736_410_111);
    arena.advance(500.0).unwrap();
    assert_eq!(arena.actor.z, 0.0);
    assert!(arena.active.is_none());
    assert!(MountainBreakerScript::for_branch(1, 53, 148.5).is_none());
    assert!(MountainBreakerScript::for_branch(2, 71, 148.5).is_none());
}
