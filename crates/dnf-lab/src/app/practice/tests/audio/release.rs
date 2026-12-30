//! Empty-stage key trials. K13 W and K16 W began with the gauge at 50 and
//! 52 respectively. Let 310 charge it on the regular clock. After K13 W,
//! K13 Y and K14 R were pressed 9696.1668 and 46161.4495 ms later in the
//! same trial process. These timings schedule input, never sound output.
use super::{Practice, SkillKey, Trial};
use serde_json::Value;

// K70 totem release to the first casting pose on R is 15,287.34 ms.
// For the two awakenings leave the full-charge sound time to decay.
fn press_ms(id: u32) -> usize {
    35_000 + if id == 311 { 15_288 } else { 4100 }
}

pub(super) fn after_idle(game: &mut Practice, id: u32, vp: u32, ms: usize) {
    if ms != 0 {
        game.session.advance(1.);
    }
    if ms == press_ms(id) {
        assert!(game.session.world().flag("infighterAggressive"));
        assert!(game.session.press_skill(SkillKey::new(14, 5, id), vp));
    }
}

pub(super) fn check_after_idle(
    game: &Practice,
    requests: &[Value],
    starts: &[(f64, u32)],
    contacts: &[Value],
    id: u32,
    trial: Trial,
) {
    let press = press_ms(id) as f64;
    assert_eq!(starts, [(press, id)]);
    let transitions = requests
        .iter()
        .filter_map(|r| {
            let event = &r["event"];
            let key = event["key"].as_str().unwrap();
            let time = event["time"].as_f64().unwrap();
            if time < press || key.starts_with("R_INFIGHTER_F_TENSION") {
                assert_eq!(r["started"], true);
                Some((time, key))
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    let mut expected = vec![(35_000., "R_INFIGHTER_F_TENSION")];
    if id == 311 {
        expected.push((press, "R_INFIGHTER_F_TENSION_CAST"));
        assert_eq!(contacts.len(), 2);
        assert!(!game.session.world().flag("infighterAggressive"));
        assert!(
            requests
                .iter()
                .all(|r| r["event"]["time"].as_f64().unwrap() < press + 1000.)
        );
    } else {
        assert_eq!(contacts.is_empty(), trial.empty());
        assert!(game.session.world().flag("infighterAggressive"));
    }
    assert_eq!(transitions, expected);
}

pub(super) fn advance(game: &mut Practice, trial: Trial, ms: usize) {
    if ms != 0 {
        game.session.advance(1.);
    }
    let first = if trial == Trial::K13 { 10_000 } else { 11_000 };
    let Some(elapsed) = ms.checked_sub(first) else {
        return;
    };
    let release = if trial == Trial::K13 { 68 } else { 62 };
    let (id, vp) = match elapsed {
        0 => {
            let w = game.session.world();
            assert_eq!(
                w.var("infighterTension"),
                if trial == Trial::K13 { 5000. } else { 5200. }
            );
            assert!(!w.flag("infighterAggressive"));
            (309, 1)
        }
        t if t == release || t == 9764 || t == 46_219 => {
            game.session.input("A", false);
            return;
        }
        9696 => (315, 0),
        46_161 => (311, 1),
        _ => return,
    };
    if id != 309 {
        assert!(game.session.world().flag("infighterAggressive"));
        assert!(game.session.world().active().is_none());
    }
    assert!(game.session.press_skill(SkillKey::new(14, 5, id), vp));
}

pub(super) fn check(requests: &[Value], starts: &[(f64, u32)], trial: Trial) {
    let expected: &[u32] = match trial {
        Trial::K13 => &[309, 315, 311],
        Trial::K16 => &[309],
        Trial::Empty if starts[0].1 == 311 => &[311],
        Trial::Empty => &[309],
        _ => unreachable!(),
    };
    assert!(
        starts.iter().map(|(_, id)| id).eq(expected.iter()),
        "{starts:?}"
    );
    let events = |key: &str| {
        requests
            .iter()
            .filter(|r| r["started"] == true && r["event"]["key"] == key)
            .map(|r| &r["event"])
            .collect::<Vec<_>>()
    };
    let release = events("R_INFIGHTER_F_TENSION");
    let cast = events("R_INFIGHTER_F_TENSION_CAST");
    assert_eq!(release.len(), usize::from(expected.contains(&309)));
    assert_eq!(cast.len(), usize::from(trial == Trial::K13));
    if expected.contains(&309) {
        let ready = events("INFIGHTER_F_AGGRESSIVE_VIOLENT_CRUSH_READY");
        let main = events("INFIGHTER_F_AGGRESSIVE_VIOLENT_CRUSH");
        let impact = events("INFIGHTER_F_AGGRESSIVE_VIOLENT_CRUSH_IMPACT");
        assert_eq!((ready.len(), main.len(), impact.len()), (1, 1, 1));
        assert_eq!(ready[0]["time"], starts[0].0);
        for cue in [main[0], impact[0], release[0]] {
            assert_eq!(cue["cast"], ready[0]["cast"]);
            assert_eq!(cue["time"], impact[0]["time"]);
        }
        assert!(impact[0]["time"].as_f64().unwrap() > starts[0].0);
    }
    if expected.contains(&311) {
        let red = trial == Trial::K13;
        for (key, active) in [
            ("R_INFIGHTER_F_BRUTAL_COMBINATION_WHOOSH", !red),
            ("INFIGHTER_F_BRUTAL_COMBINATION_FINISH", !red),
            ("RG_INFIGHTER_F_VO_BRUTAL_COMBINATION_03", !red),
            ("INFIGHTER_F_AGGRESSIVE_BRUTAL_COMBINATION_IMPACT_02", red),
            ("INFIGHTER_F_AGGRESSIVE_BRUTAL_COMBINATION_FINISH_L", red),
        ] {
            assert_eq!(events(key).len(), usize::from(active), "{key}");
        }
        if red {
            assert_eq!(cast[0]["skill"]["id"], 311);
            assert_eq!(cast[0]["time"], starts.last().unwrap().0);
        }
    }
}
