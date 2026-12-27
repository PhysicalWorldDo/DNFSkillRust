use dnf_core::SkillKey;
use dnf_sim::{Clip, ClipFrame, Pose, media::*, rule::*, world::*};
use std::sync::Arc;

struct TestRoom;
impl Library for TestRoom {
    fn motion(&self, _: SkillKey, name: &str, _: f64) -> Option<Motion> {
        let mut clock = Clip::new(
            name,
            vec![ClipFrame {
                frame: 0,
                start_ms: 0.,
                end_ms: 100.,
                attack_boxes: vec![],
                has_screen_events: false,
            }],
            false,
        )?;
        if name == "continuation" {
            clock.frames[0].end_ms = 35.;
            clock.frames.push(ClipFrame {
                frame: 1,
                start_ms: 35.,
                end_ms: 100.,
                attack_boxes: vec![],
                has_screen_events: false,
            });
        }
        Some(Motion {
            clock,
            cues: vec![],
            markers: vec![],
        })
    }
    fn table(&self, _: SkillKey, _: &str) -> Option<AttackTable> {
        None
    }
    fn object_motion(&self, _: u32, _: usize) -> Option<&str> {
        Some("projectile")
    }
    fn object_attack(&self, _: u32, _: usize) -> Option<&str> {
        None
    }
    fn object_cue(&self, _: u32) -> Option<&str> {
        None
    }
    fn cue(&self, _: SkillKey, _: &str, _: usize) -> Option<&str> {
        None
    }
    fn sound(&self, _: &str, _: u32) -> Option<Sound<'_>> {
        None
    }
}
impl Rules for TestRoom {
    fn prepare(&self, _: &World, r: Request) -> Result<Plan, &'static str> {
        let mut stage = Stage::new("cast").ms(12.);
        if r.key.id == 1 {
            stage = stage.enter(Command::Buff("test", 70.)).enter(
                Spawn::new(7, "projectile")
                    .delay(30.)
                    .pulses(2, 35.)
                    .life(90.),
            );
        }
        let mut plan = Plan::new(r, "test", 1., vec![stage]);
        plan.cost.mp = 10;
        plan.cost.cooldown = 100.;
        Ok(plan)
    }
}

fn room() -> World {
    with_rules(&TestRoom)
}

fn with_rules(rules: &'static dyn Rules) -> World {
    let req = Request {
        key: SkillKey::new(9, 9, 1),
        variant: 0,
        level: 1,
        linked: false,
        finish: false,
    };
    let actor = Actor::default();
    let target = Target::new(
        "one".into(),
        Pose {
            x: 713.,
            ..actor.pose
        },
        10,
        "bag".into(),
    );
    World::new(
        Arc::new(TestRoom),
        rules,
        Settings {
            selection: req,
            actor,
            targets: vec![target],
            step_ms: 19.5,
            update_steps: vec![],
            seed: 23,
            critical_chance: 0.,
            initial: Default::default(),
        },
    )
}

#[test]
fn delegated_input_pays_once_and_runs_an_object_without_a_body_motion() {
    struct Device;
    impl Rules for Device {
        fn prepare(&self, w: &World, r: Request) -> Result<Plan, &'static str> {
            let mut plan = Plan::new(r, "device", 1., vec![]);
            plan.cost.mp = 77;
            plan.cost.cooldown = 300.;
            plan.autonomous.push(Command::Schedule(
                w.now() + 39.,
                vec![Spawn::new(7, "").life(78.).into()],
            ));
            Ok(plan)
        }
    }
    let mut w = with_rules(&Device);
    w.advance(19.5);
    let mp = w.actor().mp;
    assert!(w.input("A", true));
    assert!(w.active().is_none());
    assert_eq!(w.last_cast_start(1), Some(19.5));
    assert!(w.objects().is_empty());
    w.input("A", false);
    assert!(!w.input("A", true));
    assert_eq!(w.actor().mp, mp - 77);
    assert!(
        w.events()
            .iter()
            .all(|e| !matches!(e.kind, EventKind::Motion { .. }))
    );
    assert!(w.events().iter().any(|e| matches!(
        e.kind,
        EventKind::End {
            reason: "autonomous"
        }
    )));
    w.advance(58.5);
    assert_eq!(w.objects().len(), 1);
    w.advance(156.);
    assert!(w.objects().is_empty());
}

#[test]
fn observed_continuation_emits_only_the_selected_start_frame() {
    struct Continuation;
    impl Rules for Continuation {
        fn training_defaults(&self, _: SkillKey) -> bool {
            false
        }
        fn prepare(&self, _: &World, r: Request) -> Result<Plan, &'static str> {
            let mut stage = Stage::new("continuation");
            stage.start_frame = 1;
            Ok(Plan::new(r, "continuation", 1., vec![stage]))
        }
    }
    let mut w = with_rules(&Continuation);
    assert!(w.input("A", true));
    let frames: Vec<_> = w
        .events()
        .iter()
        .filter_map(|event| match event.kind {
            EventKind::Frame { frame } => Some(frame),
            _ => None,
        })
        .collect();
    assert_eq!(frames, [1]);
    assert_eq!(w.active().unwrap().elapsed, 35.);
}

#[test]
fn successful_begin_survives_event_drains_but_not_a_new_session() {
    let mut w = room();
    w.advance(39.);
    assert_eq!(w.last_cast_start(1), None);
    assert!(w.last_cast().is_none());
    assert!(w.input("A", true));
    assert_eq!(w.last_cast_start(1), Some(39.));
    let (req, start, outcome) = w.last_cast().unwrap();
    assert_eq!((req.key.id, start, outcome), (1, 39., None));
    w.take_events();
    w.input("A", false);
    w.advance(19.5);
    assert!(!w.input("A", true));
    assert_eq!(w.last_cast_start(1), Some(39.));
    assert_eq!(w.last_cast_start(2), None);
    assert_eq!(w.last_cast().unwrap().2, Some("complete"));
    w.input("A", false);
    assert!(w.input("resetCD", true));
    let next_start = w.now();
    assert!(w.input("A", true));
    assert!(w.input("cancel", true));
    w.take_events();
    let (req, start, outcome) = w.last_cast().unwrap();
    assert_eq!(
        (req.key.id, start, outcome),
        (1, next_start, Some("cancelled"))
    );
    assert!(room().last_cast().is_none());
    assert_eq!(room().last_cast_start(1), None);
}

#[test]
fn same_motion_effect_angles_belong_to_each_instance_across_frames() {
    struct Layers;
    impl Rules for Layers {
        fn prepare(&self, _: &World, r: Request) -> Result<Plan, &'static str> {
            let mut tilted = Effect::new("continuation").scale(0.6);
            tilted.angle_rad = 0.733038306;
            tilted.face = Some(-1);
            let stage = Stage::new("cast")
                .enter(Effect::new("continuation"))
                .enter(tilted);
            Ok(Plan::new(r, "layers", 1., vec![stage]))
        }
    }
    let mut w = with_rules(&Layers);
    assert!(w.input("A", true));
    for frame in [0, 1] {
        assert_eq!(w.active().unwrap().angle_rad, 0.);
        let [plain, tilted] = w.effects() else {
            panic!("expected two draws");
        };
        assert_eq!(plain.track.frame, frame);
        assert_eq!(tilted.track.frame, frame);
        assert_eq!(plain.track.angle_rad, 0.);
        assert_eq!(tilted.track.angle_rad, 0.733038306);
        assert_eq!(tilted.track.pose.dir, -1);
        assert_eq!(tilted.track.scale, 0.6);
        w.advance(39.);
    }
}

#[test]
fn same_path_draws_can_release_independently_of_each_other_and_the_action() {
    struct Layers;
    impl Rules for Layers {
        fn prepare(&self, _: &World, r: Request) -> Result<Plan, &'static str> {
            let mut stage = Stage::new("cast").ms(12.);
            for life in [39., 156.] {
                let mut draw = Effect::new("shared");
                draw.life = Some(life);
                draw.follow = true;
                draw.face = Some(-1);
                stage = stage.enter(draw);
            }
            Ok(Plan::new(r, "layers", 1., vec![stage]))
        }
    }
    let mut w = with_rules(&Layers);
    assert!(w.input("A", true));
    assert_eq!(w.effects().len(), 2);
    w.advance(39.);
    assert!(w.active().is_none());
    assert_eq!(w.effects().len(), 1);
    assert_eq!(w.effects()[0].track.pose.dir, -1);
    w.advance(78.);
    assert_eq!(w.effects().len(), 1);
    w.advance(39.);
    assert!(w.effects().is_empty());
    let releases: Vec<_> = w
        .events()
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::FxRelease { path } if path == "shared" => Some((e.time, e.entity)),
            _ => None,
        })
        .collect();
    assert_eq!(releases.len(), 2);
    assert_eq!((releases[0].0, releases[1].0), (39., 156.));
    assert_ne!(releases[0].1, releases[1].1);
}

#[test]
fn observed_object_needs_a_volume_and_contact_does_not_invent_damage() {
    struct Observed(bool);
    impl Rules for Observed {
        fn training_defaults(&self, _: SkillKey) -> bool {
            false
        }
        fn prepare(&self, _: &World, r: Request) -> Result<Plan, &'static str> {
            let mut spawn = Spawn::new(7, "projectile").pulses(2, 35.).life(90.);
            if self.0 {
                spawn = spawn.area([50., -25., 0., 100., 50., 80.]);
            }
            Ok(Plan::new(
                r,
                "probe",
                1.,
                vec![Stage::new("cast").ms(12.).enter(spawn)],
            ))
        }
    }
    for (rules, expected) in [(&Observed(false), 0), (&Observed(true), 2)] {
        let mut w = with_rules(rules);
        assert!(w.input("A", true));
        w.advance(160.);
        assert_eq!(
            w.events()
                .iter()
                .filter(|e| matches!(e.kind, EventKind::Accept { .. }))
                .count(),
            expected
        );
        assert!(
            !w.events()
                .iter()
                .any(|e| matches!(e.kind, EventKind::Write { .. }))
        );
        assert_eq!(w.targets()[0].hp, 10);
    }
}

#[test]
fn movement_clock_advances_until_the_pose_changes() {
    let mut w = room();
    w.advance(195.);
    w.input("right", true);
    w.advance(39.);
    let start = w.actor().pose_since;
    w.advance(195.);
    assert_eq!(w.actor().pose_since, start);
    w.input("down", true);
    w.advance(39.);
    assert_eq!(w.actor().pose_since, start);
    w.input("right", false);
    w.input("down", false);
    w.advance(39.);
    assert!(w.actor().pose_since > start);
    assert!(!w.actor().gait.moving());
}

#[test]
fn a_second_horizontal_tap_sprints_but_repeat_turn_and_long_gaps_walk() {
    let distance = |first: &str, second: &str, gap: f64, release: bool| {
        let mut w = room();
        w.input(first, true);
        w.advance(39.);
        if release {
            w.input(first, false);
        }
        w.advance(gap);
        w.input(second, true);
        let x = w.actor().pose.x;
        w.advance(195.);
        (w.actor().pose.x - x).abs()
    };
    let walk = 225. * 0.195;
    for (a, b) in [("right", "left"), ("left", "right")] {
        assert!((distance(a, a, 78., true) - walk * 1.6).abs() < 1e-6);
        assert!((distance(a, a, 78., false) - walk).abs() < 1e-6);
        assert!((distance(a, a, 390., true) - walk).abs() < 1e-6);
        assert!((distance(a, b, 78., true) - walk).abs() < 1e-6);
    }
}

#[test]
fn a_cast_ends_the_run_even_if_the_direction_is_held() {
    let mut w = room();
    w.input("right", true);
    w.input("right", false);
    w.input("right", true);
    w.advance(39.);
    assert!(w.input("A", true));
    assert!(!w.actor().gait.moving());
    w.advance(19.5);
    let x = w.actor().pose.x;
    w.advance(195.);
    assert!((w.actor().pose.x - x - 225. * 0.195).abs() < 1e-6);
}

#[test]
fn one_world_owns_object_pulses_buffs_and_payment_across_casts() {
    let mut w = room();
    assert!(w.input("A", true));
    w.advance(20.);
    assert!(w.active().is_none());
    assert!(w.has("test"));
    assert!(!w.input("A", true));
    assert_eq!(w.actor().mp, 9990);
    assert_eq!(w.objects().len(), 1);
    assert_eq!(w.targets()[0].hp, 10);
    let mut other = w.selection();
    other.key.id = 2;
    assert!(w.select(other));
    assert!(w.input("A", true));
    w.advance(50.);
    assert_eq!(w.actor().mp, 9980);
    assert_eq!(w.targets()[0].hp, 9);
    w.advance(150.);
    assert!(!w.has("test"));
    assert_eq!(w.targets()[0].hp, 8);
    assert!(w.objects().is_empty());
    let writes: Vec<_> = w
        .events()
        .iter()
        .filter(|e| matches!(e.kind, EventKind::Write { .. }))
        .map(|e| e.skill.id)
        .collect();
    assert_eq!(writes, [1, 1]);
}

#[test]
fn split_input_time_has_no_effect_on_event_order() {
    let play = |ms: &[f64]| {
        let mut w = room();
        w.input("A", true);
        for &v in ms {
            w.advance(v);
        }
        serde_json::to_string(w.events()).unwrap()
    };
    assert_eq!(play(&[250.]), play(&[1., 11., 35., 203.]));
}
