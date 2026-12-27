use dnf_sim::control::ControlArena;
use dnf_skills::GuardScript;

fn field_f64(arena: &ControlArena, kind: &str, field: &str) -> Vec<(f64, f64)> {
    arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == kind)
        .filter_map(|event| Some((event.time_ms, event.fields.get(field)?.as_f64()?)))
        .collect()
}

fn voice_times(arena: &ControlArena) -> Vec<(f64, String)> {
    arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "voice")
        .map(|event| {
            (
                event.time_ms,
                event.fields["key"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn run_guard(variant: u32) -> ControlArena {
    let mut arena = GuardScript::create_arena(2, 5, variant, 148.5).unwrap();
    let inputs: &[(f64, &str, bool)] = if variant == 0 {
        &[
            (0.0, "A", true),
            (130.0, "shift", true),
            (169.0, "shift", false),
            (350.0, "A", false),
        ]
    } else {
        &[(0.0, "A", true), (39.0, "A", false)]
    };
    for &(at, key, down) in inputs {
        let wait = (at - arena.now_ms - arena.pending_ms).max(0.0);
        arena.advance(wait).unwrap();
        arena.input(key, down);
    }
    let remaining: f64 = (7000.0 - arena.now_ms - arena.pending_ms).max(0.0);
    arena.advance(remaining).unwrap();
    arena
}

fn reason(event: &dnf_sim::ControlEvent) -> &str {
    event.fields["reason"].as_str().unwrap_or_default()
}

#[test]
fn guard_normal_path_matches_the_legacy_event_timeline() {
    let arena = run_guard(0);
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!((arena.actor.hp, arena.actor.mp), (9700, 9997));
    assert_eq!(arena.actor.state, "stand");
    assert!(arena.active.is_none());
    assert_eq!(arena.timers.get(&1), Some(&2000.0));

    let motion = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "motion")
        .unwrap();
    assert_eq!(motion.time_ms, 0.0);
    assert_eq!(motion.phase, "格挡");
    assert_eq!(
        motion.fields["path"],
        "character/swordman/animation/guard.ani"
    );
    assert_eq!(motion.fields["slot"], 20);
    assert_eq!(motion.fields["rate"], 1.485);
    let frame = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "frame")
        .unwrap();
    assert_eq!((frame.time_ms, frame.frame), (0.0, Some(0)));

    assert_eq!(
        voice_times(&arena),
        vec![
            (0.0, "SM_GUARD".to_owned()),
            (0.0, "SWD_GUARD".to_owned()),
            (117.0, "SWD_GUARDED".to_owned()),
            (336.375, "SWD_GUARD_END".to_owned()),
        ]
    );
    assert_eq!(field_f64(&arena, "payment", "mp"), vec![(117.0, 3.0)]);
    let payment = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "payment")
        .unwrap();
    assert_eq!(payment.fields["remainingMP"], 9997);
    let incoming = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "incoming")
        .unwrap();
    assert_eq!(incoming.time_ms, 117.0);
    assert_eq!(incoming.fields["amount"], 500);
    assert_eq!(incoming.fields["accepted"], 300);
    assert_eq!(incoming.fields["hp"], 9700);

    let at_hit: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| {
            event.time_ms == 117.0
                && matches!(event.kind.as_str(), "payment" | "voice" | "incoming")
        })
        .map(|event| event.kind.as_str())
        .collect();
    assert_eq!(at_hit, ["payment", "voice", "incoming"]);
    let finish: Vec<_> = arena.events.events().iter().rev().take(2).collect();
    assert_eq!(finish[1].kind, "voice");
    assert_eq!(finish[1].fields["key"], "SWD_GUARD_END");
    assert_eq!(finish[0].kind, "end");
    assert_eq!(finish[0].time_ms, 336.375);
    assert_eq!(reason(finish[0]), "complete");
    let cost = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "cost")
        .unwrap();
    assert_eq!(cost.fields["mp"], 0);
    assert_eq!(cost.fields["cooldown"], 2000);
}

#[test]
fn guard_onslaught_variant_matches_the_legacy_95ms_trigger() {
    let arena = run_guard(1);
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!((arena.actor.hp, arena.actor.mp), (9700, 9997));
    assert_eq!(
        voice_times(&arena),
        vec![
            (0.0, "SM_GUARD".to_owned()),
            (0.0, "SWD_GUARD".to_owned()),
            (97.5, "SWD_GUARDED".to_owned()),
            (351.0, "SWD_GUARD_END".to_owned()),
        ]
    );
    assert_eq!(field_f64(&arena, "payment", "mp"), vec![(97.5, 3.0)]);
    let incoming: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "incoming")
        .collect();
    assert_eq!(incoming.len(), 1);
    assert_eq!(incoming[0].time_ms, 97.5);
    assert_eq!(incoming[0].fields["accepted"], 300);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 351.0);
    assert_eq!(reason(end), "complete");
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].skill, 1);
    assert_eq!(arena.casts[0].end_ms, Some(351.0));
    assert_eq!(arena.casts[0].reason.as_deref(), Some("complete"));
}

#[test]
fn guard_controller_reads_its_level_row_from_the_typed_catalog() {
    let script = GuardScript::for_branch(2, 5, 0, 148.5).unwrap();
    assert_eq!(script.branch(), 2);
    // Only the four slayer branches use shared Guard; weaponmaster has its own.
    assert!(GuardScript::for_branch(1, 5, 0, 150.0).is_none());
    assert!(GuardScript::for_branch(2, 0, 0, 148.5).is_none());
}
