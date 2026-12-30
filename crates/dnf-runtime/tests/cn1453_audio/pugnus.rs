//! The 316 program binds four voice markers to one choice per cast.
//! A has two independent takes on its second line. No seed or frequency
//! is attributed to a particular trial recording.
use super::{Arc, EventKind, Media, Scenario, Session, SkillKey};
use serde_json::json;
use std::collections::BTreeSet;

#[test]
fn both_pugnus_actors_and_the_two_nested_second_lines_are_reachable() {
    let media = Arc::new(Media::embedded().unwrap());
    let skill = SkillKey::new(14, 5, 316);
    for charged in [false, true] {
        let mut seen = BTreeSet::new();
        for seed in [0, 2, 7, 233, 1000, 20261220] {
            let mut scene = Scenario::new(skill, 0).unwrap();
            scene.options["seed"] = json!(seed);
            scene.options["targets"] = json!([]);
            let mut session = Session::new(Arc::clone(&media), scene).unwrap();
            if charged {
                session.advance(39_100.);
            }
            assert_eq!(session.world().flag("infighterAggressive"), charged);
            assert!(session.press_skill(skill, 0));
            session.advance(8500.);
            let mut takes = Vec::new();
            for event in session.events() {
                let EventKind::Voice { key, actual, .. } = &event.kind else {
                    continue;
                };
                let Some(line) = key.strip_prefix("RG_INFIGHTER_F_VO_TENSION_PUGNUS_VOLUNTATIS_")
                else {
                    continue;
                };
                let take = actual
                    .strip_prefix("INFIGHTER_F_VO_TENSION_PUGNUS_VOLUNTATIS_")
                    .unwrap();
                assert_eq!(take.split_once('_').unwrap().0, line);
                takes.push(take);
            }
            let second = match takes.as_slice() {
                ["01_A", take @ ("02_1_A" | "02_2_A"), "03_A", "04_A"] => *take,
                ["01_B", "02_B", "03_B", "04_B"] => "02_B",
                _ => panic!("mixed or incomplete program for {seed}: {takes:?}"),
            };
            seen.insert(second.to_owned());
        }
        assert!(
            seen.iter()
                .map(String::as_str)
                .eq(["02_1_A", "02_2_A", "02_B"]),
            "{seen:?}"
        );
    }
}
