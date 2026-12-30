//! CN 7142 SideKnuckle. The two- and three-hit routes share one cooldown.
use dnf_catalog::SkillKey;
use dnf_runtime::{Input, Media, Scenario, Session};
use serde_json::json;
use std::sync::{Arc, LazyLock};

static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));
const SIDE: SkillKey = SkillKey::new(14, 5, 295);

fn cast(contact: bool, again: Option<f64>, forward: bool) -> Session {
    let mut scene = Scenario::new(SIDE, 0).unwrap();
    if !contact {
        scene.options["targets"] = json!([]);
    }
    if let Some(at) = again {
        scene
            .inputs
            .extend([Input::new(at, "A", true), Input::new(at + 44., "A", false)]);
    }
    if forward {
        scene.inputs.insert(0, Input::new(0., "right", true));
        scene.inputs.push(Input::new(194., "right", false));
    }
    Session::new(Arc::clone(&MEDIA), scene).unwrap()
}

#[test]
fn both_sweeps_hit_from_their_ani_boxes_and_share_the_observed_pause_budget() {
    let mut s = cast(true, None, false);
    for ms in [96., 196.] {
        s.play_to(ms);
        let t = s.world().active().unwrap();
        assert!(t.freeze > 0., "missing stop at {ms}");
        assert!(!dnf_sim::world::attack_bounds(t).is_empty());
    }
    s.play_to(550.);
    let r = s.report();
    assert_eq!(r.contacts.len(), 2);
    for (first, second, idle) in [
        (85.06, 181.25, 342.37), // BAG191
        (85.5, 180.9, 346.46),   // GOB202
        (91.5, 185.7, 350.74),   // ICE202
    ] {
        assert!((r.contacts[0].0 - first).abs() <= 10., "{:?}", r.contacts);
        assert!((r.contacts[1].0 - second).abs() <= 10., "{:?}", r.contacts);
        assert!((r.end[0].0 - idle).abs() <= 10., "{:?}", r.end);
    }
}

#[test]
fn air192_returns_without_either_hit_stop_and_only_exposes_the_attack_cels() {
    let mut s = cast(false, None, false);
    let mut frames = vec![];
    for tick in 1..=100 {
        s.play_to(4. * f64::from(tick));
        let Some(t) = s.world().active() else { break };
        assert_eq!(t.freeze, 0.);
        let pose = (t.index, t.frame);
        if !dnf_sim::world::attack_bounds(t).is_empty() && frames.last() != Some(&pose) {
            frames.push(pose);
        }
    }
    assert_eq!(frames, [(0, 2), (1, 0), (1, 1)]);
    let r = s.report();
    assert!(r.contacts.is_empty());
    assert!((r.end[0].0 - 278.91).abs() <= 10., "{:?}", r.end);
}

#[test]
fn uppercut_needs_a_new_press_in_the_drag_and_cuts_only_the_actors_stop() {
    // K207/K209/K212. The second swing is visible before the follow-up.
    // K212: 211 -> 298 -> 457 and 228 -> 316 -> 470 ms, measured on the body.
    for at in [190., 198., 208., 218., 260., 326.] {
        let mut s = cast(true, Some(at), false);
        s.play_to(at + 8.);
        let t = s.world().active().unwrap();
        assert_eq!(t.index, 2, "no hand-off for input {at}");
        assert_eq!(t.frame, 0);
        assert_eq!(t.freeze, 0.);
        if at == 190. {
            assert!(s.world().targets()[0].freeze > 0.);
        }
        s.play_to(at + 103.);
        let t = s.world().active().unwrap();
        assert_eq!(t.frame, 3);
        assert!(t.freeze > 0.);
        s.play_to(800.);
        let r = s.report();
        assert_eq!(r.begin.len(), 1);
        assert_eq!(r.contacts.len(), 3, "input {at} {:?}", r.contacts);
        assert!(
            (r.contacts[2].0 - at - 87.).abs() <= 10.,
            "{:?}",
            r.contacts
        );
        assert!((r.end[0].0 - at - 244.).abs() <= 10., "{:?}", r.end);
        assert!(r.refused.is_empty());
    }
}

#[test]
fn early_taps_do_not_queue_and_empty_drag_expires_sooner_than_a_connected_one() {
    for at in [101., 115., 138., 160.] {
        let mut s = cast(true, Some(at), false);
        s.play_to(660.);
        assert_eq!(s.report().contacts.len(), 2, "at {at}");
        assert!((s.report().end[0].0 - 342.37).abs() <= 10.);
    }
    // K208 hitLate/Down cut the second pose. hitRush is already back at idle.
    for at in [206., 261.] {
        let mut s = cast(false, Some(at), false);
        s.play_to(at + 8.);
        assert_eq!(s.world().active().unwrap().index, 2);
        s.play_to(650.);
        assert!(s.report().contacts.is_empty());
        assert!(
            (s.report().end[0].0 - at - 188.).abs() <= 10.,
            "{:?}",
            s.report().end
        );
    }
    let mut late = cast(false, Some(333.), false);
    late.play_to(650.);
    assert_eq!(late.report().begin.len(), 1);
    assert!((late.report().end[0].0 - 278.91).abs() <= 10.);
}

#[test]
fn the_opening_and_the_uppercut_sample_forward_separately_and_brake_through_stops() {
    // K212 forward starts 8 ms before the shortcut. K214 begins holding
    // forward 10 ms *after* it, while the first punch is already underway.
    for (dir, first, third) in [
        (1, true, true),
        (-1, true, true),
        (1, true, false),
        (1, false, true),
    ] {
        let mut scene = Scenario::new(SIDE, 0).unwrap();
        scene.options["x"] = json!(800.);
        scene.options["dir"] = json!(dir);
        scene.options["targets"] = json!([{"dx": 100, "mode":"lock"}]);
        let key = if dir == 1 { "right" } else { "left" };
        if first {
            scene.inputs.insert(0, Input::new(0., key, true));
        } else {
            scene.inputs.push(Input::new(10., key, true));
        }
        scene
            .inputs
            .push(Input::new(if third { 365. } else { 190. }, key, false));
        scene.inputs.push(Input::new(226., "A", true));
        scene.inputs.push(Input::new(271., "A", false));
        scene.inputs.sort_by(|a, b| a.time.total_cmp(&b.time));
        let mut s = Session::new(Arc::clone(&MEDIA), scene).unwrap();
        let dx = |s: &Session| (s.world().actor().pose.x - 800.) * f64::from(dir);
        s.play_to(96.);
        let at_stop = dx(&s);
        s.play_to(108.);
        assert_eq!(dx(&s), at_stop);
        s.play_to(220.);
        let first_step = dx(&s);
        assert!(
            (first_step - if first { 64. } else { 0. }).abs() <= 1.5,
            "first {first_step}"
        );
        s.play_to(435.);
        let last = dx(&s) - first_step;
        assert!(
            (last - if third { 55. } else { 0. }).abs() <= 3.,
            "late {last}"
        );
        s.play_to(660.);
        assert_eq!(s.report().contacts.len(), 3);
        // hFwdLate moves 122.9 units. A turn without a held arrow adds no step.
        let expected = (if first { 64. } else { 0. }) + (if third { 59. } else { 0. });
        assert!((dx(&s) - expected).abs() <= 2., "end {}", dx(&s));
    }
}
