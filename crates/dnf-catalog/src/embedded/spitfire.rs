//! Male Spitfire practice routes.
use crate::{SkillCatalog, SkillRecord};
use serde_json::json;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (2, 4) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                403 => maxwell(s),
                402 => returned_sniper(s),
                261 => overcharge(s),
                118 => smart_grenade(s),
                116 => super_nova(s),
                115 => danger_close(s),
                109 => buster(s),
                103 => gravity(s),
                77 => c4(s),
                70 => {
                    s.window_ms = Some(8200);
                    s.cases["scenarios"][0]["until"] = json!(8200);
                }
                53 => napalm(s),
                1 | 2 | 52 => ammunition(s),
                _ => {}
            }
        }
    }
}

fn overcharge(s: &mut SkillRecord) {
    s.registration.as_mut().unwrap().controls = Some(crate::Controls {
        tags: vec!["普通".into()],
        notes: vec!["起手后按方向装填，左火、右冰、上光、下无属性。".into()],
        speed: 100.,
        ..Default::default()
    });
    s.cases_schema = crate::CaseSchema::Scenarios;
    s.window_ms = Some(1100);
    s.cases = json!({"scenarios":[{
        "type":"7142 超负荷装填",
        "inputs":[[0,"A",true],[55,"A",false],[253,"right",true],[274,"right",false]],
        "options":{"variant":0,"level":s.level,"dir":1,"x":613,"y":255,"z":0,
            "targets":[{"x":713,"y":255,"mode":"lock"}],"stepMs":4.166667},
        "until":1100
    }]});
    s.manifest.as_object_mut().unwrap().remove("trial_state");
    s.manifest["live"] = json!({"key":"2:4:261","level":s.level,"action":104,
        "stages":[{"motion":"character/gunner/animation/buff.ani","rate":361.8,"ms":4000}]});
}

fn super_nova(s: &mut SkillRecord) {
    let unit = &mut s.manifest["live"]["stages"][0]["objects"][0];
    let scale = 0.983146071;
    unit["ms"] = json!(4355);
    unit["fx"][0]["scale"] = json!(scale);
    unit["fx"][1]["ms"] = json!(1500);
    unit["fx"].as_array_mut().unwrap().push(json!({
        "motion":"passiveobject/character/gunner/animation/supernova/end/explosionend_hemisphere01.ani",
        "at":3196,"ms":1159,"follow":true,"rate":100,"scale":scale
    }));
    let burn = &mut unit["attacks"][1];
    burn["end"] = json!(3196);
    burn["pulses"] = json!(15);
    burn["interval"] = json!(102);
    s.window_ms = Some(8000);
    s.cases["scenarios"][0]["until"] = json!(8000);
}

fn napalm(s: &mut SkillRecord) {
    use super::variants;
    let base = &s.manifest["live"];
    let route = |vp: u32| {
        let mut value = base.clone();
        let shot = &mut value["stages"][1];
        let shots = shot["objects"].as_array_mut().unwrap();
        let dir = "passiveobject/character/gunner/animation/napalmbombrenewal";
        if vp == 2 {
            shots[0]["motion"] = json!(format!("{dir}/napalm_bullet_fire01.ani"));
            shots[1]["motion"] = json!(format!("{dir}/vp/napalmbombcpexplosion_02.ani"));
            shots[1]["attacks"] = json!([]);
            shots[1]["ms"] = json!(1500);
        } else {
            shots[1]["ms"] = json!(900);
            shots[1]["attacks"][0]["pause"] = json!(50);
        }
        shots[1]["scale"] = json!(if vp == 1 { 1.56 } else { 1.2 });
        if vp != 1 {
            let (start, duration) = if vp == 0 {
                ("napalm_floora_normal01", 3560)
            } else {
                ("vp/napalmbombvpfloorstart_00", 2500)
            };
            shots.push(json!({
                "id":26306, "at":443, "pos":[252,0,0], "ms":duration,
                "motion":format!("{dir}/{start}.ani"),"rate":100
            }));
        }
        if vp == 2 {
            let dir = "character/gunner/effect/animation/napalmbomb";
            shot["fx"] = json!([
                {"at":443,"pos":[252,0,0],"ms":1100,"depth":2,
                 "motion":format!("{dir}/napalmbombcpexplosionfloor_00.ani")},
                {"at":444,"pos":[252,0,0],"ms":780,"depth":2,
                 "motion":format!("{dir}/napalmbombvpsmoke_28.ani")}
            ]);
        }
        value
    };
    let routes = [route(0), route(1), route(2)];
    s.window_ms = Some(5300);
    s.cases["scenarios"][0]["until"] = json!(5300);
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    variants(
        s,
        [
            "爆炸后持续灼烧",
            "扩大爆炸范围，无地面灼烧",
            "落地留下十段灼烧",
        ],
        routes,
    );
}

fn c4(s: &mut SkillRecord) {
    use super::variants;
    let base = s.manifest["live"].clone();
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    s.window_ms = Some(11400);
    s.cases["scenarios"][0]["until"] = json!(11400);
    variants(
        s,
        [
            "命中后附着，再按引爆或等待自动引爆",
            "命中后立即引爆",
            "可连续使用两次，附着后再按引爆",
        ],
        [base.clone(), base.clone(), base],
    );
}

fn gravity(s: &mut SkillRecord) {
    use super::variants;
    let route = |vp: u32| {
        let mut value = s.manifest["live"].clone();
        let unit = &mut value["stages"][0]["objects"][0];
        let (span, pulses, scale, tail) = match vp {
            1 => (1500, 15, 1.56, 615),
            2 => (6000, 1, 1.2, 1320),
            _ => (3000, 30, 1.2, 615),
        };
        let start = 770;
        let finish = start + span;
        unit["ms"] = json!(finish + tail);
        let dir = "passiveobject/character/gunner/animation/grenadegravity";
        let layers = unit["fx"].as_array_mut().unwrap();
        layers[1]["scale"] = json!(scale);
        layers[2]["scale"] = json!(scale);
        layers[2]["at"] = json!(start);
        layers[2]["ms"] = json!(span);
        let (front, back, delay) = if vp == 2 {
            layers[2]["motion"] = json!(format!("{dir}/vp/grenadegravityvploop_01.ani"));
            (
                "vp/grenadegravityvpexplosion_02",
                "vp/grenadegravityvpexplosionfloor_00",
                120,
            )
        } else {
            (
                "03_finish/grenadegravity_finish_front",
                "03_finish/grenadegravity_finish_background",
                0,
            )
        };
        for (name, depth) in [(front, 2), (back, 1)] {
            layers.push(json!({"motion":format!("{dir}/{name}.ani"),"depth":depth,
                "scale":scale,"rate":100,"at":finish,"ms":tail,"follow":true}));
        }
        let attack = "passiveobject/character/gunner/attackinfo/gravitygrenade";
        unit["attacks"] = json!([
            {"at":start,"end":finish,"slot":format!("{attack}.atk"),
             "box":[-165.*scale,-60.*scale,0.,330.*scale,120.*scale,100.*scale],
             "pulses":pulses,"interval":100,"stagger":10},
            {"at":finish+delay,"end":finish+535,"slot":format!("{attack}exp.atk"),
             "box":[-165.*scale,-165.*scale,0.,330.*scale,330.*scale,200.*scale]}
        ]);
        value
    };
    let routes = [route(0), route(1), route(2)];
    s.window_ms = Some(8500);
    s.cases["scenarios"][0]["until"] = json!(8500);
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    variants(
        s,
        [
            "持续攻击三秒后爆炸",
            "扩大范围，缩短持续时间",
            "持续六秒，最后一次爆炸结算",
        ],
        routes,
    );
}

fn buster(s: &mut SkillRecord) {
    use super::variants;
    let camouflage = s.manifest["live"].clone();
    let mut normal = camouflage.clone();
    normal["stages"][0]["fx"]
        .as_array_mut()
        .unwrap()
        .retain(|f| !f["motion"].as_str().unwrap_or_default().contains("/vp/"));
    let mut sniper = normal.clone();
    sniper["stages"] = json!([{
        "motion":"character/gunner/animation/bustershootsnipingcasting.ani",
        "rate":186.7,"ms":327,
        "objects":[{
            "id":109082145,"at":6,"ms":1035,"pos":[0,5,0],
            "motion":"passiveobject/character/gunner/animation/bustershootbomb/newbuster/105lvmusket_buster_bullet_eternalbusters_18.ani",
            "attacks":[{"slot":"passiveobject/character/gunner/attackinfo/bustershootbomb.atk",
                "at":280,"end":430,"pause":50,"box":[-175,-40,-10,350,80,200]}]
        }]
    }]);
    variants(
        s,
        [
            "向前聚合射击",
            "锁定敌人，可在普通射击中施放",
            "聚合射击时进入伪装",
        ],
        [normal, sniper, camouflage],
    );
}

fn danger_close(s: &mut SkillRecord) {
    use super::variants;
    let mut call = s.manifest["live"].clone();
    // The artillery controller deploys after aiming. A partial imported
    // volley would otherwise spawn in addition to the ten live shells.
    call["stages"][0]["objects"] = json!([]);
    let mut side = call.clone();
    let dir = "passiveobject/character/gunner/animation/dangerclose/vp";
    side["stages"] = json!([
        {"motion":"character/gunner/animation/dangerclosevpready.ani","rate":120.6,"ms":296},
        {"motion":"character/gunner/animation/dangerclosevpshoot.ani","rate":120.6,"ms":184,
         "fx":[{"motion":format!("{dir}/dangerclosevpsidefloor_32.ani"),"at":0,"ms":1920,"rate":100,"depth":2}],
         "objects":[{"id":109130428,"motion":format!("{dir}/dangerclosevpside_102.ani"),
             "at":0,"rate":100,"ms":2050,"attacks":[{
                 "at":200,"end":740,"pause":10,"slot":"passiveobject/character/gunner/attackinfo/dangercloseground.atk"
             }]}]}
    ]);
    s.window_ms = Some(4500);
    s.cases["scenarios"][0]["until"] = json!(4500);
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    variants(
        s,
        [
            "指定区域落下十发炮弹",
            "锁定目标快速炮击",
            "向前方呼叫侧向火力",
        ],
        [call.clone(), call, side],
    );
}

fn smart_grenade(s: &mut SkillRecord) {
    use super::variants;
    let mut base = s.manifest["live"].clone();
    base["stages"][0]["objects"] = json!([]);
    base["stages"][0]["ms"] = json!(128);
    let mut field = base.clone();
    let dir = "passiveobject/character/gunner/animation/g-38arg/vp/g-38argvp2";
    let atk = "passiveobject/character/gunner/attackinfo/g38argvp2";
    field["stages"] = json!([{
        "motion":"character/gunner/animation/g-38argvp2_body.ani","ms":398,"rate":186.7,
        "fx":[
            {"motion":format!("{dir}floor_02.ani"),"depth":-1,"at":9,"ms":2810,"rate":100},
            {"motion":format!("{dir}front_00.ani"),"depth":2,"at":11,"ms":3990,"rate":100}
        ],
        "objects":[{
            "id":109131933,"motion":format!("{dir}back_00.ani"),"ms":3990,"at":10,"rate":100,
            "attacks":[
                {"at":785,"end":2070,"slot":format!("{atk}attack.atk"),"pulses":13,"interval":100,
                 "box":[-102,-100,-50,702,200,337]},
                {"at":2340,"end":2640,"slot":format!("{atk}finish.atk"),"pause":1,
                 "box":[-138,-115,-5,760,230,320]}
            ]
        }]
    }]);
    s.window_ms = Some(7200);
    s.cases["scenarios"][0]["until"] = json!(7200);
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    variants(
        s,
        [
            "附着后随普通攻击追击",
            "附着后自动引爆",
            "范围攻击十三次后引爆",
        ],
        [base.clone(), base, field],
    );
    let inputs = s.cases["scenarios"][0]["inputs"].as_array_mut().unwrap();
    for i in 0..12 {
        let t = 1200 + i * 355;
        inputs.extend([json!([t, "X", true]), json!([t + 4, "X", false])]);
    }
}

fn returned_sniper(s: &mut SkillRecord) {
    use super::variants;
    let dir = "passiveobject/character/gunner/animation/returnedsniper";
    let base = &s.manifest["live"];
    let scope = |single: bool| {
        let mut v = base.clone();
        let start = if single {
            "talisman/returnedsnipertalismanstart_00"
        } else {
            "scope_00"
        };
        let wait = if single { 4050 } else { 20000 };
        v["stages"][0]["ms"] = json!(198);
        v["stages"][0]["objects"] = json!([{
            "id":109083378,"at":9,"ms":wait+1000,"pos":[0,-140,0],
            "motion":format!("{dir}/scope/{start}.ani"),"rate":100
        }]);
        v["stages"][1]["ms"] = json!(wait);
        v
    };
    let mut flare = base.clone();
    flare["stages"] = json!([{
        "motion":"character/gunner/animation/returnedsnipervpbodyshoot_body.ani",
        "rate":186.7,"ms":383,
        "fx":[{"at":159,"pos":[0,1,0],"motion":"character/gunner/effect/animation/returnedsniper/vp/body/returnedsnipervpbodyflaretrail_00.ani","ms":921,"rate":100}],
        "objects":[{
            "id":109131986,"ms":2000,"at":162,"pos":[100,1,111],
            "motion":format!("{dir}/vp/laser/returnedsnipervpsublasersight_00.ani"),"rate":100
        }]
    }]);
    let routes = [scope(false), scope(true), flare];
    s.window_ms = Some(5400);
    s.cases["scenarios"][0]["until"] = json!(5400);
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    variants(
        s,
        [
            "方向瞄准，X 逐发射击，再按技能键连射剩余子弹，跳跃键收枪",
            "方向瞄准，按 X 发射一枚大范围狙击弹，跳跃键收枪",
            "发射信号弹，标记目标后连续四击",
        ],
        routes,
    );
    s.cases["scenarios"][0]["inputs"] = json!([
        [0, "A", true],
        [55, "A", false],
        [1670, "A", true],
        [1886, "A", false]
    ]);
    s.cases["scenarios"][1]["inputs"] = json!([
        [0, "A", true],
        [55, "A", false],
        [1680, "X", true],
        [1784, "X", false]
    ]);
}

fn maxwell(s: &mut SkillRecord) {
    use super::variants;
    let base = &s.manifest["live"];
    let field = |scale: f64, ms: u32| {
        let mut v = base.clone();
        let mark = &mut v["stages"][1]["objects"][0];
        mark["ms"] = json!(ms + 423);
        mark["pos"] = json!([0, 0, 0]);
        mark["scale"] = json!(scale);
        // The field remains bound to the receiver through its shrinking tail.
        mark.as_object_mut().unwrap().remove("motion_end");
        mark.as_object_mut().unwrap().remove("fx");
        v
    };
    let mut ammo = base.clone();
    ammo["stages"] = json!([
        {"motion":"character/gunner/animation/maxwellbuffvpready.ani","rate":120.6,"ms":300},
        {"motion":"character/gunner/animation/maxwellbuffvpshoot.ani","rate":120.6,"ms":185}
    ]);
    let routes = [field(1., 8200), field(1.2, 6200), ammo];
    s.window_ms = Some(9600);
    s.cases["scenarios"][0]["until"] = json!(9600);
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    variants(
        s,
        [
            "命中后附着电磁场",
            "扩大附着特效并缩短持续时间",
            "装填后用普通射击触发十次追击",
        ],
        routes,
    );
    s.cases["scenarios"][2]["inputs"] = json!([
        [0, "A", true],
        [55, "A", false],
        [940, "X", true],
        [978, "X", false],
        [1420, "X", true],
        [1458, "X", false]
    ]);
}

fn ammunition(s: &mut SkillRecord) {
    let demo = &mut s.cases["scenarios"][0];
    demo["inputs"] = json!([[0, "A", true], [55, "A", false]]);
    let buttons = demo["inputs"].as_array_mut().unwrap();
    for t in [940, 1100, 1260, 1420, 1580] {
        buttons.extend([json!([t, "X", true]), json!([t + 4, "X", false])]);
    }
    demo["options"]["stepMs"] = json!(4.166667);
    demo["options"]["targets"] = json!([{"x":713,"y":255,"mode":"lock"}]);
    demo["until"] = json!(4150);
    s.window_ms = Some(4150);
}
