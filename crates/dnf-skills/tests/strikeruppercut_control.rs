use dnf_sim::control::ControlArena;
use dnf_skills::StrikerUppercutScript;

fn run_uppercut() -> ControlArena {
    let mut arena = StrikerUppercutScript::create_arena(10, 0, 167.8).unwrap();
    arena.input("A", true);
    arena.advance(39.0).unwrap();
    arena.input("A", false);
    let remaining: f64 = (7000.0 - arena.now_ms - arena.pending_ms).max(0.0);
    arena.advance(remaining).unwrap();
    arena
}

#[test]
fn striker_uppercut_matches_legacy_rate_pause_and_delayed_slide() {
    let arena = run_uppercut();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 765.0);
    assert_eq!(arena.actor.mp, 10_000);
    assert_eq!(arena.targets[0].hp, 4_736_410_110);
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].rate, 1.996);
    assert_eq!(arena.casts[0].end_ms, Some(487.5));
    assert_eq!(arena.casts[0].reason.as_deref(), Some("complete"));

    let motion = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "motion")
        .unwrap();
    assert_eq!(
        motion.fields["path"],
        "character/fighter/animation/liftupper.ani"
    );
    assert_eq!(motion.fields["slot"], 22);
    assert_eq!(motion.fields["rate"], 1.996);
    let writes: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].time_ms, 136.5);
    assert_eq!(writes[0].fields["key"], "attack");
    assert_eq!(writes[0].fields["slot"], 1);
    assert_eq!(
        writes[0].fields["point"],
        serde_json::json!([671.5, 255.0, 50.0])
    );
    let pause = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "pause")
        .unwrap();
    assert_eq!(pause.time_ms, 136.5);
    assert_eq!(pause.fields["duration"], 110.0);
    let slide = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "slide")
        .unwrap();
    assert_eq!(slide.time_ms, 331.5);
    assert_eq!(slide.frame, Some(3));
    assert_eq!(slide.fields["velocity"], 1596.0);
    assert_eq!(slide.fields["acceleration"], -7_984.0);
    assert_eq!(slide.fields["limit"], 200.0);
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
            (136.5, 1),
            (292.5, 2),
            (331.5, 3),
            (370.5, 4),
            (468.0, 5)
        ]
    );
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 487.5);
    assert!(StrikerUppercutScript::for_level(21, 167.8).is_none());
}
