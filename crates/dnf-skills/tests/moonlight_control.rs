use dnf_sim::control::ControlArena;
use dnf_skills::MoonlightSlashScript;

fn run_moonlight() -> ControlArena {
    let mut arena = MoonlightSlashScript::create_arena(52, 0, 148.5).unwrap();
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
fn moonlight_slash_matches_legacy_two_stage_and_object_timeline() {
    let arena = run_moonlight();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 628.0);
    assert_eq!(arena.actor.mp, 9_862);
    assert_eq!(arena.targets[0].hp, 4_736_410_108);
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(682.5));
    assert_eq!(arena.casts[0].rate, 1.48);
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
            (
                0.0,
                "character/swordman/animation/moonlightslashdemoniccrownfirstslash_body.ani"
            ),
            (
                331.5,
                "character/swordman/animation/moonlightslashdemoniccrownsecondslash_body.ani"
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
        vec![58.5, 336.375, 1014.0]
    );
    assert_eq!(
        writes
            .iter()
            .map(|event| event.fields["key"].as_str().unwrap())
            .collect::<Vec<_>>(),
        vec!["awakeattack1", "awakeattack2", "awakeattack3"]
    );
    assert!(writes.iter().all(|event| event.fields["net"] == 1));
    let register = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "register")
        .unwrap();
    assert_eq!(register.time_ms, 667.875);
    assert_eq!(register.fields["object"], 109_054_640);
    assert_eq!(register.fields["x"], 628.0);
    assert_eq!(register.fields["y"], 254.0);
    assert_eq!(register.fields["scale"], 1.35);
    let first_update = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "firstUpdate")
        .unwrap();
    assert_eq!(first_update.time_ms, 672.75);
    let pause_times: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "pause")
        .map(|event| event.time_ms)
        .collect();
    assert_eq!(pause_times, vec![58.5, 336.375]);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end" && event.phase == "月光斩")
        .unwrap();
    assert_eq!(end.time_ms, 682.5);
}

#[test]
fn moonlight_only_claims_the_verified_branch_two_sequence() {
    assert!(MoonlightSlashScript::for_branch(2, 52, 148.5).is_some());
    assert!(MoonlightSlashScript::for_branch(3, 52, 169.5).is_none());
    assert!(MoonlightSlashScript::for_branch(2, 71, 148.5).is_none());
}
