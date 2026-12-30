//! Ordinary Vehemens moves the full training room and its world actors.
//! The red variant has a separate camera and no startCamera offset.
use super::*;
use dnf_sim::world::World;

const KEY: SkillKey = SkillKey::new(14, 5, 313);

// The camera returns to the leading edge of the usual following band.
// Remember it when the pose crosses resetCamera, including a sparse seek
// that never draws the last 300 ms of the action.
pub(super) fn observe(trial: &mut Trial, w: &World) {
    if let Some(t) = w.active()
        && t.request().key == KEY
        && t.motion
            .markers
            .iter()
            .any(|m| m.tag == "resetCamera" && t.frame >= m.frame)
    {
        trial.center = t.pose.x + f64::from(t.pose.dir) * HALF_BAND;
    }
}

pub(super) fn pan(trial: &mut Trial, room: &RoomScript, w: &World, normal: Pan) -> Option<Pan> {
    let t = w.active().filter(|t| t.request().key == KEY)?;
    let marker = |tag: &str| t.motion.markers.iter().find(|m| m.tag == tag);
    let start = marker("startCamera")?;
    let reset = marker("resetCamera")?;
    let [forward, _, duration] = start.values.as_slice() else {
        return None;
    };
    let back = *reset.values.first()?;
    if t.frame < start.frame || *duration <= 0. || back <= 0. {
        return None;
    }

    // AIR221: -86 px a little over halfway into the 250 ms sweep,
    // -331 at full reach and -115 after the linear return. Use the
    // actor's local marker times so the return waits on all hit stops.
    let home = t.pose.x;
    let dir = f64::from(t.pose.dir);
    let peak = home + dir * forward;
    let center = if t.frame < reset.frame {
        let u = ((t.elapsed - t.frame_start(start.frame as usize)) / duration).clamp(0., 1.);
        trial.center + (peak - trial.center) * u * u
    } else {
        observe(trial, w);
        let u = ((t.elapsed - t.frame_start(reset.frame as usize)) / back).clamp(0., 1.);
        peak + (trial.center - peak) * u
    };
    let [left, right] = margins(room);
    let shift = ((center - TRIAL_HOME) * f64::from(room.view_scale)).round() as i32;
    Some(Pan {
        dx: (trial_origin(room) + shift).clamp(-left, right),
        dy: normal.dy,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_runtime::{Media, Scenario};
    use std::sync::LazyLock;

    static MEDIA: LazyLock<Arc<Media>> = LazyLock::new(|| Arc::new(Media::embedded().unwrap()));

    fn room() -> RoomScript {
        RoomScript {
            source_size: [1568, 600],
            view_scale: 2.4,
            canvas: [2560, 1440],
            crop: [551., 0.],
            tile_origin_y: 80.,
            row_height: 120.,
            ..Default::default()
        }
    }

    fn setup(x: i32, direction: i32, targets: bool) -> (Trial, Session) {
        let mut scene = Scenario::new(KEY, 0).unwrap();
        scene.options["x"] = x.into();
        scene.options["y"] = 280.into();
        scene.options["dir"] = direction.into();
        scene.options["targets"] = if targets {
            serde_json::json!([{"mode":"lock","dx":100*direction}])
        } else {
            serde_json::json!([])
        };
        let mut trial = Trial::default();
        trial.begin(KEY, true, false);
        trial.start_at((x + 2 * direction) as f64);
        (trial, Session::new(MEDIA.clone(), scene).unwrap())
    }

    #[test]
    fn the_empty_room_banner_moves_with_the_charge_and_returns_to_the_follow_band() {
        // AIR221x02: the room translates -331 display pixels, then stays
        // at -115. The actor is two world units behind the initial center.
        for facing in [1, -1] {
            let (mut trial, mut s) = setup(if facing == 1 { 580 } else { 856 }, facing, false);
            let base = trial.session_pan(&room(), &s);
            for (ms, delta) in [
                (88., 0),
                (100., 0),
                (224., 81),
                (352., 331),
                (2120., 331),
                (4004., 331),
                (4156., 223),
                (4340., 115),
            ] {
                trial.play_to(&mut s, ms);
                let pan = trial.session_pan(&room(), &s);
                assert!(
                    (pan.dx - base.dx - facing * delta).abs() <= 4,
                    "{ms}: {pan:?} from {base:?}"
                );
                assert_eq!(pan.dy, base.dy);
            }
            let (mut sparse, mut s) = setup(if facing == 1 { 580 } else { 856 }, facing, false);
            sparse.play_to(&mut s, 4500.);
            assert!((sparse.session_pan(&room(), &s).dx - base.dx - facing * 115).abs() <= 1);
        }
    }

    #[test]
    fn contact_stalls_the_return_marker_and_the_right_wall_limits_the_sweep() {
        let (mut trial, mut s) = setup(580, 1, true);
        let home = trial.session_pan(&room(), &s);
        trial.play_to(&mut s, 4180.);
        assert!((trial.session_pan(&room(), &s).dx - home.dx - 331).abs() <= 1);
        trial.play_to(&mut s, 4800.);
        assert!((trial.session_pan(&room(), &s).dx - home.dx - 115).abs() <= 1);

        // BAG219x05: repeated tracking of the room banner does not
        // report the outward pan while the avatar is at the far edge.
        let (mut edge, mut s) = setup(1158, 1, true);
        let home = edge.session_pan(&room(), &s);
        for ms in [40., 235., 400., 1800., 4420., 4800.] {
            edge.play_to(&mut s, ms);
            assert_eq!(edge.session_pan(&room(), &s), home);
        }
    }
}
