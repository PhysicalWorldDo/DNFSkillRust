use dnf_sim::control::ControlArena;
use dnf_skills::TripleSlashScript;

fn run_triple_slash(variant: u32, inputs: &[(f64, &str, bool)]) -> ControlArena {
    let mut arena = TripleSlashScript::create_arena(2, 51, variant, 148.5).unwrap();
    for &(at, key, down) in inputs {
        let wait: f64 = (at - arena.now_ms - arena.pending_ms).max(0.0);
        arena.advance(wait).unwrap();
        arena.input(key, down);
    }
    let remaining: f64 = (7000.0 - arena.now_ms - arena.pending_ms).max(0.0);
    arena.advance(remaining).unwrap();
    arena
}

#[test]
fn triple_slash_tap_matches_the_legacy_first_stage_timeline() {
    let arena = run_triple_slash(0, &[(0.0, "A", true), (39.0, "A", false)]);
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 848.0);
    assert_eq!(arena.actor.mp, 9_910);
    assert_eq!(arena.targets[0].hp, 4_736_410_110);
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].skill, 8);
    assert_eq!(arena.casts[0].end_ms, Some(463.125));
    assert_eq!(arena.casts[0].reason.as_deref(), Some("complete"));

    let motion = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "motion")
        .unwrap();
    assert_eq!(
        motion.fields["path"],
        "character/swordman/animation/tripleslash1.ani"
    );
    assert_eq!(motion.fields["slot"], 23);
    assert_eq!(motion.fields["rate"], 1.485);

    let frames: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "frame")
        .map(|event| (event.time_ms, event.frame.unwrap()))
        .collect();
    assert_eq!(
        frames,
        vec![(0.0, 0), (48.75, 1), (170.625, 2), (214.5, 3), (263.25, 4),]
    );
    let accept: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "accept")
        .collect();
    assert_eq!(accept.len(), 1);
    assert_eq!(accept[0].time_ms, 48.75);
    assert_eq!(accept[0].fields["key"], "attack1");
    assert_eq!(accept[0].fields["slot"], 2);
    let write: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(write.len(), 1);
    assert_eq!(write[0].time_ms, 48.75);
    assert_eq!(write[0].fields["net"], 1);
    let pause = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "pause")
        .unwrap();
    assert_eq!(pause.time_ms, 48.75);
    assert_eq!(pause.fields["duration"], 70.0);
    let cost = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "cost")
        .unwrap();
    assert_eq!(cost.fields["mp"], 90);
    assert_eq!(cost.fields["cooldown"], 6000);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 463.125);
}

#[test]
fn triple_slash_variant1_auto_continues_all_five_stages() {
    let arena = run_triple_slash(1, &[(0.0, "A", true), (39.0, "A", false)]);
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 1371.0);
    assert_eq!(arena.actor.mp, 9_910);
    assert_eq!(arena.targets[0].hp, 4_736_410_110);
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(2023.125));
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
            (0.0, "character/swordman/animation/tripleslash1.ani"),
            (463.125, "character/swordman/animation/tripleslash2.ani"),
            (853.125, "character/swordman/animation/tripleslash3.ani"),
            (1243.125, "character/swordman/animation/tripleslash4.ani"),
            (1633.125, "character/swordman/animation/tripleslash5.ani"),
        ]
    );
    let installs: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "install")
        .map(|event| {
            (
                event.time_ms,
                event.fields["key"].as_str().unwrap(),
                event.fields["slot"].as_u64().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        installs,
        vec![
            (0.0, "attack1", 2),
            (463.125, "attack1", 3),
            (853.125, "attack1", 4),
            (1243.125, "attack1", 5),
            (1633.125, "attack2", 6),
        ]
    );
    let hits: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "accept" || event.kind == "write")
        .collect();
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|event| event.time_ms == 48.75));
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 2023.125);
    assert_eq!(arena.casts[0].end_ms, Some(2023.125));
}

#[test]
fn triple_slash_extra_a_presses_continue_one_cut_each() {
    let arena = run_triple_slash(
        0,
        &[
            (0.0, "A", true),
            (39.0, "A", false),
            (200.0, "A", true),
            (230.0, "A", false),
            (420.0, "A", true),
            (460.0, "A", false),
        ],
    );
    assert_eq!(arena.actor.x, 1318.0);
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(1243.125));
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
            (0.0, "character/swordman/animation/tripleslash1.ani"),
            (463.125, "character/swordman/animation/tripleslash2.ani"),
            (853.125, "character/swordman/animation/tripleslash3.ani"),
        ]
    );
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 1243.125);
    assert_eq!(arena.targets[0].hp, 4_736_410_110);
}

#[test]
fn triple_slash_uses_only_its_first_stage_on_a_tap() {
    assert!(TripleSlashScript::for_branch(2, 51, 148.5).is_some());
    let mut arena = TripleSlashScript::create_arena(2, 51, 0, 148.5).unwrap();
    arena.input("A", true);
    let track = arena.active.as_ref().unwrap();
    assert_eq!(track.clock.frames.len(), 5);
    assert!(track.clock.frames[0].attack_boxes.is_empty());
    assert_eq!(track.clock.frames[1].attack_boxes.len(), 1);
    assert_eq!(track.clock.frames[2].attack_boxes.len(), 1);
    assert_eq!(track.clock.frames[3].attack_boxes.len(), 1);
    assert!(track.clock.frames[4].attack_boxes.is_empty());
    assert!(TripleSlashScript::for_branch(1, 51, 148.5).is_none());
    assert!(TripleSlashScript::for_branch(2, 71, 148.5).is_none());
}
