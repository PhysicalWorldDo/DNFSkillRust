use dnf_sim::control::ControlArena;
use dnf_skills::GoreCrossScript;

fn run_gore_cross() -> ControlArena {
    let mut arena = GoreCrossScript::create_arena(2, 51, 0, 148.5).unwrap();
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
fn gore_cross_matches_legacy_stage_hits_and_object_timeline() {
    let arena = run_gore_cross();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 613.0);
    assert_eq!(arena.actor.mp, 9_804);
    assert_eq!(arena.targets[0].hp, 4_736_410_108);
    assert!(arena.active.is_none());
    assert!(arena.objects.is_empty());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(633.75));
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
            (0.0, "character/swordman/animation/gorecross1.ani"),
            (273.0, "character/swordman/animation/gorecross2.ani"),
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
        vec![68.25, 307.125, 585.0]
    );
    assert_eq!(
        writes
            .iter()
            .map(|event| event.fields["key"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["attack", "attack", "finish"]
    );
    assert!(writes.iter().all(|event| event.fields["net"] == 1));
    let register = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "register")
        .unwrap();
    assert_eq!(register.time_ms, 550.875);
    assert_eq!(register.fields["object"], 20028);
    assert_eq!(register.fields["x"], 698.0);
    assert_eq!(register.fields["z"], 82.0);
    assert_eq!(register.fields["scale"], 1.56);
    let first_update = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "firstUpdate")
        .unwrap();
    assert_eq!(first_update.time_ms, 585.0);
    let destroy = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "destroy")
        .unwrap();
    assert_eq!(destroy.time_ms, 994.5);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end" && event.phase == "十字斩")
        .unwrap();
    assert_eq!(end.time_ms, 633.75);
}

#[test]
fn gore_cross_object_waits_for_the_next_world_update() {
    let mut arena = GoreCrossScript::create_arena(2, 51, 0, 148.5).unwrap();
    arena.input("A", true);
    arena.advance(550.875).unwrap();
    assert!(arena.objects.len() <= 1);
    // At the exact spawn instant, the object is constructed but not yet first-updated.
    if let Some(object) = arena.objects.first() {
        assert_eq!(object.ready_at_ms, 585.0 - 1e-7);
        assert!(!object.started);
    }
    arena.advance(34.125).unwrap();
    let first_update = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "firstUpdate")
        .unwrap();
    assert_eq!(first_update.time_ms, 585.0);
    assert!(GoreCrossScript::for_branch(1, 51, 148.5).is_none());
    assert!(GoreCrossScript::for_branch(2, 71, 148.5).is_none());
}
