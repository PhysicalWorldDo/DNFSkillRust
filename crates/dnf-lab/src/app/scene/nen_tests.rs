use super::*;
use dnf_runtime::{Media, Scenario};
use std::collections::BTreeMap;

// Original 7142 status_route retire proofs, in destroy_request order.
// dx, dy, dz, relative facing, frame, destructor time in microseconds.
const CASES: [(u32, &[[i32; 6]]); 2] = [
    (1, &[[10, -17, 57, -1, 0, 4923], [-3, -17, 52, 1, 0, 5035]]),
    (
        7,
        &[
            [-20, -16, 37, -1, 0, 5630],
            [59, -2, 89, -1, 1, 5534],
            [-25, -15, 67, 1, 0, 5606],
            [54, -7, 86, -1, 1, 5578],
            [49, -9, 17, 1, 0, 5653],
        ],
    ),
];

#[test]
fn closing_uses_each_observed_cel_until_its_own_destructor() {
    for (job, rows) in CASES {
        let mut vars = BTreeMap::new();
        vars.insert(
            "liveNenObject".to_string(),
            if job == 1 { 21007. } else { 21085. },
        );
        vars.insert("liveNenCount".to_string(), rows.len() as f64);
        vars.insert("liveNenX".to_string(), 613.);
        vars.insert("liveNenY".to_string(), 255.);
        vars.insert("liveNenZ".to_string(), 0.);
        for (i, row) in rows.iter().enumerate() {
            for (suffix, value) in ["X", "Y", "Z", "Dir", "Frame", "End"].into_iter().zip(row) {
                let scale = if suffix == "End" { 1000. } else { 1. };
                vars.insert(format!("liveNen{i}{suffix}"), f64::from(*value) / scale);
            }
        }
        for (start, dir) in [(0., 1), (372.25, -1)] {
            vars.insert("liveNenStart".to_string(), start);
            vars.insert("liveNenDir".to_string(), f64::from(dir));
            let sample = |key, now| closing_layers(key, now, |name| vars[name]);
            let key = SkillKey::new(job, 1, 40);
            assert!(sample(key, start - 0.001).is_empty());
            assert!(sample(SkillKey::new(job, 2, 40), start).is_empty());
            assert_eq!(sample(key, start).len(), rows.len());
            for &[dx, dy, dz, facing, frame, end] in rows {
                let until = start + f64::from(end) / 1000.;
                let pose = Pose {
                    x: 613. + f64::from(dx * dir),
                    y: 255. + f64::from(dy),
                    z: f64::from(dz),
                    dir: facing * dir,
                };
                let before = sample(key, until - 0.001);
                let orb = before.iter().find(|l| l.pose == pose).unwrap();
                assert_eq!(orb.path, if job == 1 { BALL } else { AT_BALL });
                assert!(matches!(orb.playback, Playback::Observed(i) if i == frame as u32));
                let after = sample(key, until);
                assert!(!after.iter().any(|l| l.pose == pose));
                assert_eq!(after.len(), rows.iter().filter(|r| r[5] > end).count());
            }
            assert!(sample(SkillKey::new(job, 1, 12), start + 2200.).is_empty());
        }
    }
}

fn orbs(session: &Session) -> Vec<([f32; 2], i32, u32)> {
    let room = RoomScript {
        view_scale: 1.,
        ..Default::default()
    };
    let mut scene = StageView::new(&session.media().scripts, &room, None);
    scene.draw_actor(session);
    assert!(scene.warning.is_none(), "{:?}", scene.warning);
    assert!(
        scene
            .sprites
            .iter()
            .any(|s| s.motion.id.ends_with("/stay.ani"))
    );
    assert!(!scene.sprites.iter().any(|s| s.motion.id == AURA));
    scene
        .sprites
        .iter()
        .filter(|s| matches!(s.motion.id.as_str(), BALL | AT_BALL))
        .map(|s| (s.anchor, s.facing, s.frame_index))
        .collect()
}

#[test]
fn trial_close_survives_event_drain_and_other_skills_but_not_reset() {
    let media = Arc::new(Media::embedded().unwrap());
    for (job, rows) in CASES {
        let key = SkillKey::new(job, 1, 40);
        let other = SkillKey::new(job, 1, 12);
        if !media.scripts.skills.contains_key(&other) {
            continue;
        }
        let mut session = Session::new(media.clone(), Scenario::new(other, 0).unwrap()).unwrap();
        assert_eq!(orbs(&session).len(), rows.len());
        // A local catalog can predate the status receipts. In that case
        // the resident-orb check above and the original fixture still run.
        let Some(record) = six_profession_catalog().find(key) else {
            continue;
        };
        if record.manifest["live"].is_null() {
            continue;
        }
        let balls = record.manifest["live"]["status"]["objects"]
            .as_array()
            .unwrap();
        assert_eq!(balls.len(), rows.len());
        assert!(dnf_skills::registry::available(key, 0), "{key}");
        assert!(session.select(key, 0));
        assert_eq!(orbs(&session).len(), rows.len());
        assert!(session.press_skill(key, 0));
        session.input("A", false);
        session.drain_events();
        assert!(session.world().active().is_none());
        let poses = orbs(&session);
        assert_eq!(poses.len(), rows.len());
        let mut ends = Vec::new();
        for ball in balls {
            let dx = ball["dx"].as_f64().unwrap();
            let dy = ball["dy"].as_f64().unwrap();
            let dz = ball["dz"].as_f64().unwrap();
            let dir = if ball["direction"] == 1 { 1 } else { -1 };
            let frame = ball["frame"].as_u64().unwrap() as u32;
            assert!(poses.contains(&([(613. + dx) as f32, (255. + dy - dz) as f32], dir, frame)));
            ends.push(ball["end_ms"].as_f64().unwrap());
        }
        ends.sort_by(f64::total_cmp);
        for &ms in &ends {
            session.advance(ms - session.world().time());
            assert_eq!(
                orbs(&session).len(),
                ends.iter().filter(|&&end| end > ms).count(),
                "{key} at {ms}ms"
            );
        }
        assert!(session.press_skill(other, 0));
        session.input("A", false);
        session.advance(2500.);
        assert!(orbs(&session).is_empty());
        session.advance(2000.);
        assert!(!session.press_skill(key, 0));
        assert!(orbs(&session).is_empty());
        session.reset();
        assert_eq!(orbs(&session).len(), rows.len());

        let mut scene = Scenario::new(key, 0).unwrap();
        scene.options["mp"] = 0.into();
        let mut rejected = Session::new(media.clone(), scene).unwrap();
        assert!(!rejected.press_skill(key, 0));
        rejected.advance(10.);
        assert!(!rejected.world().flag("liveNenOff"));
        assert_eq!(orbs(&rejected).len(), rows.len());
    }
}
