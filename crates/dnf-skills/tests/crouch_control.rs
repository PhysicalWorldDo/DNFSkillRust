use dnf_sim::control::ControlArena;
use dnf_skills::CrouchScript;

fn run_crouch(variant: u32) -> ControlArena {
    let mut arena = CrouchScript::create_arena(2, 1, variant, 148.5).unwrap();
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
fn crouch_variant1_matches_legacy_down_sit_and_rebound_timeline() {
    let arena = run_crouch(1);
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!((arena.actor.x, arena.actor.mp), (613.0, 9_999));
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(682.5));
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
            (0.0, "character/swordman/animation/down.ani"),
            (380.25, "character/swordman/animation/sit.ani"),
        ]
    );
    let down_frames: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| {
            event.kind == "frame" && event.fields["path"] == "character/swordman/animation/down.ani"
        })
        .map(|event| (event.time_ms, event.frame.unwrap()))
        .collect();
    assert_eq!(down_frames, vec![(0.0, 0), (53.625, 1), (107.25, 2)]);
    let sit = arena
        .events
        .events()
        .iter()
        .find(|event| {
            event.kind == "frame" && event.fields["path"] == "character/swordman/animation/sit.ani"
        })
        .unwrap();
    assert_eq!(sit.time_ms, 380.25);
    let buff = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "buff")
        .unwrap();
    assert_eq!(buff.time_ms, 682.5);
    assert_eq!(buff.fields["key"], "rebound");
    assert_eq!(buff.fields["duration"], 300.0);
    let cost = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "cost")
        .unwrap();
    assert_eq!(cost.fields["mp"], 1);
    assert_eq!(cost.fields["cooldown"], 5000);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 682.5);
    assert_eq!(end.fields["reason"], "complete");
}

#[test]
fn crouch_manual_variant_is_rejected_without_a_linked_down_state() {
    let mut arena = CrouchScript::create_arena(2, 1, 0, 148.5).unwrap();
    arena.input("A", true);
    assert!(arena.active.is_none());
    let reject = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "rejectCast")
        .unwrap();
    assert_eq!(reject.fields["reason"], "crouchDownOnly");
}
