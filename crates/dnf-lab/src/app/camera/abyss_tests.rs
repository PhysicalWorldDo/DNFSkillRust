//! 7142 room landmarks for 0:2:96. These are horizontal camera pans,
//! before screen shake. The bag stays at x=713 even when facing left.
use super::*;
use dnf_runtime::{Media, Scenario};
use serde_json::json;
use std::sync::OnceLock;

const KEY: SkillKey = SkillKey::new(0, 2, 96);

fn media() -> Arc<Media> {
    static DATA: OnceLock<Arc<Media>> = OnceLock::new();
    DATA.get_or_init(|| Arc::new(Media::embedded().unwrap()))
        .clone()
}

fn room() -> RoomScript {
    RoomScript {
        source_size: [1568, 600],
        view_scale: 1.59375,
        canvas: [1700, 956],
        crop: [365.97223, 0.],
        tile_origin_y: 80.,
        row_height: 120.,
        ..Default::default()
    }
}

fn scene(vp: u32, dir: i32, empty: bool) -> Scenario {
    let mut sc = Scenario::new(KEY, vp).unwrap();
    sc.options["x"] = 613.into();
    sc.options["y"] = 255.into();
    sc.options["z"] = 0.into();
    sc.options["dir"] = dir.into();
    sc.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"z":0,"dir":1,"mode":"lock","hp":4_675_375_616_i64}])
    };
    sc
}

fn start(key: SkillKey) -> Trial {
    let mut trial = Trial::default();
    assert!(trial.begin(key, true, false));
    trial
}

fn sample(trial: &mut Trial, s: &mut Session, ms: f64) -> Pan {
    trial.play_to(s, ms);
    // Interactive playback can already have consumed the HUD events.
    s.drain_events();
    trial.session_pan(&room(), s)
}

fn horizontal(dx: i32) -> Pan {
    Pan { dx, dy: 0 }
}

fn check_sweep(media: &Arc<Media>, vp: u32, dir: i32, empty: bool) {
    let mut s = Session::new(media.clone(), scene(vp, dir, empty)).unwrap();
    let mut trial = start(KEY);
    let (peak, idle) = if dir > 0 { (160, -158) } else { (-365, -318) };
    assert_eq!(trial.session_pan(&room(), &s), horizontal(-238));
    assert_eq!(sample(&mut trial, &mut s, 39.), horizontal(-238));
    let request = s.world().active().unwrap().request();
    assert_eq!((request.key, request.variant), (KEY, vp));

    // The room already moves before the cut or the sword appears.
    let entering = sample(&mut trial, &mut s, 100.);
    assert!((entering.dx - (-238 + 80 * dir)).abs() <= 18);
    assert_eq!(entering.dy, 0);
    for ms in [360., 425., 610.] {
        assert_eq!(sample(&mut trial, &mut s, ms), horizontal(peak), "at {ms}");
    }
    assert_eq!(s.world().last_cast().unwrap().2, Some("complete"));
    let end = s.world().actor().pose_since;
    assert!((535.0..580.0).contains(&end));
    assert_eq!(sample(&mut trial, &mut s, end + 75.), horizontal(peak));
    let returning = sample(&mut trial, &mut s, end + 200.);
    if dir > 0 {
        assert!((-22..=24).contains(&returning.dx), "{returning:?}");
    } else {
        // Return from the virtual focus, not from the clipped left wall.
        assert_eq!(returning, horizontal(-365));
        assert_eq!(sample(&mut trial, &mut s, end + 250.), horizontal(-365));
    }
    for ms in [1500., 2300., 8000.] {
        assert_eq!(sample(&mut trial, &mut s, ms), horizontal(idle), "at {ms}");
        let p = s.world().actor().pose;
        assert_eq!((p.x, p.y, p.z, p.dir), (613., 255., 0., dir));
        assert_eq!(trial.center, TRIAL_HOME);
    }
}

#[test]
fn front_and_empty_sweep_then_hold_the_forward_edge_even_through_explosion() {
    let media = media();
    for vp in [0, 2] {
        for empty in [false, true] {
            check_sweep(&media, vp, 1, empty);
        }
    }
}

#[test]
fn facing_away_clips_at_the_left_wall_until_late_in_the_return() {
    let media = media();
    for vp in [0, 2] {
        check_sweep(&media, vp, -1, false);
    }
}

#[test]
fn vp1_front_search_never_pans_the_field() {
    let media = media();
    let mut s = Session::new(media, scene(1, 1, false)).unwrap();
    let mut trial = start(KEY);
    for ms in [150., 390., 680., 1500., 2300., 8000.] {
        assert_eq!(sample(&mut trial, &mut s, ms), horizontal(-238));
        let (cast, _, _) = s.world().last_cast().unwrap();
        assert_eq!((cast.key, cast.variant), (KEY, 1));
    }
}

#[test]
fn sparse_seek_guided_rewind_and_dense_playback_agree_without_changing_combat() {
    let media = media();
    for (vp, dir, idle) in [(0, 1, -158), (2, -1, -318)] {
        let sc = scene(vp, dir, false);
        let mut dense = Session::new(media.clone(), sc.clone()).unwrap();
        let mut trial = start(KEY);
        let mut ui = Interactive::default();
        for ms in [735., 8000.] {
            while dense.world().time() + 20. < ms {
                let next = dense.world().time() + 20.;
                sample(&mut trial, &mut dense, next);
            }
            let expected = sample(&mut trial, &mut dense, ms);
            if ms == 8000. {
                assert_eq!(expected, horizontal(idle));
            }
            let mut sparse = Session::new(media.clone(), sc.clone()).unwrap();
            let mut direct = Session::new(media.clone(), sc.clone()).unwrap();
            direct.play_to(ms);
            let mut one = start(KEY);
            one.play_to(&mut sparse, ms);
            assert_eq!(one.session_pan(&room(), &sparse), expected);
            assert_eq!(
                serde_json::to_value(sparse.report()).unwrap(),
                serde_json::to_value(direct.report()).unwrap()
            );
            direct.drain_events();
            assert_eq!(ui.pan(&room(), &direct, true, None), Some(expected));
            direct.reset();
            direct.play_to(20.);
            assert_eq!(ui.pan(&room(), &direct, true, None), Some(horizontal(-238)));
        }
    }
}

// Simulation counterexamples below do not establish native input rules.
#[test]
fn rejection_interruption_and_reset_leave_no_return() {
    let media = media();
    for vp in [0, 2] {
        let mut trial = start(KEY);
        let mut denied = scene(vp, 1, false);
        denied.options["mp"] = 0.into();
        let mut s = Session::new(media.clone(), denied).unwrap();
        trial.play_to(&mut s, 390.);
        assert_eq!(s.report().refused[0].1, "mp");
        assert!(s.world().last_cast().is_none());
        assert_eq!(trial.session_pan(&room(), &s), horizontal(-238));

        let mut s = Session::new(media.clone(), scene(vp, 1, false)).unwrap();
        trial.play_to(&mut s, 390.);
        assert!(s.input("interrupt", true));
        assert_eq!(s.world().last_cast().unwrap().2, Some("interrupted"));
        for ms in [390., 620., 1500.] {
            assert_eq!(sample(&mut trial, &mut s, ms), horizontal(-238));
        }
        s.reset();
        sample(&mut trial, &mut s, 1500.);
        assert_eq!(s.world().last_cast().unwrap().2, Some("complete"));
        s.reset();
        assert!(trial.begin(KEY, true, false));
        assert!(s.world().last_cast().is_none());
        assert_eq!(trial.session_pan(&room(), &s), horizontal(-238));
    }
}

#[test]
fn stopping_a_walk_does_not_start_an_old_return_again() {
    let media = media();
    for vp in [0, 2] {
        let mut s = Session::new(media.clone(), scene(vp, 1, true)).unwrap();
        let mut trial = start(KEY);
        sample(&mut trial, &mut s, 1500.);
        let exit = s.world().actor().pose_since;
        assert!(s.input("left", true));
        s.advance(78.);
        assert!(s.world().actor().pose.x < TRIAL_HOME);
        assert_eq!(trial.session_pan(&room(), &s), horizontal(-238));
        assert!(s.input("left", false));
        assert!(s.world().actor().pose_since > exit);
        assert_eq!(s.world().last_cast().unwrap().2, Some("complete"));
        for dt in [0., 150., 450.] {
            s.advance(dt);
            assert_eq!(trial.session_pan(&room(), &s), horizontal(-238));
        }
    }
}

#[test]
fn another_cast_uses_its_own_start_and_variant() {
    let media = media();
    let mut s = Session::new(media, scene(0, 1, false)).unwrap();
    let mut trial = start(KEY);
    assert_eq!(sample(&mut trial, &mut s, 1500.), horizontal(-158));
    for (vp, peak, tail) in [(2, 160, -158), (1, -238, -238)] {
        s.refresh_cooldowns();
        assert!(s.press_skill(KEY, vp));
        assert!(s.input("A", false));
        assert_eq!(trial.session_pan(&room(), &s), horizontal(-238));
        s.advance(390.);
        assert_eq!(trial.session_pan(&room(), &s), horizontal(peak));
        s.advance(1110.);
        assert_eq!(s.world().last_cast().unwrap().2, Some("complete"));
        assert_eq!(trial.session_pan(&room(), &s), horizontal(tail));
    }
}

#[test]
fn focus_is_clipped_at_the_map_without_overwriting_the_continuing_camera() {
    let media = media();
    let mut sc = scene(2, 1, true);
    sc.options["x"] = 1013.into();
    sc.options["y"] = 320.into();
    let mut s = Session::new(media, sc).unwrap();
    let mut trial = start(KEY);
    let normal = trial.pan(&room(), s.world().actor().pose);
    let center = trial.center;
    let peak = sample(&mut trial, &mut s, 390.);
    assert_eq!(peak.dx, margins(&room())[1]);
    assert!(peak.dx > normal.dx);
    assert_eq!(peak.dy, normal.dy);
    assert_eq!(trial.center, center);
    sample(&mut trial, &mut s, 1500.);
    assert!(trial.begin(SkillKey::new(0, 2, 5), true, true));
    assert_eq!(trial.center, center);
    assert_eq!(trial.pan(&room(), s.world().actor().pose), normal);
    assert!(!trial.begin(KEY, false, true));
    assert_eq!(trial.center, TRIAL_HOME);
}

#[test]
fn a_different_profession_casting_96_keeps_its_normal_projection() {
    let media = media();
    let other = SkillKey::new(3, 2, 96);
    if !media.scripts.skills.contains_key(&other) {
        eprintln!("SKIP no 3:2:96 job assets");
        return;
    }
    let mut s = Session::new(media, Scenario::new(other, 0).unwrap()).unwrap();
    let mut trial = start(other);
    for ms in [150., 390., 1500.] {
        trial.play_to(&mut s, ms);
        assert_eq!(s.world().last_cast().unwrap().0.key, other);
        if ms == 150. {
            assert_eq!(s.world().active().unwrap().request().key, other);
        }
        let mut ordinary = trial;
        let expected = ordinary.pan(&room(), s.world().actor().pose);
        assert_eq!(trial.session_pan(&room(), &s), expected);
        assert_eq!(trial.center, ordinary.center);
    }
}
