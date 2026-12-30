//! Practice variants for the male Ranger.
use super::variants;
use crate::{SkillCatalog, SkillRecord};
use serde_json::json;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (2, 1) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                272 => wipe_out(s),
                258 => deadly_approach(s),
                127 => fast_draw(s),
                104 => suppressing_fire(s),
                72 => multi_headshot(s),
                9 => wild_shot(s),
                15 => moving_shot(s),
                _ => {}
            }
        }
    }
}

fn wild_shot(s: &mut SkillRecord) {
    // Use one continuing attack. The animation changes several times
    // without installing a new slot or resetting the shot count.
    let routes = [0, 1, 2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let speed = if v == 1 { 639. } else { 178.9 };
        let mut hit = row["stages"][0]["attacks"][0].clone();
        hit["at"] = json!(0.);
        hit.as_object_mut().unwrap().remove("end");
        row["stages"] = json!([{
            "motion":format!("{GUNNER}/randomshoot_1.ani"),"rate":speed,"attacks":[hit]
        }]);
        row
    });
    variants(
        s,
        [
            "连续射击30次，连按普通攻击加速，跳跃键提前结束。",
            "起手即高速射击，跳跃键提前结束。",
            "连续射击30次，连按普通攻击加速，跳跃键提前结束。",
        ],
        routes,
    );
    for scene in s.cases["scenarios"].as_array_mut().unwrap() {
        scene["until"] = json!(3900);
    }
    s.registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap()
        .selected = 1;
}

fn moving_shot(s: &mut SkillRecord) {
    s.registration.as_mut().unwrap().controls = Some(crate::Controls {
        speed: 281.2,
        ..Default::default()
    });
    s.cases_schema = crate::CaseSchema::Scenarios;
    s.window_ms = Some(3800);
    s.cases = json!({"scenarios":[{
        "type":"7142 移动射击",
        "inputs":[[0,"A",true],[45,"A",false]],
        "options":{"variant":0,"level":s.level,"dir":1,"x":613,"y":255,"z":0,
            "targets":[{"x":713,"y":255,"mode":"lock"}],"stepMs":4.166667},
        "until":3800
    }]});
    s.manifest.as_object_mut().unwrap().remove("trial_state");
    let route = json!({
        "key":"2:1:15","action":35,"level":s.level,
        "stages":[{"motion":format!("{GUNNER}/walkshootreadystay.ani"),"rate":281.2,"ms":5250}]
    });
    variants(
        s,
        [
            "方向键移动，连按 X 双枪射击，Z 转身，C 结束。",
            "自动连续射击 45 发，方向键移动，Z 转身，C 结束。",
            "双枪弹速提高，方向键移动，连按 X 射击，Z 转身，C 结束。",
        ],
        [route.clone(), route.clone(), route],
    );
    for v in [0, 2] {
        let inputs = s.cases["scenarios"][v]["inputs"].as_array_mut().unwrap();
        for n in 1..=23 {
            let t = n * 130;
            inputs.extend([json!([t, "X", true]), json!([t + 35, "X", false])]);
        }
    }
}

fn multi_headshot(s: &mut SkillRecord) {
    let phase = |name: &str, rate: f64, ms: u32| {
        json!({
            "motion":format!("{GUNNER}/multiheadshot{name}.ani"),"rate":rate,"ms":ms
        })
    };
    let ready = phase("ready", 170.4, 315);
    let shoot = phase("shoot2", 170.4, 340);
    let end = phase("finish", 170.4, 176);
    let mut routes = [0, 1, 2].map(|_| s.manifest["live"].clone());
    routes[0]["stages"] = json!([ready, shoot, end]);
    routes[1]["stages"] = json!([
        ready,
        phase("shoot2", 161.88, 137),
        phase("shoot3", 170.4, 129),
        phase("shoot1", 170.4, 129),
        phase("shoot4", 170.4, 129),
        shoot,
        phase("lastattack", 161.88, 357),
        end
    ]);
    routes[2]["stages"] = json!([shoot, end]);
    variants(
        s,
        [
            "按方向键指定射击方向，最多连续射击五次。",
            "自动向四个方向举枪，最后一击集中结算。",
            "省略准备动作，立即向周围射击。",
        ],
        routes,
    );
    for scene in s.cases["scenarios"].as_array_mut().unwrap() {
        scene["until"] = json!(2100);
    }
}

fn suppressing_fire(s: &mut SkillRecord) {
    // The original route was captured with the five-shot VP selected.
    let mut routes = [0, 1, 2].map(|_| s.manifest["live"].clone());
    for (v, rate, start, burst, end) in [(0, 119.28, 334, 1260, 531), (1, 155.064, 255, 970, 408)] {
        let blow = json!({"motion":format!("character/gunner/effect/animation/suppressingfire/02_loop/suppressingfire_blow001.ani"),
            "pos":[0,0,98],"depth":1,"target":true,"on_hit":true});
        routes[v]["stages"] = json!([
            {"motion":format!("{GUNNER}/suppressingfire_start_body.ani"),"ms":start,"rate":rate},
            {"motion":format!("{GUNNER}/suppressingfire_loop_body.ani"),"ms":burst,"rate":rate,
                "attacks":[{"slot":"28"}],"fx":[blow]},
            {"motion":format!("{GUNNER}/suppressingfire_finish_body.ani"),"ms":end,"rate":rate,
                "attacks":[{"slot":"32"}],"fx":[blow]}
        ]);
    }
    variants(
        s,
        [
            "向前连射二十次再终结，连射时按 X 加速，C 提前结束。",
            "缩短起手和收招，连射时按 X 加速，C 提前结束。",
            "连续五次射击，每次起手可用方向键移动，C 提前结束。",
        ],
        routes,
    );
    s.registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap()
        .selected = 2;
    for scene in s.cases["scenarios"].as_array_mut().unwrap() {
        scene["until"] = json!(2680);
    }
}

fn fast_draw(s: &mut SkillRecord) {
    // The talisman route uses a single long motion for each six-shot
    // sequence. The other forms restart the hand motion for every shot.
    let mut routes = [0, 1, 2].map(|_| s.manifest["live"].clone());
    for (v, volleys) in [(0, 4), (2, 2)] {
        let phase = |pose: &str, ms: u32| {
            json!({
                "motion":format!("{GUNNER}/fastdraw_body_{pose}.ani"),"rate":144.84,"ms":ms
            })
        };
        let mut stages = Vec::new();
        for hand in 0..volleys {
            let turn = match hand {
                0 => "lefthandstart",
                2 => "lefthandturn",
                _ => "righthandtrun",
            };
            let mut windup = phase(turn, if hand == 0 { 103 } else { 73 });
            windup["attacks"] = json!([{"slot":"38","stagger":1,"pause":1}]);
            stages.push(windup);
            // Preserve the ~328 ms hand cycle when the six repeated
            // shots land on 54 ms update boundaries.
            let shot = if hand % 2 == 0 {
                "lefthandshot"
            } else {
                "righthandshot"
            };
            stages.extend(std::iter::repeat_n(phase(shot, 54), 5));
            stages.push(phase(shot, 58));
        }
        stages.push(phase("righthandend", 73));
        routes[v]["stages"] = json!(stages);
    }
    variants(
        s,
        [
            "交替使用双枪射击四轮，每轮六发，按 X 加速。",
            "快速射击三轮，每轮六发。",
            "双枪各射击一轮，每轮造成六次范围伤害，按 X 加速。",
        ],
        routes,
    );
    s.registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap()
        .selected = 1;
    for scene in s.cases["scenarios"].as_array_mut().unwrap() {
        scene["until"] = json!(2300);
    }
}

fn deadly_approach(s: &mut SkillRecord) {
    let mut routes = [0, 1, 2].map(|_| s.manifest["live"].clone());
    // VP1's first collision frame uses the original box. The expanded
    // volume appears from frame 1 onwards, even on a rear miss.
    for round in routes[1]["stages"][1]["objects"].as_array_mut().unwrap() {
        for frame in round["attacks"][0]["windows"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .skip(1)
        {
            for area in frame[1].as_array_mut().unwrap() {
                for dim in area.as_array_mut().unwrap() {
                    *dim = json!(dim.as_f64().unwrap() * 1.3);
                }
            }
        }
    }
    variants(
        s,
        [
            "向前跃起并回身射击三次，起手按前方向键可跃得更远。",
            "空中三次射击的攻击范围扩大。",
            "向前跃起并回身射击三次，落地后可衔接近身技能。",
        ],
        routes,
    );
    s.registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap()
        .selected = 2;
}

fn wipe_out(s: &mut SkillRecord) {
    let mut routes = [0, 1, 2].map(|_| s.manifest["live"].clone());
    for v in [0, 2] {
        // The stone has an overlap event but never a damage summary.
        let objects = &mut routes[v]["stages"][0]["objects"];
        objects[0]["attacks"] = json!([]);
        if v == 2 {
            // The wave starts at the same forward offset in both forms.
            for attack in objects[2]["attacks"].as_array_mut().unwrap() {
                attack["box"] = json!([90., -75., 0., 652.5, 217.5, 290.]);
            }
        }
    }
    let dust = |name: &str, depth: i32| {
        json!({
            "motion":format!("character/gunner/effect/animation/wipeout/talisman/{name}.ani"),
            "pos":[0,depth,0],"depth":depth,"at":55.
        })
    };
    routes[1]["stages"] = json!([{
        "motion":format!("{GUNNER}/wipeouttalisman_body.ani"),"rate":170.4,"ms":567,
        "fx":[dust("dustfront_14",1),dust("dustbottom_00",-1)],
        "objects":[{"id":109080843,"at":57.,"ms":1355.,"pos":[0,0,3],"scale":1.14,
            "motion":"passiveobject/character/gunner/animation/wipeout/talisman/shotfront_10.ani"}]
    }]);
    variants(
        s,
        [
            "向前射击，连续命中七次。",
            "起手接触目标时短暂停顿，向周围射击十四次。",
            "扩大前方射击范围，连续命中七次。",
        ],
        routes,
    );
}

const GUNNER: &str = "character/gunner/animation";
