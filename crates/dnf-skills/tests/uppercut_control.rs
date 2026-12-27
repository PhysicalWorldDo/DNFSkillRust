use dnf_sim::control::ControlArena;
use dnf_skills::UppercutScript;

fn run_uppercut() -> ControlArena {
    let mut arena = UppercutScript::create_arena(2, 10, 0, 148.5).unwrap();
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
fn uppercut_matches_the_legacy_hit_pause_and_finish_timeline() {
    let arena = run_uppercut();
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 642.0);
    assert_eq!((arena.actor.y, arena.actor.z), (255.0, 0.0));
    assert_eq!((arena.actor.hp, arena.actor.mp), (10_000, 10_000));
    assert!(arena.active.is_none());
    assert_eq!(arena.targets.len(), 1);
    assert_eq!(arena.targets[0].hp, 4_736_410_110);

    let cast = &arena.casts[0];
    assert_eq!(cast.skill, 46);
    assert_eq!(cast.title, "上挑");
    assert_eq!(cast.action, Some(162));
    assert_eq!(cast.rate, 1.485);
    assert_eq!(cast.end_ms, Some(438.75));
    assert_eq!(cast.reason.as_deref(), Some("complete"));

    let motion = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "motion")
        .unwrap();
    assert_eq!(
        motion.path(),
        "character/swordman/animation/ghoststepupper.ani"
    );
    assert_eq!(motion.fields["rate"], 1.485);
    assert_eq!(motion.fields["slot"], 452);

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
            (34.125, 1),
            (68.25, 2),
            (175.5, 3),
            (209.625, 4),
            (238.875, 5),
            (273.0, 6),
            (307.125, 7),
            (341.25, 8),
        ]
    );

    let accept: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "accept")
        .collect();
    assert_eq!(accept.len(), 1);
    assert_eq!(accept[0].time_ms, 68.25);
    assert_eq!(accept[0].fields["key"], "attack1");
    assert_eq!(accept[0].fields["slot"], 10);
    assert_eq!(accept[0].fields["target"], "1");
    let write: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(write.len(), 1);
    assert_eq!(write[0].time_ms, 68.25);
    assert_eq!(write[0].fields["net"], 1);
    assert_eq!(write[0].fields["before"], 4_736_410_111i64);
    assert_eq!(write[0].fields["after"], 4_736_410_110i64);
    let pause = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "pause")
        .unwrap();
    assert_eq!(pause.time_ms, 68.25);
    assert_eq!(pause.fields["duration"], 70.0);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 438.75);
}

#[test]
fn uppercut_attack_boxes_only_exist_on_source_frames_two_and_three() {
    let mut arena = UppercutScript::create_arena(2, 10, 0, 148.5).unwrap();
    arena.input("A", true);
    let frames = &arena.active.as_ref().unwrap().clock.frames;
    assert_eq!(frames.len(), 9);
    assert!(frames[0].attack_boxes.is_empty());
    assert!(frames[1].attack_boxes.is_empty());
    assert_eq!(frames[2].attack_boxes.len(), 2);
    assert_eq!(frames[3].attack_boxes.len(), 2);
    assert!(frames[4].attack_boxes.is_empty());
    assert!(frames[8].attack_boxes.is_empty());

    arena.advance(39.0).unwrap();
    assert_eq!(arena.active.as_ref().unwrap().frame, 1);
    arena.advance(39.0).unwrap();
    assert_eq!(arena.active.as_ref().unwrap().frame, 2);
    arena.advance(97.5).unwrap();
    assert_eq!(arena.active.as_ref().unwrap().frame, 3);
}

trait EventPath {
    fn path(&self) -> &str;
}

impl EventPath for dnf_sim::ControlEvent {
    fn path(&self) -> &str {
        self.fields["path"].as_str().unwrap_or_default()
    }
}
