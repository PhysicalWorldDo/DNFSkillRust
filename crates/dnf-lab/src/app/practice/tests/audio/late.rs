//! The real practice mixer consumes direct ANI sounds, actor-program
//! callbacks and hit cues together. Check the originating skill to keep
//! a preceding Accel Drive out of the follow-up counts.
use super::Trial;
use serde_json::Value;

pub(super) fn check(id: u32, requests: &[Value], markers: &[Value], trial: Trial) {
    let own: Vec<_> = requests
        .iter()
        .filter(|r| r["event"]["skill"]["id"] == id)
        .collect();
    let red = trial.after315();
    let hits = usize::from(!trial.empty());
    let count = |name: &str| own.iter().filter(|r| r["event"]["key"] == name).count();
    for marker in markers
        .iter()
        .filter(|r| r["skill"] == id && r["kind"] == "play sound")
    {
        let starts = own
            .iter()
            .filter(|r| {
                let e = &r["event"];
                e["key"] == marker["tag"]
                    && e["cast"] == marker["cast"]
                    && e["time"] == marker["time"]
            })
            .count();
        // Only these two direct groups have an explicit silent slot.
        let optional = matches!(
            marker["tag"].as_str(),
            Some("R_INFIGHTER_F_VO_DIVINE_CRUSH" | "RG_INFIGHTER_F_VO_ARDERE_VEHEMENS_02")
        );
        assert!(
            starts == 1 || (starts == 0 && optional),
            "{id} {marker} {starts}"
        );
    }
    if trial.empty() || id == 299 {
        assert!(
            own.iter()
                .all(|r| !r["event"]["key"].as_str().unwrap().contains("_HIT_"))
        );
    }
    match id {
        297 => {
            assert_eq!(
                count("R_INFIGHTER_F_AGGRESIVE_DIVEIN_CRUSH"),
                usize::from(red)
            );
            assert_eq!(count("R_INFIGHTER_F_DIVEIN_CRUSH"), usize::from(!red));
            assert_eq!(count("R_INFIGHTER_F_TENSION_CAST"), 0);
        }
        298 => {
            assert_eq!(count("R_INFIGHTER_F_FAKE_TWIST"), 1);
            assert_eq!(count("R_INFIGHTER_F_PUNCH_HIT_S"), hits);
        }
        299 => {
            assert_eq!(own.len(), 3);
            assert_eq!(count("R_INFIGHTER_F_BODY_SPIRIT_BECOME_ONE"), 1);
            assert_eq!(count("BUFF_ICON_SET"), 1);
            let icon = own
                .iter()
                .find(|r| r["event"]["key"] == "BUFF_ICON_SET")
                .unwrap();
            assert_eq!(icon["event"]["file"], "sounds/effect/magic/buff_icon.ogg");
            assert!(
                own.iter()
                    .all(|r| { r["started"] == true && r["output_frame"] == icon["output_frame"] })
            );
        }
        300 => {
            assert_eq!(
                count("R_INFIGHTER_F_MASS_PISTOL_SHOT"),
                if red { 0 } else { hits }
            );
            assert_eq!(
                count("R_INFIGHTER_F_AGGRESSIVE_MASS_PISTOL_SHOT"),
                usize::from(red)
            );
        }
        301 => {
            assert_eq!(count("R_INFIGHTER_F_BLOW_SHOT"), 2);
            assert_eq!(count("INFIGHTER_F_BLOW_SHOT_FINISH"), 1);
        }
        307 => {
            assert_eq!(count("INFIGHTER_F_IMPERIUM_RAGE_DASH"), 1);
            assert_eq!(count("R_INFIGHTER_F_IMPERIUM_RAGE_PUNCH"), 6);
            assert_eq!(count("INFIGHTER_F_IMPERIUM_RAGE_FINISH"), 1);
        }
        313 => {
            let explosion = if red {
                "INFIGHTER_F_AGGRESSIVE_ARDERE_VEHEMENS_EXP"
            } else {
                "INFIGHTER_F_ARDERE_VEHEMENS_EXP"
            };
            assert_eq!(count(explosion), 1);
            assert_eq!(
                count("R_IINFIGHTER_F_ARDERE_VEHEMENS_HIT"),
                if red { 0 } else { hits }
            );
            // Limits may suppress a repeated sample after its request.
            // Every object impact still originates on the object's clock.
            let multihit = if red {
                "R_INFIGHTER_F_PUNCH_HIT_L"
            } else {
                "R_INFIGHTER_F_PUNCH_HIT_S"
            };
            let object_hits = own
                .iter()
                .filter(|r| r["event"]["entity"] != 0 && r["event"]["key"] == multihit)
                .count();
            // SKL multi-hit entries distinguish 109139853 (20 × 90 ms)
            // from 109139854 (10 × 170 ms) before their own hit stops.
            let pulses = if red { 10 } else { 20 };
            assert_eq!(object_hits, pulses * hits);
        }
        _ => unreachable!(),
    }
}
