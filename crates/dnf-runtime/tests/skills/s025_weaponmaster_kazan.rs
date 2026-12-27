use dnf_runtime::{Scenario, Session};
use dnf_sim::{rule::Rules, world::EventKind};
use dnf_skills::registry::REGISTRY;
use serde_json::json;

fn scene(dir: i32, empty: bool) -> Scenario {
    let mut s = Scenario::new("0:1:25".parse().unwrap(), 0).unwrap();
    s.options["dir"] = dir.into();
    s.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock"}])
    };
    s
}

fn strength(s: &Session) -> f32 {
    let w = s.world();
    REGISTRY.damage_stats(w, w.selection()).strength
}

#[test]
fn khazan_keeps_one_circle_and_three_independent_loops_until_the_fade_ends() {
    let media = crate::media();
    let mut s = Session::new(media, scene(1, false)).unwrap();
    s.play_to(220.);
    assert_eq!(strength(&s), 5130.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    s.play_to(410.);
    let circle = &s.world().objects()[0].track;
    let origin = circle.origin;
    let start = circle.start;
    // 7142 registrations span 269.751–274.509 ms at this casting speed.
    assert!((269.0..=275.0).contains(&start));
    assert_eq!(circle.object, Some(20011));
    assert_eq!(circle.stage.motion, "newsummoncirclekhazanstart_00");
    let start_duration = circle.motion.clock.duration_ms;
    assert_eq!(circle.scale, 250. / 350.);
    assert_eq!(s.world().effects().len(), 4);
    let body = &s.world().effects()[3];
    assert_eq!(body.track.stage.motion, "newsummonghostkhazanbodystart_00");
    assert_eq!(body.track.motion.clock.duration_ms, 270.);
    assert_eq!(body.depth, -1);
    assert_eq!(s.world().buffs()["khazan"].origin.cast, origin.cast);
    // 7142: the two A layers loop every 960 ms, B every 3120 ms.
    // Returning to idle or reaching the end of any one clip must not erase them.
    s.play_to(570.);
    assert_eq!(
        s.world().effects()[3].track.stage.motion,
        "newsummonghostkhazanbodyloop_00"
    );
    for at in [1000., 4100., 12000.] {
        s.play_to(at);
        let w = s.world();
        assert!(w.active().is_none() && w.has("khazan"));
        assert_eq!(w.objects().len(), 1);
        let circle = &w.objects()[0].track;
        assert_eq!(circle.origin.entity, origin.entity);
        assert_eq!(circle.stage.motion, "newsummoncirclekhazanloop_00");
        assert_eq!(
            circle.elapsed,
            (w.now() - start - start_duration) % circle.motion.clock.duration_ms
        );
        assert_eq!(w.effects().len(), 4);
        let body = &w.effects()[3];
        assert_eq!(body.track.stage.motion, "newsummonghostkhazanbodyloop_00");
        assert_eq!(body.track.motion.clock.duration_ms, 1080.);
        assert_eq!(body.track.elapsed, (w.now() - body.track.start) % 1080.);
        assert_eq!(body.depth, -1);
        for (layer, (name, period, depth)) in
            w.effects()
                .iter()
                .zip([("afront", 960., 1), ("b", 3120., 1), ("aback", 960., -1)])
        {
            let t = &layer.track;
            assert_eq!((t.origin.cast, layer.depth), (origin.cast, depth));
            assert!(
                t.motion
                    .clock
                    .path
                    .ends_with(&format!("khazanbodyeffect{name}_00.ani"))
            );
            assert_eq!(t.motion.clock.duration_ms, period);
            assert_eq!(t.elapsed, (w.now() - start) % period);
            assert_eq!(t.draw_alpha, 255);
        }
    }
    // Reusing the same entity, the circle changes from Start to Loop.
    // The first state-3 sample is at 932.567–938.919 ms in the first casts.
    let first_loop = s
        .events()
        .iter()
        .filter(|e| e.entity == origin.entity && matches!(e.kind, EventKind::Frame { frame: 0 }))
        .nth(1)
        .unwrap()
        .time;
    for native in [932.567, 938.919] {
        assert!(
            (first_loop - native).abs() <= s.world().base_step(),
            "loop={first_loop}"
        );
    }
    // The timed status and the 500 ms visual tail have different lifetimes.
    s.play_to(start + 12250.);
    let w = s.world();
    assert!(!w.has("khazan"));
    let alpha = w.objects()[0].track.draw_alpha;
    assert!((125..=138).contains(&alpha));
    assert_eq!(w.effects().len(), 4);
    assert_eq!(
        w.effects()[3].track.stage.motion,
        "newsummonghostkhazanbodyend_00"
    );
    assert!(w.effects().iter().all(|fx| fx.track.draw_alpha == alpha));
    s.play_to(start + 12530.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
    let r = s.report();
    assert_eq!(r.objects, [(start, 20011)]);
    assert_eq!(r.removals.len(), 1);
    let end = r.removals[0].0;
    assert!((12500.0..12519.5).contains(&(end - start)));
    assert_eq!(r.releases.len(), 6);
    assert!(r.releases[0].1.ends_with("khazanbodystart_00.ani"));
    assert_eq!(r.releases[0].0, r.effects[4].0);
    assert!(r.releases[1].1.ends_with("khazanbodyloop_00.ani"));
    assert_eq!(r.releases[1].0, r.effects[5].0);
    assert!((12000.0..12019.5).contains(&(r.effects[5].0 - start)));
    assert!(r.releases[2..].iter().all(|(t, _)| *t == end));
    assert_eq!(
        r.voices.iter().map(|v| v.1.as_str()).collect::<Vec<_>>(),
        ["GHOST_KAJAN", "SM_GHOST_KAZHAN"]
    );
    assert!(r.hits.is_empty() && r.contacts.is_empty());
    assert!(r.missing.is_empty() && r.refused.is_empty());
}

#[test]
fn khazan_does_not_need_a_target_or_follow_the_caster() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (1, true), (-1, false)] {
        let mut s = Session::new(media.clone(), scene(dir, empty)).unwrap();
        s.play_to(1200.);
        assert!(s.input("right", true));
        s.advance(400.);
        s.input("right", false);
        let w = s.world();
        assert!(w.actor().pose.x > 613.);
        assert_eq!(w.objects().len(), 1);
        assert_eq!(w.effects().len(), 4);
        let p = w.objects()[0].track.pose;
        assert_eq!((p.x, p.y, p.z), (613. + 122. * f64::from(dir), 255., 0.));
        assert!(
            w.effects()
                .iter()
                .all(|fx| fx.track.pose.x == p.x && fx.track.pose.y == p.y)
        );
        assert!(s.report().hits.is_empty());
        s.reset();
        let w = s.world();
        assert!(!w.has("khazan") && w.objects().is_empty() && w.effects().is_empty());
        assert_eq!(w.cooldown(25), 0.);
    }
}

#[test]
fn khazan_rejects_low_mp_and_cooldown_without_spawning_or_replacing_layers() {
    let media = crate::media();
    let mut spec = scene(1, true);
    spec.inputs.clear();
    spec.options["mp"] = 193.into();
    let mut s = Session::new(media.clone(), spec.clone()).unwrap();
    assert!(!s.press_skill(spec.key, 0));
    s.advance(1200.);
    let r = s.report();
    assert_eq!(r.refused, [(0., "mp".into())]);
    assert!(r.objects.is_empty() && r.costs.is_empty() && r.effects.is_empty());
    assert_eq!(s.world().cooldown(25), 0.);

    spec.options["mp"] = 388.into();
    let mut s = Session::new(media, spec.clone()).unwrap();
    assert!(s.press_skill(spec.key, 0));
    s.input("A", false);
    s.advance(1500.);
    let first = s.world().objects()[0].track.origin;
    assert!(!s.press_skill(spec.key, 0));
    assert_eq!(s.report().refused[0].1, "cooldown");
    assert_eq!(s.world().objects()[0].track.origin.entity, first.entity);
    assert_eq!(s.report().costs, [(0., 194, 0, Some(5400.))]);
    let r = s.report();
    assert_eq!(r.effects.len(), 5);
    assert_eq!(r.releases.len(), 1);
    assert!(r.releases[0].1.ends_with("khazanbodystart_00.ani"));
}

#[test]
fn khazan_recast_replaces_the_old_circle_and_restarts_only_its_own_layers() {
    let media = crate::media();
    for (at, native_loop) in [(6799.320, 940.364), (6714.126, 938.375)] {
        let spec = scene(1, false);
        let mut s = Session::new(media.clone(), spec.clone()).unwrap();
        s.play_to(at);
        let old = s.world().objects()[0].track.origin;
        assert!(s.press_skill(spec.key, 0));
        s.input("A", false);
        s.advance(200.);
        assert_eq!(s.world().objects()[0].track.origin.entity, old.entity);
        s.advance(200.);
        let w = s.world();
        assert_eq!(w.objects().len(), 1);
        let circle = &w.objects()[0].track;
        assert_ne!(circle.origin.entity, old.entity);
        assert_ne!(circle.origin.cast, old.cast);
        assert_eq!(circle.stage.motion, "newsummoncirclekhazanstart_00");
        assert_eq!(w.buffs()["khazan"].origin.cast, circle.origin.cast);
        assert_eq!(strength(&s), 5261.);
        assert_eq!(w.actor().stats.strength, 5130.);
        assert_eq!(w.effects().len(), 5);
        assert_eq!(
            w.effects()[3].track.stage.motion,
            "newsummonghostkhazanbodyend_00"
        );
        assert_eq!(
            w.effects()[4].track.stage.motion,
            "newsummonghostkhazanbodystart_00"
        );
        assert!(
            w.effects()
                .iter()
                .all(|fx| fx.track.origin.cast == circle.origin.cast)
        );
        let r = s.report();
        assert_eq!(
            (r.objects.len(), r.effects.len(), r.releases.len()),
            (2, 10, 5)
        );
        assert!(r.releases[1..].iter().all(|e| e.0 == circle.start));
        let replacement = circle.origin.entity;
        s.advance(6100.);
        let second_loop = s
            .events()
            .iter()
            .filter(|e| e.entity == replacement && matches!(e.kind, EventKind::Frame { frame: 0 }))
            .nth(1)
            .unwrap()
            .time;
        assert!(
            (second_loop - at - native_loop).abs() <= s.world().base_step(),
            "loop={second_loop}"
        );
        assert!(s.world().has("khazan"));
        assert_eq!(s.world().effects().len(), 4);
        assert_eq!(
            s.world().effects()[3].track.stage.motion,
            "newsummonghostkhazanbodyloop_00"
        );
        s.advance(6500.);
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert_eq!(s.report().releases.len(), 12);
    }
}

#[test]
fn khazan_replacement_leaves_only_a_visual_exit_at_the_previous_position() {
    let media = crate::media();
    let spec = scene(1, true);
    let mut s = Session::new(media, spec.clone()).unwrap();
    s.play_to(6000.);
    let old = s.world().objects()[0].track.pose;
    s.input("left", true);
    s.advance(400.);
    s.input("left", false);
    assert!(s.press_skill(spec.key, 0));
    s.input("A", false);
    s.advance(400.);
    let w = s.world();
    assert_eq!(w.objects().len(), 1);
    let new = w.objects()[0].track.pose;
    assert!(new.x < old.x && new.dir != old.dir);
    let tail = w
        .effects()
        .iter()
        .find(|d| d.track.stage.motion == "newsummonghostkhazanbodyend_00")
        .unwrap();
    assert_eq!((tail.track.pose.x, tail.track.pose.dir), (old.x, old.dir));
    assert_eq!(tail.depth, -1);
    assert_eq!(strength(&s), 5261.);
    s.advance(850.);
    assert!(
        s.world()
            .effects()
            .iter()
            .all(|fx| fx.track.pose.x == new.x)
    );
    assert!(s.report().hits.is_empty() && s.report().contacts.is_empty());
}

#[test]
fn khazan_fade_is_scoped_to_the_cast_and_group_even_for_identical_clips() {
    use dnf_sim::{
        rule::{Command, Effect, Plan, Request, Rules},
        world::{Settings, World},
    };
    // Synthetic isolation check. Only the real Session tests above verify the cast.
    struct Layers;
    impl Rules for Layers {
        fn prepare(&self, _: &World, _: Request) -> Result<Plan, &'static str> {
            unreachable!()
        }
        fn init(&self, w: &World) -> Vec<Command> {
            let draw = |group| {
                let mut e = Effect::new("newsummonghostkhazanbodyeffectafront_00");
                e.group = group;
                Command::Effect(e)
            };
            let r = w.selection();
            vec![
                Command::Instant(r, vec![draw(Some(25))]),
                Command::Instant(
                    r,
                    vec![
                        draw(Some(25)),
                        draw(Some(26)),
                        draw(None),
                        Command::LayerAlpha(25, 127),
                    ],
                ),
            ]
        }
    }
    let media = crate::media();
    let s = Session::new(media.clone(), scene(1, true)).unwrap();
    let w = World::new(
        media,
        &Layers,
        Settings {
            selection: s.world().selection(),
            actor: Default::default(),
            targets: vec![],
            step_ms: 19.5,
            update_steps: vec![],
            seed: 0,
            critical_chance: 0.,
            initial: Default::default(),
        },
    );
    assert_eq!(
        w.effects()
            .iter()
            .map(|fx| fx.track.draw_alpha)
            .collect::<Vec<_>>(),
        [255, 127, 255, 255]
    );
}

#[test]
fn khazan_changes_ghost_slash_strength_without_taking_its_hit() {
    let media = crate::media();
    let slash = "0:1:5".parse().unwrap();
    // Real 7142 input offsets. A lock target loses zero HP at both strengths.
    // A second, deterministic training run exposes the strength term in Write.
    for (at, expected_strength) in [
        (0., 5130.),
        (1530.337, 5261.),
        (1503.192, 5261.),
        (13237.186, 5130.),
        (13291.679, 5130.),
    ] {
        for locked in [true, false] {
            let mut spec = scene(1, false);
            if at == 0. {
                spec.inputs.clear();
            }
            if !locked {
                spec.options["targets"][0]["mode"] = "bag".into();
                spec.options["stats"] = json!({"targetFactor":1,"finalFactor":1,"variation":0});
            }
            let mut s = Session::new(media.clone(), spec).unwrap();
            s.play_to(at);
            assert!(s.press_skill(slash, 0));
            s.input("A", false);
            s.advance(1000.);
            let r = s.report();
            assert!(r.missing.is_empty() && r.refused.is_empty());
            assert_eq!((r.contacts.len(), r.hits.len()), (1, 1));
            let mut writes = s
                .events()
                .iter()
                .filter(|e| matches!(e.kind, EventKind::Write { .. }));
            let event = writes.next().unwrap();
            assert!(writes.next().is_none());
            assert_eq!((event.skill, event.entity), (slash, 0));
            let EventKind::Write {
                target,
                key,
                net,
                damage_input: Some(input),
                ..
            } = &event.kind
            else {
                panic!("missing Ghost Slash settlement")
            };
            assert_eq!((target.as_str(), key.as_str()), ("1", "attack"));
            assert_eq!(input.attack, 47824);
            let mut expected = s.world().actor().stats;
            assert_eq!(expected.strength, 5130.);
            expected.strength = expected_strength;
            let amount = if locked {
                0
            } else {
                expected.resolve(*input, 0, false)
            };
            assert_eq!(*net, amount, "at={at}ms attack={}", input.attack);
        }
    }
}

#[test]
fn khazan_uses_the_cast_level_and_casters_position_only_on_weapon_master() {
    let media = crate::media();
    // Training counterexamples: 7142 supplied rank 10 at a fixed position.
    for (level, gain) in [(1, 31.), (10, 131.)] {
        let mut spec = scene(1, false);
        spec.options["level"] = level.into();
        let mut s = Session::new(media.clone(), spec).unwrap();
        s.play_to(1500.);
        assert_eq!(strength(&s), 5130. + gain);
        s.input("left", true);
        s.advance(1000.);
        s.input("left", false);
        assert!(s.world().has("khazan"));
        assert_eq!(strength(&s), 5130.);
        s.input("right", true);
        s.advance(1000.);
        s.input("right", false);
        assert_eq!(strength(&s), 5130. + gain);
        assert_eq!(s.world().actor().stats.strength, 5130.);
        s.reset();
        assert_eq!(strength(&s), 5130.);
    }
    // These are the other two registered casts sharing the circle code.
    for key in ["0:3:25", "0:4:25"] {
        let spec = Scenario::new(key.parse().unwrap(), 0).unwrap();
        let mut s = Session::new(media.clone(), spec).unwrap();
        let base = s.world().actor().stats.strength;
        s.play_to(1500.);
        assert!(s.world().has("khazan"), "{key}");
        assert_eq!(strength(&s), base, "{key}");
    }
}
