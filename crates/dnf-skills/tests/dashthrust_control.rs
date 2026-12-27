use dnf_sim::control::ControlArena;
use dnf_skills::DashThrustScript;

fn run_dash_thrust(variant: u32) -> ControlArena {
    let mut arena = DashThrustScript::create_arena(2, 1, variant, 148.5).unwrap();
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
fn dash_thrust_variant1_matches_the_legacy_drill_timeline() {
    let arena = run_dash_thrust(1);
    assert_eq!((arena.now_ms, arena.pending_ms), (6981.0, 19.0));
    assert_eq!(arena.actor.x, 738.0);
    assert_eq!(arena.actor.mp, 9_992);
    assert_eq!(arena.targets[0].hp, 4_736_410_110);
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 1);
    assert_eq!(arena.casts[0].end_ms, Some(833.625));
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
            (0.0, "character/swordman/animation/dashattack.ani"),
            (
                497.25,
                "character/swordman/animation/dashattackmultihit.ani"
            ),
        ]
    );
    let installs: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "install")
        .collect();
    assert_eq!(installs.len(), 2);
    assert_eq!(installs[0].time_ms, 0.0);
    assert_eq!(
        installs[0].fields["slot"],
        "character/swordman/attackinfo/dashattack.atk"
    );
    assert_eq!(
        installs[0].fields["path"],
        "character/swordman/attackinfo/dashattack.atk"
    );
    assert_eq!(installs[1].time_ms, 497.25);
    assert_eq!(installs[1].fields["slot"], 13);
    assert_eq!(
        installs[1].fields["path"],
        "character/swordman/attackinfo/dashattackmultihit.atk"
    );
    let writes: Vec<_> = arena
        .events
        .events()
        .iter()
        .filter(|event| event.kind == "write")
        .collect();
    assert_eq!(writes.len(), 1);
    assert_eq!(writes[0].time_ms, 121.875);
    assert_eq!(writes[0].fields["key"], "attack1");
    assert_eq!(writes[0].fields["net"], 1);
    let pause = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "pause")
        .unwrap();
    assert_eq!(pause.time_ms, 121.875);
    assert_eq!(pause.fields["duration"], 70.0);
    let end = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "end")
        .unwrap();
    assert_eq!(end.time_ms, 833.625);
}

#[test]
fn dash_thrust_manual_variant_is_explicitly_rejected() {
    let arena = DashThrustScript::create_arena(2, 1, 0, 148.5).unwrap();
    let mut arena = arena;
    arena.input("A", true);
    assert!(arena.active.is_none());
    assert_eq!(arena.casts.len(), 0);
    let reject = arena
        .events
        .events()
        .iter()
        .find(|event| event.kind == "rejectCast")
        .unwrap();
    assert_eq!(reject.fields["reason"], "dashOnly");
}
