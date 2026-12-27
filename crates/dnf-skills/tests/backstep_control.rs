use dnf_sim::control::ControlArena;
use dnf_skills::BackstepScript;

fn run_backstep() -> ControlArena {
    let mut arena = BackstepScript::create_arena(2, 1, 148.5).unwrap();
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
fn backstep_matches_the_legacy_phase_frames_and_final_pose() {
    let arena = run_backstep();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(
        (arena.actor.x, arena.actor.y, arena.actor.z),
        (413.0, 255.0, 0.0)
    );
    assert_eq!((arena.actor.hp, arena.actor.mp), (10_000, 9_999));
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 1);
    let cast = &arena.casts[0];
    assert_eq!(cast.skill, 169);
    assert_eq!(cast.title, "后跳");
    assert_eq!(cast.rate, 1.485);
    assert_eq!(cast.end_ms, Some(360.75));
    assert_eq!(cast.reason.as_deref(), Some("complete"));

    let motion = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "motion")
        .unwrap();
    assert_eq!(motion.time_ms, 0.0);
    assert_eq!(motion.phase, "后跳");
    assert_eq!(
        motion.fields["path"],
        "character/swordman/animation/attack3.ani"
    );
    assert_eq!(motion.fields["rate"], 1.0);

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
            (53.625, 1),
            (102.375, 2),
            (151.125, 3),
            (204.75, 4),
            (253.5, 5),
            (302.25, 6),
            (351.0, 7),
        ]
    );
    let voices: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "voice")
        .map(|event| (event.time_ms, event.fields["key"].as_str().unwrap()))
        .collect();
    assert_eq!(voices, vec![(0.0, "SM_BACKSTEP")]);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 360.75);
    assert_eq!(end.fields["reason"], "complete");
    let cost = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "cost")
        .unwrap();
    assert_eq!(cost.fields["mp"], 1);
    assert_eq!(cost.fields["cooldown"], 0);
}

#[test]
fn backstep_arc_is_visible_during_the_phase_and_resets_at_end() {
    let mut arena = BackstepScript::create_arena(2, 1, 148.5).unwrap();
    arena.input("A", true);
    arena.advance(175.5).unwrap(); // nine world updates; pending time stays zero
    assert!(arena.actor.z > 0.0, "mid-jump z should be visible");
    assert!(arena.actor.x < 613.0, "backstep must move opposite facing");
    arena.input("A", false);
    arena.advance(500.0).unwrap();
    assert_eq!(arena.actor.z, 0.0);
    assert_eq!(arena.actor.x, 413.0);
    assert!(arena.active.is_none());
}

#[test]
fn backstep_uses_the_embedded_branch_record_and_rejects_unsupported_branch() {
    let script = BackstepScript::for_branch(2, 1).unwrap();
    assert_eq!(script.branch(), 2);
    assert!(BackstepScript::for_branch(1, 1).is_none());
    assert!(BackstepScript::for_branch(2, 2).is_none());
}
