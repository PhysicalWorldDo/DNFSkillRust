//! Summoner casts and local VP selection for units called through Dominion Ring.
use crate::{SkillCatalog, SkillRecord};
use serde_json::Value;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (3, 2) {
            continue;
        }
        for s in &mut p.skills {
            if s.skill == 85 {
                dark_lunacy(s);
            }
            if s.skill == 94 {
                moonshade(s);
            }
            if s.skill == 168 {
                sticky_throw(s);
            }
            if s.skill == 311 {
                ring_options(
                    s,
                    [
                        "支配之环召唤库鲁塔，咆哮后冲锋、横斩。",
                        "保留咆哮、冲锋和横斩。愤怒时的护卫与无敌待证。",
                        "以月蚀巨斧重击替代咆哮，随后冲锋、横斩。愤怒的范围与起点待证。",
                    ],
                );
            }
            if s.skill == 312 {
                rage(s);
            }
            if s.skill == 314 {
                eclipse_fall(s);
            }
            if s.skill == 46 {
                ring_options(
                    s,
                    [
                        "支配之环召唤路易丝，冰针分五次命中。",
                        "支配之环召唤路易丝，常规攻击保留冰针。附加陨石未验证。",
                        "支配之环召唤路易丝，暗雷替代冰针，命中后单独触发感电。",
                    ],
                );
            }
            if s.skill == 47 {
                ring_options(
                    s,
                    [
                        "支配之环召唤伊伽贝拉，激光对同一目标可命中四次。",
                        "保留伊伽贝拉的四次激光判定。分身和七处落雷预警的触发条件待证。",
                        "保留伊伽贝拉的四次激光判定。高密度激光轰击和下级精灵联动待证。",
                    ],
                );
            }
        }
    }
}

fn eclipse_fall(s: &mut SkillRecord) {
    use serde_json::json;
    s.registration.as_mut().unwrap().controls = Some(crate::Controls {
        tags: vec!["普通".into()],
        speed: 100.,
        notes: vec!["拉莫斯落地并就绪后下令，月蚀连续啃噬目标，随后拉莫斯坠落重击。".into()],
        ..Default::default()
    });
    s.cases_schema = crate::CaseSchema::Scenarios;
    s.window_ms = Some(18200);
    s.cases = json!({"scenarios":[{
        "type":"7142 召唤拉莫斯后发动逆月之蚀","until":18200,
        "inputs":[[0,"lead",true],[39,"lead",false],[4700,"follow",true],[4755,"follow",false]],
        "options":{"variant":0,"level":s.level,"dir":1,"x":613,"y":255,"z":0,
            "targets":[{"x":713,"y":255,"mode":"lock"}],"stepMs":4.166667}
    }]});
    s.manifest.as_object_mut().unwrap().remove("trial_state");
    s.manifest["live"] = json!({"key":"3:2:314","level":s.level,"action":116,
    "stages":[
        {"motion":"character/mage/animation/bugfallcastbodycast.ani","rate":100,"ms":794},
        {"motion":"character/mage/animation/bugfallcastbodyshoot.ani","rate":100,"ms":412}
    ]});
}

fn rage(s: &mut SkillRecord) {
    let cast = s.manifest["live"].clone();
    super::variants(
        s,
        [
            "库鲁塔在场时发动咆哮，向前连劈四次再重击。",
            "库鲁塔咆哮后直接重击，省去四次连劈。",
            "锁定范围内的敌人，召唤师保持待机。空场无法下令，瞬移与拉拢待证。",
        ],
        [cast.clone(), cast.clone(), cast],
    );
    for scene in s.cases["scenarios"].as_array_mut().unwrap() {
        scene["inputs"] = serde_json::json!([
            [0, "lead", true],
            [39, "lead", false],
            [3600, "follow", true],
            [3655, "follow", false]
        ]);
        scene["until"] = 10730.into();
    }
}

fn sticky_throw(s: &mut SkillRecord) {
    let mut cast = s.manifest["live"].clone();
    let shot = cast["stages"][1].as_object_mut().unwrap();
    shot.remove("objects");
    // The old splash positions came from a single point-blank hit.
    shot["fx"].as_array_mut().unwrap().retain(|fx| {
        fx["motion"]
            .as_str()
            .unwrap()
            .ends_with("throwglue_shot_bubble.ani")
    });
    super::variants(
        s,
        [
            "向前投掷黏液瓶，在碰撞点或飞行末端爆炸并束缚目标。",
            "抛出大瓶，扩大爆炸范围。最多储存两次，每十五秒恢复一次。",
            "黏附单个目标并持续攻击，首次命中附加失明和减速。",
        ],
        [cast.clone(), cast.clone(), cast],
    );
    s.cases["scenarios"][2]["until"] = 14500.into();
}

fn moonshade(s: &mut SkillRecord) {
    // The short preset uses VP2. Keep the two player motions and
    // construct the field or infection separately in the skill rule.
    let mut launch = s.manifest["live"].clone();
    let stage = launch["stages"][1].as_object_mut().unwrap();
    stage.remove("objects");
    stage.remove("fx");
    super::variants(
        s,
        [
            "在前方产生固定月影，连续爆炸十五次。",
            "感染施放时在场的召唤兽，十五秒内共用三十次追加爆炸。",
            "月影跟随角色，每半秒判定一次，共二十轮。四十五秒内受到的伤害减少15%。",
        ],
        [launch.clone(), launch.clone(), launch],
    );
    for (scene, ms) in s.cases["scenarios"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip([3800, 16480, 12250])
    {
        scene["until"] = ms.into();
    }
}

fn dark_lunacy(s: &mut SkillRecord) {
    // The historical four-round trace is a truncated VP1 cast. Keep
    // the authenticated ring pair and drive the objects from the live unit.
    let mut action = s.manifest["live"][0].clone();
    let stage = action["stages"][0].as_object_mut().unwrap();
    stage.remove("objects");
    stage.remove("fx");
    super::variants(
        s,
        [
            "路易丝在场时施放，黑月驱使她持续攻击。",
            "黑月独立落下六轮陨石，每轮三颗。空场只展开天幕。",
            "路易丝在场时施放。传送与角色保护效果待证。",
        ],
        [action.clone(), action.clone(), action],
    );
    for (i, scene) in s.cases["scenarios"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        scene["until"] = if i == 1 { 13335 } else { 15585 }.into();
    }
}

fn ring_options(s: &mut SkillRecord, notes: [&str; 3]) {
    let c = s.registration.as_mut().unwrap().controls.as_mut().unwrap();
    c.tags = ["普通", "VP1", "VP2"].map(String::from).into();
    c.notes = notes.map(String::from).into();
    c.demo = Some(vec![310; 3]);
    s.window_ms = Some(5850);
    let input = &s.cases["scenarios"][0];
    s.cases["scenarios"] = Value::Array(
        (0..3)
            .map(|v| {
                let mut demo = input.clone();
                demo["until"] = 5850.into();
                demo["options"]["variant"] = v.into();
                demo
            })
            .collect(),
    );
}

#[test]
fn a_member_option_cannot_change_the_ring_cast() {
    use crate::{SkillKey, six_profession_catalog};
    let catalog = six_profession_catalog();
    let ring = catalog.find(SkillKey::new(3, 2, 310)).unwrap();
    let louise = catalog.find(SkillKey::new(3, 2, 46)).unwrap();
    assert_eq!(ring.scenario_count(), 1);
    assert_eq!(louise.scenario_count(), 3);
    louise.check_linked_primary(ring).unwrap();
    let mut other_target = louise.clone();
    other_target.cases["scenarios"][1]["options"]["targets"][0]["x"] = 100.into();
    assert!(other_target.check_linked_primary(ring).is_err());
    let mut other_button = louise.clone();
    other_button.cases["scenarios"][2]["inputs"][0][1] = "B".into();
    assert!(other_button.check_linked_primary(ring).is_err());
}
