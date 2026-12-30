//! GOB201 and GOB202 both reached the throw. One PLAYTAG branch has a
//! silent second slot. Neither recording identifies the program by PCM.
//! Use controlled seeds to exercise both branches here.
use super::Trial;
use serde_json::Value;

pub(super) fn check(requests: &[Value], markers: &[Value], trial: Trial) {
    let own: Vec<_> = requests
        .iter()
        .filter(|r| r["event"]["skill"]["id"] == 291)
        .map(|r| {
            assert_eq!(r["started"], true);
            let e = &r["event"];
            (e["actual"].as_str().unwrap(), e["time"].as_f64().unwrap())
        })
        .collect();
    assert_eq!(own[0].0, "INFIGHTER_F_GRAB_BLOW_GRAB");
    if !matches!(trial, Trial::GoblinA | Trial::GoblinB) {
        // Empty stage or ungrabbable bag, including a previous 315.
        assert_eq!(own.len(), 1, "{own:?}");
        return;
    }
    let one = |name: &str| {
        let mut events = own.iter().filter(|(k, _)| *k == name);
        let at = events
            .next()
            .unwrap_or_else(|| panic!("missing {name} in {own:?}"))
            .1;
        assert!(events.next().is_none());
        at
    };
    let offset = |name: &str| {
        let mut marks = markers.iter().filter(|r| r["tag"] == name);
        let at = marks.next().unwrap()["time"].as_f64().unwrap();
        assert!(marks.next().is_none());
        at
    };
    let begin = offset("GrabBlowGrabSound");
    let upper = one("INFIGHTER_F_GRAB_BLOW_UPPER");
    let finish = one("INFIGHTER_F_GRAB_BLOW_THROW");
    assert!(own[0].1 < begin && begin < upper && upper < finish);
    assert_eq!(finish, offset("GrabBlowFinishSound"));
    let actors: Vec<_> = own
        .iter()
        .copied()
        .filter(|(k, _)| k.contains("_VO_"))
        .collect();
    if trial == Trial::GoblinA {
        assert_eq!(actors, [("INFIGHTER_F_VO_GRAB_BLOW_01_A", begin)]);
    } else {
        assert_eq!(
            actors,
            [
                ("INFIGHTER_F_VO_GRAB_BLOW_01_B", begin),
                ("INFIGHTER_F_VO_GRAB_BLOW_02_B", finish),
            ]
        );
    }
    let impacts: Vec<_> = own
        .iter()
        .filter_map(|(k, t)| k.contains("_HIT_").then_some(*t))
        .collect();
    assert_eq!(impacts, [upper, finish]);
}
