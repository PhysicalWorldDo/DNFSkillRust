use dnf_sim::control::ControlArena;
use dnf_skills::GroundWaveScript;

fn run_ground_wave() -> ControlArena {
    let mut arena = GroundWaveScript::create_arena(2, 51, 0, 148.5).unwrap();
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
fn ground_wave_matches_actor_object_hit_and_destroy_timeline() {
    let arena = run_ground_wave();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 643.0);
    assert_eq!(arena.actor.mp, 9_874);
    assert_eq!(arena.targets[0].hp, 4_736_410_110);
    assert!(arena.active.is_none());
    assert!(arena.objects.is_empty());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(253.5));
    assert_eq!(arena.casts[0].reason.as_deref(), Some("complete"));

    let motion = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "motion")
        .unwrap();
    assert_eq!(
        motion.fields["path"],
        "character/swordman/animation/wave.ani"
    );
    assert_eq!(motion.fields["slot"], 30);
    assert_eq!(motion.fields["rate"], 1.485);
    let actor_frames: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "frame" && event.phase == "地裂·波动剑")
        .map(|event| (event.time_ms, event.frame.unwrap()))
        .collect();
    assert_eq!(
        actor_frames,
        vec![
            (0.0, 0),
            (0.0, 1),
            (34.125, 2),
            (68.25, 3),
            (102.375, 4),
            (136.5, 5),
            (165.75, 6),
            (199.875, 7),
            (234.0, 8),
        ]
    );
    let register = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "register")
        .unwrap();
    assert_eq!(register.time_ms, 68.25);
    assert_eq!(register.fields["object"], 20001);
    assert_eq!(register.fields["x"], 621.0);
    assert_eq!(register.fields["scale"], 1.91);
    let first_update = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "firstUpdate")
        .unwrap();
    assert_eq!(first_update.time_ms, 73.125);
    assert_eq!(first_update.fields["object"], 20001);

    let writes: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].time_ms, 73.125);
    assert_eq!(writes[0].phase, "object");
    assert_eq!(writes[0].fields["object"], 20001);
    assert_eq!(writes[0].fields["key"], "attack");
    assert_eq!(writes[0].fields["net"], 1);
    let pause = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "pause")
        .unwrap();
    assert_eq!(pause.time_ms, 73.125);
    assert_eq!(pause.fields["duration"], 10.0);
    let object_frames: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "frame" && event.phase == "object")
        .map(|event| (event.time_ms, event.frame.unwrap()))
        .collect();
    assert_eq!(
        object_frames,
        vec![
            (73.125, 0),
            (151.125, 1),
            (214.5, 2),
            (292.5, 3),
            (351.0, 4),
        ]
    );
    let destroy = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "destroy")
        .unwrap();
    assert_eq!(destroy.time_ms, 409.5);
    assert_eq!(destroy.fields["object"], 20001);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 253.5);
}

#[test]
fn ground_wave_object_is_scaled_and_has_independent_lifetime() {
    let mut arena = GroundWaveScript::create_arena(2, 51, 0, 148.5).unwrap();
    arena.input("A", true);
    arena.advance(78.0).unwrap();
    assert!(arena.active.is_some());
    assert_eq!(arena.objects.len(), 1);
    let object = &arena.objects[0];
    assert_eq!(object.object_id, 20001);
    assert_eq!(object.scale, 1.91);
    assert_eq!(object.position.x, 621.0);
    assert!(object.seen.contains("1"));
    arena.advance(360.0).unwrap();
    assert!(arena.active.is_none());
    assert!(arena.objects.is_empty());
}
