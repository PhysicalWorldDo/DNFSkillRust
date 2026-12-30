//! Check resolved mixer requests, including the common hit cue from the
//! linked Mass Pistol. A missed dash has a distinct ending animation.
use super::Trial;
use serde_json::Value;

pub(super) fn check(requests: &[Value], vp: u32, trial: Trial) {
    let active = trial.after315();
    let landed = !trial.empty();
    let keys: Vec<_> = requests
        .iter()
        .filter(|r| r["event"]["skill"]["id"] == 305 && r["started"] == true)
        .map(|r| r["event"]["key"].as_str().unwrap())
        .collect();
    let prefix = if active { "AGGRESSIVE_" } else { "" };
    let effect = |suffix| format!("INFIGHTER_F_{prefix}GIGANTIC_CANNON_{suffix}");
    for suffix in ["CAST", "PUNCH_01", "PUNCH_02"] {
        let key = effect(suffix);
        assert_eq!(keys.iter().filter(|k| **k == key).count(), 1, "{keys:?}");
    }
    assert_eq!(keys.contains(&effect("IMPACT").as_str()), landed);
    let voice = if active {
        "RG_INFIGHTER_F_VO_TENSION_GIGANTIC_CANNON_01"
    } else {
        "RG_INFIGHTER_F_VO_GIGANTIC_CANNON_01"
    };
    assert!(keys.contains(&voice), "{keys:?}");
    let wave = match (active, vp) {
        (false, 2) => "R_INFIGHTER_F_PUNCH_HIT_XL",
        (false, _) => "R_INFIGHTER_F_PUNCH_HIT_M",
        (true, 2) => "R_INFIGHTER_F_AGGRESSIVE_GIGANTIC_CANNON_HIT",
        (true, _) => "R_INFIGHTER_F_PUNCH_HIT_L",
    };
    assert_eq!(keys.contains(&wave), landed, "{keys:?}");
    let linked: Vec<_> = requests
        .iter()
        .filter(|r| r["event"]["key"] == "FG_HIT_01")
        .collect();
    assert_eq!(linked.len(), usize::from(landed && vp == 2));
    if let [cue] = linked.as_slice() {
        let event = &cue["event"];
        assert_eq!(cue["started"], true);
        assert_eq!(event["skill"]["id"], 300);
        assert_eq!(event["file"], "sounds/char/priest/effect/fg_hit_01.ogg");
        let impact = requests.iter().find(|r| r["event"]["key"] == wave).unwrap();
        assert_ne!(event["entity"], 0);
        assert_eq!(event["entity"], impact["event"]["entity"]);
        assert!(event["time"].as_f64().unwrap() > impact["event"]["time"].as_f64().unwrap());
    }
}
