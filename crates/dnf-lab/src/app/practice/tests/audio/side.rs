//! K207 and K208 second H presses select a third body motion, not a
//! second skill cast. Each swing uses the next entry in the same group.
use super::Trial;
use serde_json::Value;

pub(super) fn check(requests: &[Value], markers: &[Value], trial: Trial) {
    let extra = matches!(trial, Trial::Extra | Trial::EmptyExtra);
    let swings = 2 + usize::from(extra);
    let stamps = |name: &str| {
        requests
            .iter()
            .filter(|r| r["event"]["skill"]["id"] == 295 && r["event"]["key"] == name)
            .map(|r| {
                assert_eq!(r["started"], true);
                r["event"]["time"].as_f64().unwrap()
            })
            .collect::<Vec<_>>()
    };
    let times = stamps("R_INFIGHTER_F_PUNCH_02");
    let frames = markers
        .iter()
        .filter(|r| r["skill"] == 295 && r["tag"] == "R_INFIGHTER_F_PUNCH_02")
        .map(|r| r["time"].as_f64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(times, frames);
    assert_eq!(times.len(), swings);
    assert!(times.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(stamps("INFIGHTER_F_VO_SIDE_KNUCKLE_01"), [times[0]]);
    assert_eq!(stamps("INFIGHTER_F_VO_SIDE_KNUCKLE_02"), times[2..]);
    let impacts = stamps("R_INFIGHTER_F_PUNCH_HIT_S");
    if trial.empty() {
        assert!(impacts.is_empty());
    } else {
        assert_eq!(impacts.len(), swings);
        for (swing, hit) in times.iter().zip(impacts) {
            assert!((swing - hit).abs() <= 10., "{swing} vs {hit}");
        }
    }
}
