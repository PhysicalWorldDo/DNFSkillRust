use dnf_sim::control::ControlArena;
use dnf_skills::AshenForkScript;

fn run_ashen_fork() -> ControlArena {
    let mut arena = AshenForkScript::create_arena(56, 1, 148.5).unwrap();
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
fn ashen_fork_variant1_matches_legacy_jump_strike_and_object_timeline() {
    let arena = run_ashen_fork();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 677.0);
    assert_eq!(arena.actor.z, 0.0);
    assert_eq!(arena.actor.mp, 9_903);
    assert_eq!(arena.targets[0].hp, 4_736_410_109);
    assert!(arena.active.is_none());
    assert!(arena.objects.is_empty());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(516.75));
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
            (0.0, "character/swordman/animation/jump.ani", 1.485),
            (273.0, "character/swordman/animation/ashenfork.ani", 1.0),
        ]
    );
    let writes: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(writes.len(), 2);
    assert_eq!(
        writes.iter().map(|event| event.time_ms).collect::<Vec<_>>(),
        vec![424.125, 521.625]
    );
    assert_eq!(writes[0].fields["key"], "attack1");
    assert_eq!(writes[0].fields["slot"], 9);
    assert_eq!(writes[1].fields["key"], "attack2");
    assert_eq!(writes[1].fields["object"], 20016);
    assert!(writes.iter().all(|event| event.fields["net"] == 1));
    let register = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "register")
        .unwrap();
    assert_eq!(register.time_ms, 516.75);
    assert_eq!(register.fields["object"], 20016);
    assert_eq!(register.fields["x"], 677.0);
    assert_eq!(register.fields["scale"], 1.95);
    let first_update = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "firstUpdate")
        .unwrap();
    assert_eq!(first_update.time_ms, 521.625);
    let destroy = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "destroy")
        .unwrap();
    assert_eq!(destroy.time_ms, 858.0);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 516.75);
}

#[test]
fn ashen_fork_variant1_reaches_airborne_peak_before_strike() {
    let mut arena = AshenForkScript::create_arena(56, 1, 148.5).unwrap();
    arena.input("A", true);
    arena.advance(136.5).unwrap();
    assert!(arena.actor.z > 0.0);
    assert!(arena.active.is_some());
    arena.advance(140.0).unwrap();
    assert!(arena.active.is_some());
    assert!(arena.actor.z >= 0.0);
    assert!(AshenForkScript::for_branch(1, 56, 148.5).is_none());
    assert!(AshenForkScript::for_branch(2, 71, 148.5).is_none());
}
