//! Shooting Star's tracking rain supplies its own contact art. The room
//! darkens behind the caster and the bag, including the training NPCs.
use super::SkillKey;
use dnf_sim::{
    rule::Request,
    world::{EventKind, Track, World},
};

const KEY: SkillKey = SkillKey::new(0, 1, 236);

pub(super) fn own_impact(source: Request) -> bool {
    source.key == KEY && source.variant == 2
}

fn landing(w: &World) -> Option<&Track> {
    w.active()
        .filter(|t| t.request().key == KEY && t.variant() < 2 && t.stage.motion == "147")
}

pub(super) fn camera_shake(w: &World) -> [f32; 2] {
    let Some(t) = landing(w).filter(|t| w.now() > t.start) else {
        return w.screen_shake();
    };
    // 7142 renews 5/200 on every update, including hit stop. All 312
    // landing frames kept the room still. Only the tail after exit moved.
    // The world exposes one combined offset. Keep it for mixed sources,
    // including ANI draws which need not emit a separate shake event.
    let other_request = w.events().iter().rev().take_while(|e| e.time >= t.start).any(|e| {
        matches!(e.kind, EventKind::Shake { duration, .. } if e.time.round() + duration > w.time())
            && (e.cast != t.origin.cast || e.entity != t.origin.entity)
    });
    let other_motion = w
        .objects()
        .iter()
        .map(|o| &o.track)
        .chain(w.effects().iter().map(|fx| &fx.track))
        .any(|other| {
            other.origin.cast != t.origin.cast
                && other
                    .motion
                    .markers
                    .iter()
                    .any(|m| m.tag == "shake" && m.frame <= other.frame)
        });
    if other_request || other_motion {
        w.screen_shake()
    } else {
        [0.; 2]
    }
}

// The room flashes behind the combat layers even in an empty room. Use
// scene time so the 60 ms hit stop on landing cannot stretch the flash.
pub(super) fn landing_flash(w: &World) -> u8 {
    let Some(t) = landing(w) else {
        return 0;
    };
    let ms = w.time() - t.start;
    (200. * (ms / 30.).min((280. - ms) / 80.).clamp(0., 1.)).round() as u8
}

pub(super) fn shade(w: &World) -> u8 {
    if let Some(t) = w
        .active()
        .filter(|t| t.request().key == KEY && t.variant() < 2)
    {
        let ms = w.time() - t.start;
        return match t.stage.motion.as_str() {
            "146" => {
                // The first fade follows the nominal 38 x 50 ms window.
                // The second starts on the actual final submission.
                let rain = t.value("rainDuration");
                let a = 80. * (ms / 80.).min((rain + 160. - ms) / 80.).clamp(0., 1.);
                let last = t.value("finalDrop");
                let b = if last > 0. {
                    (ms - last).clamp(0., 150.)
                } else {
                    0.
                };
                (a + b * (1. - a / 255.)).round() as u8
            }
            "147" => (150. * (1. - ms / 80.).clamp(0., 1.)).round() as u8,
            _ => 0,
        };
    }
    let elapsed = if let Some(t) = w.active().filter(|t| own_impact(t.request())) {
        w.time() - t.start
    } else if let Some(t) = w.timer("meteorRain").filter(|t| own_impact(t.request())) {
        w.time() - t.start + t.value("released")
    } else {
        return 0;
    };
    // In both 7142 trials the background retains 36% at charge and 69%
    // during the rain. The body ANI already applies a 70/255 bottom flash
    // for 400 + 200 ms. Only supply the remaining room dimming here.
    let alpha = if elapsed < 600. {
        128. * ((elapsed - 50.) / 340.).clamp(0., 1.)
    } else {
        80. * ((3650. - elapsed) / 200.).clamp(0., 1.)
    };
    alpha.round() as u8
}

#[test]
fn rain_shades_the_room_after_recovery_and_releases_it_on_reset() {
    use dnf_runtime::{Media, Scenario, Session};
    let key = SkillKey::new(0, 1, 236);
    let media = std::sync::Arc::new(Media::embedded().unwrap());
    let mut s = Session::new(media, Scenario::new(key, 2).unwrap()).unwrap();
    s.play_to(450.);
    assert_eq!(shade(s.world()), 128);
    assert_eq!(landing_flash(s.world()), 0);
    s.play_to(1600.);
    assert!(s.world().active().is_none());
    assert_eq!(shade(s.world()), 80);
    assert_eq!(landing_flash(s.world()), 0);
    assert_eq!(camera_shake(s.world()), s.world().screen_shake());
    assert_ne!(camera_shake(s.world()), [0.; 2]);
    assert!(own_impact(s.world().targets()[0].last_contact.unwrap().1));
    s.play_to(3800.);
    assert_eq!(shade(s.world()), 0);
    s.reset();
    assert!(s.press_skill(key, 1));
    s.advance(450.);
    assert_eq!(shade(s.world()), 0);
}

#[test]
fn jump_fades_follow_the_last_blade_and_release_on_interrupt() {
    use dnf_runtime::{Media, Scenario, Session};
    let media = std::sync::Arc::new(Media::embedded().unwrap());
    for (vp, land) in [(0, 3835.), (1, 3585.)] {
        let mut s = Session::new(media.clone(), Scenario::new(KEY, vp).unwrap()).unwrap();
        s.play_to(700.);
        assert_eq!((shade(s.world()), landing_flash(s.world())), (0, 0));
        s.play_to(1600.);
        assert_eq!((shade(s.world()), landing_flash(s.world())), (80, 0));
        assert!(!own_impact(s.world().active().unwrap().request()));
        s.play_to(land - 250.);
        assert_eq!((shade(s.world()), landing_flash(s.world())), (150, 0));
        s.play_to(land + 125.);
        assert_eq!((shade(s.world()), landing_flash(s.world())), (0, 200));
        assert_ne!(s.world().screen_shake(), [0.; 2]);
        assert_eq!(camera_shake(s.world()), [0.; 2]);
        s.play_to(land + 245.);
        assert!((1..200).contains(&landing_flash(s.world())));
        s.play_to(land + 310.);
        assert_eq!((shade(s.world()), landing_flash(s.world())), (0, 0));
        s.drain_events();
        assert_eq!(camera_shake(s.world()), [0.; 2]);
        s.play_to(land + 520.);
        assert!(s.world().active().is_none());
        assert_eq!(camera_shake(s.world()), s.world().screen_shake());
        assert_ne!(camera_shake(s.world()), [0.; 2]);
        s.play_to(land + 700.);
        assert_eq!(camera_shake(s.world()), [0.; 2]);
        s.reset();
        s.play_to(land + 110.);
        assert!(s.input("interrupt", true));
        assert_eq!(camera_shake(s.world()), s.world().screen_shake());
        assert_ne!(camera_shake(s.world()), [0.; 2]);
        s.advance(220.);
        assert_eq!(camera_shake(s.world()), [0.; 2]);
        s.reset();
        assert_eq!(camera_shake(s.world()), [0.; 2]);
        s.play_to(1600.);
        assert!(s.input("interrupt", true));
        assert_eq!((shade(s.world()), landing_flash(s.world())), (0, 0));
    }
    let other = SkillKey::new(0, 1, 86);
    let mut s = Session::new(media, Scenario::new(other, 0).unwrap()).unwrap();
    s.play_to(1600.);
    assert_eq!((shade(s.world()), landing_flash(s.world())), (0, 0));
    assert!(!own_impact(s.world().active().unwrap().request()));
    assert_eq!(camera_shake(s.world()), s.world().screen_shake());
}

#[test]
fn white_flash_invalidates_the_background_until_reset_or_fade_out() {
    use super::{LabApp, RecordedScene};
    use dnf_runtime::{Scenario, Session};
    if !crate::app::have_test_packs(&super::resource_root()) {
        return;
    }
    let mut app = LabApp::load(true, false).unwrap();
    app.freeze_room_clock = true;
    let mut scene = Scenario::new(KEY, 0).unwrap();
    scene.options["targets"] = serde_json::json!([]);
    app.practice.session = Session::new(app.practice.session.media().clone(), scene).unwrap();
    let mut cache = RecordedScene::default();
    for stop in [true, false] {
        app.practice.session.play_to(3970.);
        let w = app.practice.session.world();
        assert_eq!((shade(w), landing_flash(w)), (0, 200));
        app.draw_recorded(None, Some(&mut cache));
        assert!(cache.pan.is_none());
        let lit = app.preview.clone();
        if stop {
            app.practice.session.reset();
        } else {
            app.practice.session.play_to(5000.);
        }
        app.draw_recorded(None, Some(&mut cache));
        assert!(cache.pan.is_some());
        assert!(app.preview.rgba != lit.rgba);
        let generation = app.preview_generation;
        app.draw_recorded(None, Some(&mut cache));
        assert_eq!(app.preview_generation, generation);
    }
}
