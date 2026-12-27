//! Tempest frames the entire ring, including when there is no target.
use super::*;
use dnf_sim::world::World;

const KEY: SkillKey = SkillKey::new(0, 1, 86);

pub(super) fn pan(trial: &mut Trial, room: &RoomScript, w: &World, normal: Pan) -> Option<Pan> {
    let (home, dir, progress, dy) = if let Some(t) = w.active() {
        if t.request().key != KEY {
            return None;
        }
        let x = t.value("homeX");
        let dir = t.value("direction");
        if t.stage.motion == "87" {
            // The last station can be on either side of the player. Leave
            // the free camera against the forward edge of the dead band.
            trial.center = x + dir * HALF_BAND;
        }
        let ms = w.time() - w.last_cast_start(KEY.id)?;
        // Keep the normal floor clearance at the casting lane. A lower
        // station (y=325) must not shift the entire field up by 67 px.
        let ground = entity_anchor(room, x as f32, t.value("homeY") as f32, 0.);
        let height = Pan::follow(room, ground).dy;
        (x, dir, ((ms - 32.) / 180.).clamp(0., 1.), height)
    } else {
        let (last, _, Some("complete")) = w.last_cast()? else {
            return None;
        };
        let end = w.var("tempestReturnAt");
        if last.key != KEY || end <= 0. || end != w.actor().pose_since {
            return None;
        }
        let ms = w.time() - end;
        if !(0.0..100.0).contains(&ms) {
            return None;
        }
        let pose = w.actor().pose;
        (pose.x, f64::from(pose.dir), 1. - ms / 100., normal.dy)
    };
    // Two sign landmarks move together by 451 px at 1.59375x. On the
    // left the same slew hits the wall after 127 px. Clamp the moving
    // center on entry, but start the return from the visible wall.
    let [left, right] = margins(room);
    let ahead = home + dir * 283.;
    let goal = TRIAL_PAN + ((ahead - TRIAL_HOME) * f64::from(room.view_scale)).round() as i32;
    let to = if w.active().is_none() {
        goal.clamp(-left, right)
    } else {
        goal
    };
    let dx = normal.dx + (f64::from(to - normal.dx) * progress).round() as i32;
    Some(Pan {
        dx: dx.clamp(-left, right),
        dy,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};

    #[test]
    fn holds_the_field_at_both_limits_then_returns_to_the_dead_band() {
        let room = RoomScript {
            source_size: [1568, 600],
            view_scale: 1.59375,
            canvas: [1700, 956],
            crop: [365.97223, 0.],
            tile_origin_y: 80.,
            row_height: 120.,
            ..Default::default()
        };
        let media = Arc::new(Media::embedded().unwrap());
        for (facing, y, focus, idle, dy) in [
            (1, 255, 213_i32, -158, 0),
            (-1, 255, -365, -318, 0),
            (1, 320, 213, -158, 59),
        ] {
            let mut scene = Scenario::new(KEY, 0).unwrap();
            scene.options["dir"] = facing.into();
            scene.options["y"] = y.into();
            scene.options["targets"] = serde_json::json!([]);
            let mut s = Session::new(media.clone(), scene).unwrap();
            let mut trial = Trial::default();
            assert!(trial.begin(KEY, true, false));
            for ms in [0., 500., 1700., 2570., 3300., 5460., 6200., 6320., 6600.] {
                trial.play_to(&mut s, ms);
                s.drain_events();
                let view = trial.session_pan(&room, &s);
                assert_eq!(view.dy, dy, "home y={y} at {ms}");
                if ms == 6320. {
                    assert!((focus.min(idle)..focus.max(idle)).contains(&view.dx));
                } else {
                    let expected = if ms == 0. {
                        TRIAL_PAN
                    } else if ms > 6400. {
                        idle
                    } else {
                        focus
                    };
                    assert_eq!(view.dx, expected, "{ms}");
                }
            }
            s.reset();
            trial.begin(KEY, true, false);
            assert_eq!(trial.session_pan(&room, &s).dx, TRIAL_PAN);
        }
    }
}
