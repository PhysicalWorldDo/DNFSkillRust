use dnf_sim::control::ControlArena;
use dnf_skills::GhostSlashScript;

fn run_ghost_slash() -> ControlArena {
    let mut arena = GhostSlashScript::create_arena(59, 0, 148.5).unwrap();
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
fn ghost_slash_matches_legacy_actor_and_phantom_object_timeline() {
    let arena = run_ghost_slash();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 613.0);
    assert_eq!(arena.actor.mp, 9_833);
    assert_eq!(arena.targets[0].hp, 4_736_410_109);
    assert!(arena.active.is_none());
    assert!(arena.objects.is_empty());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(663.0));
    assert_eq!(arena.casts[0].reason.as_deref(), Some("complete"));

    let motion = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "motion")
        .unwrap();
    assert_eq!(
        motion.fields["path"],
        "character/swordman/animation/hardattackmain_body.ani"
    );
    assert_eq!(motion.fields["slot"], 317);
    assert_eq!(motion.fields["rate"], 1.485);
    let writes: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(writes.len(), 2);
    assert_eq!(
        writes.iter().map(|event| event.time_ms).collect::<Vec<_>>(),
        vec![102.375, 107.25]
    );
    assert_eq!(writes[0].fields["key"], "awakeattack");
    assert_eq!(writes[0].fields["slot"], 186);
    assert_eq!(writes[1].fields["key"], "awakedrive");
    assert_eq!(writes[1].fields["object"], 109_054_641);
    assert!(writes.iter().all(|event| event.fields["net"] == 1));
    let register = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "register")
        .unwrap();
    assert_eq!(register.time_ms, 102.375);
    assert_eq!(register.fields["object"], 109_054_641);
    assert_eq!(register.fields["x"], 613.0);
    assert_eq!(register.fields["y"], 256.0);
    assert_eq!(register.fields["z"], 1.0);
    let first_update = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "firstUpdate")
        .unwrap();
    assert_eq!(first_update.time_ms, 107.25);
    let pauses: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "pause")
        .map(|event| (event.time_ms, event.fields["duration"].as_f64().unwrap()))
        .collect();
    assert_eq!(pauses, vec![(102.375, 100.0), (107.25, 30.0)]);
    let destroy = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "destroy")
        .unwrap();
    assert_eq!(destroy.time_ms, 819.0);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 663.0);
}

#[test]
fn ghost_slash_claims_only_the_verified_soulbringer_branch() {
    assert!(GhostSlashScript::for_branch(2, 59, 148.5).is_some());
    assert!(GhostSlashScript::for_branch(3, 59, 169.5).is_none());
    assert!(GhostSlashScript::for_branch(2, 71, 148.5).is_none());
}
