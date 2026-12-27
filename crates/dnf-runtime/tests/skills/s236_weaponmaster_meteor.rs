//! 7142 level 28, light sword, fixed world target at x=713 in either facing.
//! The extra input, evasion and target-loss cases exercise the simulator.
use dnf_core::SkillKey;
use dnf_runtime::{Input, Scenario, Session};
use dnf_sim::world::EventKind;
use serde_json::json;

const KEY: SkillKey = SkillKey::new(0, 1, 236);
const PASSIVE: SkillKey = SkillKey::new(0, 1, 239);
const SKY: u32 = 109128341;
const BLADE: u32 = 109128377;

fn scene(vp: u32, dir: i32, empty: bool) -> Scenario {
    let mut s = Scenario::new(KEY, vp).unwrap();
    s.options["x"] = 613.into();
    s.options["y"] = 255.into();
    s.options["dir"] = dir.into();
    s.options["targets"] = if empty {
        json!([])
    } else {
        json!([{"x":713,"y":255,"dir":1,"mode":"lock","hp":4675375616_i64}])
    };
    s
}

fn check_volley(s: &Session, first: f64, last: f64) {
    let blades: Vec<_> = s
        .report()
        .objects
        .into_iter()
        .filter(|(_, id)| matches!(*id, 25621..=25626 | BLADE))
        .map(|(ms, _)| ms)
        .collect();
    assert_eq!(blades.len(), 38);
    assert!((blades[0] - first).abs() < 20., "{blades:?}");
    assert!((blades[37] - last).abs() < 25., "{blades:?}");
    let shakes: Vec<_> = s
        .events()
        .iter()
        .filter_map(|e| {
            matches!(
                e.kind,
                EventKind::Shake {
                    power: 2.,
                    duration: 80.
                }
            )
            .then_some(e.time)
        })
        .collect();
    assert_eq!(shakes, blades);
}

#[test]
fn meteor_aim_wait_and_landing_use_separate_clocks() {
    let media = crate::media();
    for (vp, drop) in [(0, 1212.), (1, 963.)] {
        for (dir, empty) in [(1, false), (-1, false), (1, true)] {
            let mut s = Session::new(media.clone(), scene(vp, dir, empty)).unwrap();
            s.play_to(300.);
            let rise = s.world().active().unwrap();
            assert_eq!(rise.stage.motion, "145");
            assert_eq!(rise.stage.invincible, vp == 1);
            assert_eq!(rise.limit, if vp == 1 { 750. } else { 1000. });
            let shock = &s.world().objects()[0].track;
            assert_eq!(shock.object, Some(25524));
            assert_eq!(shock.scale, 1.);
            assert_eq!(shock.table.as_ref().unwrap().pause, Some(20.));
            s.play_to(drop + 340.);
            let rain = s.world().active().unwrap();
            assert_eq!(rain.stage.motion, "146");
            assert_eq!(s.world().actor().pose.z, 1000.);
            assert!(rain.hidden);
            let blade = &s.world().objects()[0].track;
            assert_eq!(blade.scale, if vp == 1 { 1.55 } else { 1. });
            assert_eq!(blade.table.as_ref().unwrap().pause, Some(50.));
            s.play_to(drop + 2700.);
            let land = s.world().active().unwrap();
            assert_eq!(land.stage.motion, "147");
            assert_eq!(land.strike().unwrap().scale, 1.);
            assert_eq!(land.table.as_ref().unwrap().pause, Some(60.));
            assert_eq!(s.world().actor().pose.z, 0.);
            s.play_to(6000.);
            let r = s.report();
            assert!((r.motions[2].0 - drop).abs() < 12.);
            check_volley(&s, drop + 51., drop + 1965.);
            assert!((r.motions[3].0 - r.objects[38].0 - 650.).abs() < 5.);
            let recovery = r.end[0].0 - r.motions[3].0;
            assert!((recovery - if empty { 398. } else { 460. }).abs() < 8.);
            // Every short update renews the shake, including the 60 ms
            // landing pause. Native and default playback poll at different
            // rates, so check the cadence of this playback, not a trace count.
            let renewals: Vec<_> = s
                .events()
                .iter()
                .filter_map(|e| {
                    matches!(
                        e.kind,
                        EventKind::Shake {
                            power: 5.,
                            duration: 200.
                        }
                    )
                    .then_some(e.time)
                })
                .collect();
            let step = 19.5 / 4.;
            assert_eq!(renewals.len(), (recovery / step) as usize);
            assert_eq!(renewals[0], r.motions[3].0 + step);
            assert!(renewals.windows(2).all(|pair| pair[1] - pair[0] == step));
            assert_eq!(renewals.last(), Some(&r.end[0].0));
            assert_eq!(
                r.missing,
                [(r.motions[3].0, "voice".into(), "M_CONTROLBLADE_02".into())]
            );
            assert_eq!(r.contacts.is_empty(), empty);
            assert_eq!(r.hits.len(), r.contacts.len());
            assert_eq!(
                r.states.iter().any(|(_, name)| name == "overpower"),
                vp == 1 && !empty
            );
            assert_eq!((r.objects.len(), r.removals.len()), (39, 39));
            assert_eq!((r.effects.len(), r.releases.len()), (2, 2));
            assert_eq!(s.world().screen_shake(), [0., 0.]);
            assert!(!s.press_skill(KEY, vp));
            s.refresh_cooldowns();
            assert!(s.press_skill(KEY, vp));
        }
    }
}

fn ticks(s: &Session) -> Vec<f64> {
    s.events()
        .iter()
        .filter_map(|e| {
            if let EventKind::Write { key, .. } = &e.kind
                && e.skill == PASSIVE
            {
                assert_eq!(key, "attack3");
                Some(e.time)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn meteor_tracking_keeps_the_back_target_and_refreshes_a_single_239_train() {
    let media = crate::media();
    for (dir, empty) in [(1, false), (-1, false), (1, true)] {
        let mut s = Session::new(media.clone(), scene(2, dir, empty)).unwrap();
        s.play_to(950.);
        assert!(s.world().active().is_none());
        s.play_to(1120.);
        let sky = &s.world().objects()[0].track;
        assert_eq!(sky.object, Some(SKY));
        assert_eq!(
            (sky.from.x, sky.from.y),
            (if empty { 793. } else { 713. }, 255.)
        );
        s.play_to(1450.);
        let wave = &s
            .world()
            .objects()
            .iter()
            .find(|o| o.track.object == Some(25951))
            .unwrap()
            .track;
        assert_eq!(wave.table.as_ref().unwrap().pause, Some(20.));
        s.play_to(6500.);
        check_volley(&s, 1053., 3010.);
        let r = s.report();
        assert_eq!(r.contacts.len(), if empty { 0 } else { 44 });
        assert_eq!(ticks(&s).len(), if empty { 0 } else { 11 });
        assert_eq!(r.hits.len(), if empty { 0 } else { 55 });
        assert!(r.hits.iter().all(|(_, id, _, net)| id == "1" && *net == 0));
        assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
        assert!(s.world().timer("meteorRain").is_none());
        let sky: Vec<_> = r
            .hits
            .iter()
            .filter(|h| h.2 == "attack4")
            .map(|h| h.0)
            .collect();
        if !empty {
            assert_eq!(sky.len(), 3);
            assert!((sky[0] - r.objects[0].0 - 305.).abs() < 5., "{sky:?}");
            let expires = s.world().targets()[0].statuses["shock"];
            assert_eq!(expires, sky[2] + 5000.);
            assert!(sky[0] + 13. * 502. < expires && expires < sky[0] + 14. * 502.);
        }
        s.play_to(11000.);
        let train = ticks(&s);
        if empty {
            assert!(train.is_empty());
            continue;
        }
        // 14/15 in the two long captures. Default fixed steps put the
        // fifteenth tick just outside the final 5 s application.
        assert_eq!(train.len(), 14, "{train:?}");
        assert!(train.windows(2).all(|p| (p[1] - p[0] - 502.).abs() < 19.5));
        assert!(!s.world().targets()[0].statuses.contains_key("shock"));
        assert!(train.iter().enumerate().all(|(i, &t)| {
            let offset = t - (sky[0] + i as f64 * 502.);
            (0.0..19.5).contains(&offset)
        }));
        assert!(
            (train[13] - 7847.).abs() < 30.,
            "dir={dir} sky={sky:?} train={train:?}"
        );
        assert_eq!(s.report().hits.len(), 58);
        s.reset();
        s.play_to(2800.);
        assert!(!ticks(&s).is_empty());
        s.reset();
        s.advance(11000.);
        assert!(s.report().hits.is_empty() && s.world().objects().is_empty());
    }
}

#[test]
fn meteor_tracking_does_not_pay_for_an_evaded_or_lost_target() {
    let media = crate::media();
    for (mode, hits) in [("dodge", 0), ("dead", 1), ("resist", 44), ("unlearned", 38)] {
        let mut cfg = scene(2, 1, false);
        match mode {
            "dodge" => cfg.options["targets"][0]["evasion"] = 1.into(),
            "dead" => cfg.options["targets"] = json!([{"x":713,"y":255,"hp":1}]),
            "resist" => cfg.options["targets"][0]["controlImmune"] = true.into(),
            _ => cfg.options["passives"] = json!({"239":0}),
        }
        let mut s = Session::new(media.clone(), cfg).unwrap();
        s.play_to(2150.);
        if mode == "dead" {
            assert_eq!(s.world().targets()[0].hp, 0);
            let next = s
                .world()
                .objects()
                .iter()
                .find(|o| o.track.object == Some(SKY) && o.track.start > 1900.)
                .unwrap();
            assert_eq!(next.track.from.x, 793.);
        }
        s.play_to(11000.);
        let r = s.report();
        assert_eq!((r.contacts.len(), r.hits.len()), (hits, hits), "{mode}");
        assert!(ticks(&s).is_empty());
        assert_eq!(r.objects.len(), if mode == "unlearned" { 38 } else { 44 });
    }
}

#[test]
fn meteor_manual_aim_and_extra_swords_need_the_rain_window_and_passive() {
    let media = crate::media();
    for vp in [0, 1] {
        for level in [0, 14] {
            let mut cfg = scene(vp, 1, true);
            cfg.options["passives"] = json!({"239":level});
            let mut s = Session::new(media.clone(), cfg).unwrap();
            s.play_to(700.);
            s.input("X", true);
            s.input("X", false);
            assert_eq!(s.report().objects.len(), 1);
            s.play_to(1400.);
            s.input("right", true);
            s.play_to(1600.);
            s.input("right", false);
            for ms in [1600., 1950., 2300., 2650.] {
                s.play_to(ms);
                s.input("X", true);
                s.input("X", false);
            }
            assert!(s.world().active().unwrap().value("x") > 650.);
            assert_eq!(s.world().actor().pose.x, 613.);
            s.play_to(6000.);
            let r = s.report();
            for id in [25949, 25951] {
                let extra = r.objects.iter().filter(|o| o.1 == id).count();
                assert_eq!(extra, if level == 0 { 0 } else { 3 });
            }
            assert!(r.hits.is_empty() && s.world().objects().is_empty());
        }
    }
}

#[test]
fn meteor_tracking_uses_the_same_moving_target_for_future_drops() {
    let media = crate::media();
    let mut cfg = scene(2, -1, false);
    let mut moved = Input::new(1500., "target", true);
    moved.params = json!({"id":"1","x":385,"y":255});
    cfg.inputs.push(moved);
    let mut s = Session::new(media, cfg).unwrap();
    s.play_to(2150.);
    let swords: Vec<_> = s
        .world()
        .objects()
        .iter()
        .filter(|o| o.track.object == Some(SKY))
        .map(|o| o.track.from.x)
        .collect();
    assert_eq!(swords, [713., 385.]);
    s.play_to(11000.);
    assert!(s.world().objects().is_empty() && s.world().effects().is_empty());
}
