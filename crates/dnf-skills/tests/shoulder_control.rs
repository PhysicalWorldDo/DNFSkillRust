use dnf_sim::control::ControlArena;
use dnf_skills::ShoulderScript;

fn run_shoulder() -> ControlArena {
    let mut arena = ShoulderScript::create_arena(46, 0, 167.8).unwrap();
    arena.input("A", true);
    arena.advance(39.0).unwrap();
    arena.input("A", false);
    let remaining: f64 = (7000.0 - arena.now_ms - arena.pending_ms).max(0.0);
    arena.advance(remaining).unwrap();
    arena
}

#[test]
fn shoulder_matches_legacy_slide_hit_pause_and_finish() {
    let arena = run_shoulder();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 625.0);
    assert_eq!(arena.actor.mp, 9_709);
    assert_eq!(arena.targets[0].hp, 4_736_410_110);
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].rate, 1.678);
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
        "character/fighter/animation/shouldercharge.ani"
    );
    assert_eq!(motion.fields["slot"], 67);
    assert_eq!(motion.fields["rate"], 1.678);
    let writes: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].time_ms, 78.0);
    assert_eq!(writes[0].fields["key"], "attack1");
    assert_eq!(writes[0].fields["slot"], 11);
    assert_eq!(
        writes[0].fields["point"],
        serde_json::json!([686.0, 255.0, 52.5])
    );
    let pause = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "pause")
        .unwrap();
    assert_eq!(pause.time_ms, 78.0);
    assert_eq!(pause.fields["duration"], 100.0);
    let slide = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "slide")
        .unwrap();
    assert_eq!(slide.fields["velocity"], 167.0);
    assert_eq!(slide.fields["acceleration"], -1174.0);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 487.5);
}

#[test]
fn shoulder_uses_the_long_forward_slide_row_when_holding_forward() {
    let mut arena = ShoulderScript::create_arena(46, 0, 167.8).unwrap();
    arena.input("right", true);
    arena.input("A", true);
    arena.advance(39.0).unwrap();
    arena.input("A", false);
    arena.advance(7000.0).unwrap();
    let slide = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "slide")
        .unwrap();
    assert_eq!(slide.fields["velocity"], 1342.0);
    assert_eq!(slide.fields["acceleration"], -4195.0);
    assert_eq!(slide.fields["limit"], 320.0);
    assert!(arena.actor.x > 625.0);
    assert!(ShoulderScript::for_level(71, 167.8).is_none());
}
