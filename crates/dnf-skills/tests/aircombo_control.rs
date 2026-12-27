use dnf_sim::control::ControlArena;
use dnf_skills::AirComboScript;

fn run_air_combo() -> ControlArena {
    let mut arena = AirComboScript::create_arena(1, 1, 148.5).unwrap();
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
fn air_combo_variant1_matches_legacy_four_phase_timeline() {
    let arena = run_air_combo();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 649.0);
    assert_eq!(arena.actor.z, 0.0);
    assert_eq!(arena.actor.mp, 9_995);
    assert_eq!(arena.targets[0].hp, 4_736_410_108);
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(1092.0));
    assert_eq!(arena.casts[0].reason.as_deref(), Some("complete"));

    let motions: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "motion")
        .map(|event| (event.time_ms, event.fields["path"].as_str().unwrap()))
        .collect();
    assert_eq!(
        motions,
        vec![
            (0.0, "character/swordman/animation/jump.ani"),
            (224.25, "character/swordman/animation/jumpattack.ani"),
            (
                448.5,
                "character/swordman/animation/jumpattackmultislash1.ani"
            ),
            (
                770.25,
                "character/swordman/animation/jumpattackmultislash2.ani"
            ),
        ]
    );
    let writes: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(writes.len(), 3);
    assert_eq!(
        writes.iter().map(|event| event.time_ms).collect::<Vec<_>>(),
        vec![326.625, 482.625, 858.0]
    );
    assert!(writes.iter().all(|event| event.fields["key"] == "attack1"));
    assert!(
        writes
            .iter()
            .all(|event| event.fields["slot"] == "character/swordman/attackinfo/jumpattack.atk")
    );
    assert!(writes.iter().all(|event| event.fields["net"] == 1));
    let pauses: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "pause")
        .map(|event| (event.time_ms, event.fields["duration"].as_f64().unwrap()))
        .collect();
    assert_eq!(
        pauses,
        vec![(326.625, 70.0), (482.625, 70.0), (858.0, 70.0)]
    );
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 1092.0);
}

#[test]
fn air_combo_is_airborne_during_attacks_and_returns_to_ground() {
    let mut arena = AirComboScript::create_arena(1, 1, 148.5).unwrap();
    arena.input("A", true);
    arena.advance(250.0).unwrap();
    assert!(arena.active.is_some());
    assert!(arena.actor.z > 0.0);
    arena.advance(1_000.0).unwrap();
    assert_eq!(arena.actor.z, 0.0);
    assert!(arena.active.is_none());
    assert!(AirComboScript::for_branch(1, 1, 148.5).is_none());
    assert!(AirComboScript::for_branch(2, 12, 148.5).is_none());
}
