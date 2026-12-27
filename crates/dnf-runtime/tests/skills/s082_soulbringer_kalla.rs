//! 7142, level 37. One action 51, then idle inputs with new A/B back layers.
//! The 39 ms releases, resource checks, movement and flame interactions are
//! practice controls. The recordings do not expose the native cost or switch bit.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::{EventKind, Track};
use serde_json::json;

const KALLA: SkillKey = SkillKey::new(0, 2, 82);
const TOMB: SkillKey = SkillKey::new(0, 2, 44);
const A: &str = "/kallanewbuffloopa_back_00.ani";
const B: &str = "/kallanewbuffloopb_back_00.ani";

fn scene(dir: i32, empty: bool, taps: &[f64]) -> Scenario {
    let mut sc = Scenario::new(KALLA, 0).unwrap();
    sc.options["level"] = 37.into();
    sc.options["speed"] = json!(148.5);
    sc.options["dir"] = dir.into();
    sc.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock"}])
    };
    // The catalog demo also presses X. Keep only the delivered 82 requests.
    sc.inputs = taps
        .iter()
        .flat_map(|&t| [Input::new(t, "A", true), Input::new(t + 39., "A", false)])
        .collect();
    sc
}

fn session(sc: Scenario) -> Session {
    Session::new(crate::media(), sc).unwrap()
}

fn back<'a>(s: &'a Session, expected: &str) -> &'a Track {
    let w = s.world();
    let mut layers = w
        .effects()
        .iter()
        .filter(|e| e.track.motion.clock.path.contains("/kallanewbuffloop"));
    let fx = layers.next().expect("missing Kalla loop");
    assert!(layers.next().is_none(), "overlapping Kalla layers");
    let t = &fx.track;
    assert_eq!(t.request().key, KALLA);
    assert!(t.motion.clock.path.ends_with(expected));
    assert_eq!((t.pose, fx.depth, t.rate), (w.actor().pose, -1, 1.));
    assert!(t.motion.clock.looped);
    assert_eq!(t.motion.clock.duration_ms, 1920.);
    assert!(w.has("kalla"));
    t
}

fn check_wraps(s: &mut Session, layer: &str, turns: u32) {
    let t = back(s, layer);
    let (entity, start) = (t.origin.entity, t.start);
    for turn in 1..=turns {
        // At the next update after 31 -> 0 the same entity must be drawing again.
        let at = start + 1920. * f64::from(turn);
        s.play_to(at - 39.);
        assert_eq!(back(s, layer).frame, 31);
        s.play_to(at + 19.5);
        let t = back(s, layer);
        assert_eq!((t.origin.entity, t.frame), (entity, 0));
    }
}

#[test]
fn first_cast_returns_to_idle_and_only_the_actor_back_layer_wraps() {
    for (dir, empty) in [(-1, false), (1, true), (1, false)] {
        let mut s = session(scene(dir, empty, &[0.]));
        assert!(!s.world().has("kalla"));
        assert_eq!(s.world().actor().pose.dir, dir);
        if empty {
            assert!(s.world().targets().is_empty());
        } else {
            assert_eq!(s.world().targets()[0].pose.x, 713.);
        }
        s.play_to(200.);
        let start = s.world().active().unwrap();
        assert_eq!(start.stage.motion, "357");
        assert!(start.marker(3, "CreateKallaEffect").is_some());
        assert!(!s.world().has("kalla"));
        s.play_to(400.);
        let tail = s.world().active().unwrap();
        assert_eq!(tail.stage.motion, "358");
        assert!(tail.marker(0, "AppendKalla").is_some());
        let a = back(&s, A);
        assert_eq!(a.start, s.world().buffs()["kalla"].start);
        assert_eq!(a.origin.cast, tail.origin.cast);
        s.play_to(1200.);
        assert!(s.world().active().is_none());
        assert_eq!(s.world().effects().len(), 1);
        let r = s.report();
        assert_eq!(r.begin, [(0., 82)]);
        assert_eq!(r.end.len(), 1);
        assert_eq!(r.end[0].2, "complete");
        // The twelve observed state transitions, allowing one simulation update.
        let step = s.world().base_step();
        assert!((643.557 - step..=648.902 + step).contains(&r.end[0].0));
        assert_eq!(r.motions.len(), 2);
        assert_eq!(r.effects.len(), 3);
        assert!(r.effects[0].1.ends_with("/kallanewcaststarteffect_00.ani"));
        assert!(r.effects[1].1.ends_with("/kallanewcastendeffect_00.ani"));
        assert!(r.effects[2].1.ends_with(A));
        assert!((45.050 - step..=49.643 + step).contains(&r.effects[0].0));
        assert!((339.880 - step..=345.485 + step).contains(&r.effects[2].0));
        assert_eq!(r.releases.len(), 2);
        assert_eq!(r.releases[0].1, r.effects[0].1);
        assert_eq!(r.releases[1].1, r.effects[1].1);
        assert!(r.releases[0].0 < r.end[0].0 && r.end[0].0 < r.releases[1].0);
        check_wraps(&mut s, A, if dir == 1 && !empty { 2 } else { 1 });
        let after = s.report();
        assert_eq!(after.releases, r.releases);
        assert_eq!(after.effects, r.effects);
        assert!(after.contacts.is_empty() && after.hits.is_empty() && after.objects.is_empty());
        assert!(after.refused.is_empty() && after.missing.is_empty());
    }
}

fn swaps(dir: i32, taps: &[f64]) {
    let mut s = session(scene(dir, false, taps));
    s.play_to(1200.);
    let first = s.report();
    let source = s.world().buffs()["kalla"].origin.cast;
    let ready = s.world().ready_at(82);
    let mut old = back(&s, A).origin.entity;
    for (i, &at) in taps[1..].iter().enumerate() {
        let expected = [B, A][i];
        s.play_to(at + 39.);
        let r = s.report();
        assert!(r.refused.is_empty(), "{dir} {taps:?} {:?}", r.refused);
        assert!(s.world().active().is_none());
        assert_eq!(r.begin, first.begin);
        assert_eq!(r.end, first.end);
        assert_eq!(r.motions, first.motions);
        assert_eq!(r.voices, first.voices);
        assert_eq!(r.costs, first.costs);
        assert_eq!(r.actor, first.actor);
        assert_eq!(s.world().ready_at(82), ready);
        assert_eq!(s.world().buffs()["kalla"].origin.cast, source);
        assert_eq!(r.effects.len(), first.effects.len() + i + 1);
        assert_eq!(r.releases.len(), first.releases.len() + i + 1);
        let layer = back(&s, expected);
        assert_ne!(layer.origin.entity, old);
        assert!((layer.start - at).abs() <= s.world().base_step());
        assert!(s.events().iter().any(|e| e.entity == old
            && e.skill == KALLA
            && (e.time - at).abs() <= s.world().base_step()
            && matches!(e.kind, EventKind::FxRelease { .. })));
        old = layer.origin.entity;
        assert!(r.missing.is_empty() && r.hits.is_empty() && r.contacts.is_empty());
        assert!(r.objects.is_empty() && r.summons.is_empty());
    }
    if taps[1] > 5000. {
        check_wraps(&mut s, B, 2);
    } else if taps.len() == 3 {
        check_wraps(&mut s, A, 1);
    }
}

#[test]
fn short_idle_press_draws_b_on_either_facing() {
    for (dir, at) in [(1, 1503.793), (1, 1475.798), (-1, 1500.491), (-1, 1486.315)] {
        swaps(dir, &[0., at]);
    }
}

#[test]
fn long_idle_press_also_draws_b_without_another_summon() {
    for at in [5591.386, 5609.399] {
        swaps(1, &[0., at]);
    }
}

#[test]
fn third_delivered_press_restores_a_from_b_on_the_same_clock() {
    swaps(1, &[0., 1516.553, 3096.042]);
    swaps(1, &[0., 1483.879, 3064.964]);
}

// Manual practice controls below. The flag controls later flame applications
// in the model. Its value is not available from the native drawing trace.
fn tap(s: &mut Session, key: SkillKey) {
    assert!(s.press_skill(key, 0), "{:?}", s.report().refused);
    assert!(s.input("A", false));
}

#[test]
fn manual_swaps_follow_the_actor_and_reset_restores_the_first_press() {
    let mut s = session(scene(1, true, &[]));
    tap(&mut s, KALLA);
    s.advance(1500.);
    for (key, dir, layer) in [("left", -1, A), ("right", 1, B)] {
        let entity = back(&s, layer).origin.entity;
        let previous = s.world().actor().pose.x;
        assert!(s.input(key, true));
        s.advance(156.);
        assert!(s.input(key, false));
        s.advance(39.);
        let t = back(&s, layer);
        assert_eq!((t.origin.entity, t.pose.dir), (entity, dir));
        assert_ne!(t.pose.x, previous);
        tap(&mut s, KALLA);
        assert_eq!(s.world().flag("flameDisabled"), layer == A);
        s.advance(1500.);
    }
    back(&s, A);
    assert_eq!(s.report().begin, [(0., 82)]);
    tap(&mut s, KALLA);
    back(&s, B);
    s.reset();
    assert!(s.world().effects().is_empty() && s.world().objects().is_empty());
    assert!(!s.world().has("kalla") && !s.world().flag("flameDisabled"));
    assert!(s.world().has("keiga") && s.world().ready_at(82).is_none());
    tap(&mut s, KALLA);
    assert_eq!(s.world().active().unwrap().stage.motion, "357");
}

#[test]
fn unlearned_or_unaffordable_first_cast_cannot_create_a_switch() {
    for field in ["level", "mp", "cubes"] {
        let mut sc = scene(1, false, &[0., 1500.]);
        sc.options[field] = 0.into();
        let mut s = session(sc);
        let before = s.report().actor;
        s.play_to(3000.);
        let r = s.report();
        assert_eq!(r.refused.len(), 2);
        assert!(r.refused.iter().all(|(_, reason)| reason == field));
        assert_eq!(r.actor, before);
        assert!(r.begin.is_empty() && r.costs.is_empty() && r.effects.is_empty());
        assert!(!s.world().has("kalla") && !s.world().flag("flameDisabled"));
        assert!(s.world().ready_at(82).is_none());
    }
}

#[test]
fn the_cast_tail_is_not_an_idle_switch_window() {
    let mut s = session(scene(1, true, &[0.]));
    s.play_to(450.);
    let entity = back(&s, A).origin.entity;
    assert!(!s.press_skill(KALLA, 0));
    assert_eq!(s.report().refused[0].1, "busy");
    assert_eq!(back(&s, A).origin.entity, entity);
    assert!(!s.world().flag("flameDisabled"));
    s.advance(800.);
    assert!(s.world().active().is_none());
    assert_eq!(s.report().end[0].2, "complete");
}

fn attached_flames(s: &Session) -> Vec<u64> {
    s.world()
        .objects()
        .iter()
        .filter(|o| {
            o.track.request().key == KALLA
                && o.track.object == Some(109137648)
                && o.anchor == Some(0)
        })
        .map(|o| o.track.origin.entity)
        .collect()
}

#[test]
fn replacing_the_actor_loop_keeps_existing_target_flames_and_their_ticks() {
    let mut s = session(scene(1, false, &[]));
    tap(&mut s, KALLA);
    s.advance(1500.);
    tap(&mut s, TOMB);
    s.advance(1600.);
    assert!(s.world().active().is_none());
    let flames = attached_flames(&s);
    assert!(!flames.is_empty());
    let keiga = s.world().buffs()["keiga"].origin.cast;
    let at = s.world().now();
    tap(&mut s, KALLA);
    back(&s, B);
    assert!(s.world().flag("flameDisabled"));
    assert_eq!(attached_flames(&s), flames);
    assert_eq!(s.world().buffs()["keiga"].origin.cast, keiga);
    s.advance(1200.);
    assert!(s.events().iter().any(|e| e.time > at
        && e.skill == KALLA
        && matches!(&e.kind, EventKind::Write { key, .. } if key == "flame")));
    assert_eq!(s.report().begin.len(), 2);
    assert!(s.report().missing.is_empty());
}
