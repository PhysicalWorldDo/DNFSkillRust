//! Blade Phantom shades the room and the animated trainees, behind the
//! combat layers. Its two darkenings and the finish flash overlap.
use super::SkillKey;
use dnf_script::BlendMode;
use dnf_sim::world::World;

const BLADE: SkillKey = SkillKey::new(0, 2, 240);
const MIST_END_MS: f64 = 1320.;

#[derive(Default, Clone, Copy)]
pub(super) struct Room {
    mist: u8,
    wind: u8,
    light: u8,
}

fn shade(ms: f64) -> u8 {
    (128. * (ms / 300.).clamp(0., 1.)).round() as u8
}

pub(super) fn room(w: &World) -> Room {
    let now = w.time();
    let Some(field) = w
        .objects()
        .iter()
        .map(|o| &o.track)
        .find(|t| t.object == Some(17024) && t.request().key == BLADE)
    else {
        // All six pairs facing away or without a target still restore
        // the last few percent of the room after the field disappears.
        let flag = w.var("bladeMistTail");
        let mut tail = Room::default();
        let elapsed = now - flag;
        if flag > 0. && (1020.0..MIST_END_MS).contains(&elapsed) {
            tail.mist = shade(MIST_END_MS - elapsed);
        }
        return tail;
    };
    let mut sample = Room {
        mist: shade(now - field.start),
        ..Room::default()
    };
    let wind = field.value("bladeWindAt");
    if wind > 0. {
        sample.wind = shade(now - wind);
    }
    let flag = field.value("bladeFlashAt");
    if flag > 0. {
        let ms = now - flag;
        // Flag 2 precedes the burst and the damage. White adds 150 to
        // each channel for 120 ms, then falls to zero over 180 ms.
        sample.light = (150. * ((300. - ms) / 180.).clamp(0., 1.)).round() as u8;
        sample.wind = sample.wind.min(shade(720. - ms));
        sample.mist = sample.mist.min(shade(MIST_END_MS - ms));
    }
    sample
}

impl Room {
    pub(super) fn active(self) -> bool {
        self.mist != 0 || self.wind != 0 || self.light != 0
    }

    pub(super) fn paint(self, mut wash: impl FnMut([u8; 4], BlendMode)) {
        for alpha in [self.mist, self.wind] {
            if alpha != 0 {
                wash([0, 0, 0, alpha], BlendMode::Normal);
            }
        }
        if self.light != 0 {
            wash([255, 255, 255, self.light], BlendMode::Additive);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{LabApp, RecordedScene, Session, SkillKey, camera, resource_root};
    use dnf_runtime::{Input, Scenario};
    use dnf_sim::world::EventKind;
    use serde_json::json;

    const KEY: SkillKey = SkillKey::new(0, 2, 240);
    const SAYA: SkillKey = SkillKey::new(0, 2, 36);

    fn headless() -> Option<LabApp> {
        if !crate::app::have_test_packs(&resource_root()) {
            eprintln!("SKIP no practice resources");
            return None;
        }
        let mut app = LabApp::load(true, false).unwrap();
        app.freeze_room_clock = true;
        app.room_time_offset_ms = 0.;
        Some(app)
    }

    fn start(app: &mut LabApp, vp: u32, second: Option<f64>) {
        let mut sc = Scenario::new(KEY, vp).unwrap();
        sc.options["targets"] = json!([]);
        sc.inputs = vec![Input::new(0., "A", true), Input::new(39., "A", false)];
        if let Some(ms) = second {
            sc.options["targets"] = json!([{"x":713,"y":255,"mode":"lock","hp":4675375616_i64}]);
            sc.inputs
                .extend([Input::new(ms, "A", true), Input::new(ms + 39., "A", false)]);
        }
        app.practice.session = Session::new(app.practice.session.media().clone(), sc).unwrap();
    }

    #[derive(Debug, Clone, Copy)]
    struct Sample {
        wall: f64,
        upper_left: f64,
        npc: f64,
        torso: (u8, u8),
    }

    fn sample(app: &mut LabApp, cache: &mut RecordedScene) -> Sample {
        // Practice consumes the event log. Render the live world after that
        // drain, with the same fixed camera as the 7142 capture pairs.
        app.practice.session.drain_events();
        let pan = camera::Pan::recorded(&app.room, [-238, 0]).unwrap();
        app.draw_recorded(Some(pan), Some(cache));
        assert!(app.scene_warning.is_none() && app.error.is_none());
        let canvas = &app.preview;
        assert_eq!((canvas.width, canvas.height), (1700, 956));
        let patch = |x0: usize, y0: usize, x1: usize, y1: usize| {
            let (mut sum, mut dark, mut light) = (0_u64, 255_u8, 0_u8);
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = 4 * (y * canvas.width as usize + x);
                    for &v in &canvas.rgba[i..i + 3] {
                        sum += u64::from(v);
                        dark = dark.min(v);
                        light = light.max(v);
                    }
                }
            }
            (
                sum as f64 / ((x1 - x0) * (y1 - y0) * 3) as f64,
                (dark, light),
            )
        };
        Sample {
            wall: patch(750, 120, 802, 206).0,
            upper_left: patch(265, 145, 465, 260).0,
            npc: patch(1023, 198, 1061, 258).0,
            torso: patch(842, 601, 880, 659).1,
        }
    }

    fn shade(base: Sample, current: Sample, ratio: f64) {
        for (a, b) in [(base.wall, current.wall), (base.npc, current.npc)] {
            assert!(
                (b / a - ratio).abs() < 0.026,
                "room ratio {ratio}: {base:?} -> {current:?}"
            );
        }
    }

    #[test]
    fn both_room_fades_include_the_training_fighter_and_spare_the_foreground() {
        let Some(mut app) = headless() else { return };
        for vp in 0..=2 {
            start(&mut app, vp, None);
            let mut cache = RecordedScene::default();
            let base = sample(&mut app, &mut cache);
            assert!(base.npc > base.wall + 30.);
            app.practice.session.play_to(300.);
            let mist = app
                .practice
                .session
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(17024))
                .unwrap()
                .track
                .start;
            app.practice.session.play_to(mist + 150.);
            shade(base, sample(&mut app, &mut cache), 0.75);
            assert!(cache.pan.is_none());
            app.practice.session.play_to(1400.);
            assert!(app.practice.session.world().active().is_none());
            shade(base, sample(&mut app, &mut cache), 0.5);
            app.practice
                .session
                .play_to(if vp == 1 { 3050. } else { 5050. });
            let wind=app.practice.session.events().iter().find(|e| {
                e.skill==KEY && matches!(&e.kind,EventKind::FxCreate{path} if path.ends_with("/slash_before.ani"))
            }).unwrap().time;
            app.practice.session.play_to(wind + 150.);
            shade(base, sample(&mut app, &mut cache), 0.375);
            app.practice.session.play_to(wind + 500.);
            let deep = sample(&mut app, &mut cache);
            shade(base, deep, 0.25);
            assert!(deep.torso.1 > 130, "foreground dimmed: {deep:?}");
        }
    }

    #[test]
    fn finish_flag_adds_light_before_impact_and_releases_the_two_shades_in_order() {
        let Some(mut app) = headless() else { return };
        for vp in 0..=2 {
            start(&mut app, vp, None);
            let mut cache = RecordedScene::default();
            let base = sample(&mut app, &mut cache);
            app.practice
                .session
                .play_to(if vp == 1 { 4800. } else { 6800. });
            let deep = sample(&mut app, &mut cache);
            let s = &mut app.practice.session;
            let step = s.world().base_step();
            let field = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(17024))
                .unwrap()
                .track
                .origin;
            let mut flag = None;
            for _ in 0..16 {
                s.advance(step);
                if let Some(t) = s.world().objects().iter().map(|o| &o.track).find(|t| {
                    t.origin.cast == field.cast && t.object == Some(17029) && t.frame == 16
                }) {
                    assert_eq!(t.marker(t.frame, "set flag"), Some([2.].as_slice()));
                    flag = Some(s.world().now());
                    break;
                }
            }
            let at = flag.expect("same-cast finish_circle flag 2");
            s.play_to(at + 60.);
            let lit = sample(&mut app, &mut cache);
            for rise in [lit.wall - deep.wall, lit.npc - deep.npc] {
                assert!(
                    (rise - 150.).abs() < 4.,
                    "VP{vp} deep {deep:?}, flash {lit:?}"
                );
            }
            assert!(lit.torso.0 < 150, "flash covered actor and mist: {lit:?}");
            assert!(cache.pan.is_none());
            // The fixed high-left background is least affected by the
            // right-facing burst. Check the slopes separately from the peak.
            if vp == 0 {
                app.practice.session.play_to(at + 210.);
                let mid = sample(&mut app, &mut cache);
                assert!(
                    (mid.upper_left - deep.upper_left - 75.).abs() < 15.,
                    "flash decay {mid:?}"
                );
                // 7142 empty A/B: the upper-left room stays at 0.245–0.255
                // and 0.372–0.375 of baseline. The finish sprites still
                // brighten the wall at both times and the fighter at +350.
                for (ms, ratio) in [(350., 0.25), (570., 0.375)] {
                    app.practice.session.play_to(at + ms);
                    let mixed = sample(&mut app, &mut cache);
                    let room = mixed.upper_left / base.upper_left;
                    assert!((room - ratio).abs() < 0.026, "room at +{ms}: {mixed:?}");
                    assert!(
                        mixed.wall / base.wall > room + 0.026,
                        "wall at +{ms}: {mixed:?}"
                    );
                    if ms == 350. {
                        assert!(
                            mixed.npc / base.npc > room + 0.026,
                            "fighter at +{ms}: {mixed:?}"
                        );
                    }
                }
                for (ms, ratio) in [(800., 0.5), (1170., 0.75)] {
                    app.practice.session.play_to(at + ms);
                    shade(base, sample(&mut app, &mut cache), ratio);
                }
            }
            app.practice.session.play_to(at + 1450.);
            shade(base, sample(&mut app, &mut cache), 1.);
            assert!(cache.pan.is_some());
        }
    }

    #[test]
    fn rejected_preset_repress_and_new_selection_keep_the_original_shade_until_reset() {
        let Some(mut app) = headless() else { return };
        // Rejected right-bag preset presses. Selecting Saya without a cast
        // and resetting are additional Rust practice controls.
        for ms in [774.975, 1198.248] {
            start(&mut app, 1, Some(ms));
            let mut cache = RecordedScene::default();
            let base = sample(&mut app, &mut cache);
            let s = &mut app.practice.session;
            s.play_to(ms + 50.);
            assert!(
                s.events()
                    .iter()
                    .any(|e| matches!(e.kind, EventKind::RejectCast { .. }))
            );
            assert!(s.select(SAYA, 0));
            shade(base, sample(&mut app, &mut cache), 0.5);
            app.practice.session.play_to(3500.);
            shade(base, sample(&mut app, &mut cache), 0.25);
            app.practice.session.reset();
            shade(base, sample(&mut app, &mut cache), 1.);
            assert!(cache.pan.is_some());
            let generation = app.preview_generation;
            sample(&mut app, &mut cache);
            assert_eq!(app.preview_generation, generation);
        }
    }
}
