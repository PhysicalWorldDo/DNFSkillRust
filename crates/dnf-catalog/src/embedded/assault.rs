//! Assault practice routes.
use crate::{SkillCatalog, SkillRecord};
use serde_json::json;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (2, 5) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                400 => arc_discharge(s),
                380 => raytheon(s),
                379 => stop_walker(s),
                378 => walker(s),
                376 => fortress(s),
                375 => dynamite(s),
                372 => radar(s),
                371 => scorch(s),
                370 => macpiece(s),
                369 => breach(s),
                364 => body_bunker(s),
                _ => {}
            }
        }
    }
}

fn breach(s: &mut SkillRecord) {
    use super::variants;
    let base = s.manifest["live"].clone();
    let mut short = base.clone();
    let phases = short["stages"].as_array_mut().unwrap();
    phases.pop();
    let obj = &mut phases[1]["objects"][0];
    obj["motion"] =
        json!("passiveobject/character/gunner/animation/breachingdown/startboomtalisman_05.ani");
    obj["ms"] = json!(522);
    obj["attacks"] = json!([{"slot":"passiveobject/character/gunner/attackinfo/breachingdownimpacttalisman.atk",
        "at":43,"end":228,"box":[-190,-15,-50,400,60,250]}]);
    phases[2]["motion"] =
        json!("character/gunner/animation/breachingdownstart02_talisman_body.ani");
    let dust = "character/gunner/effect/animation/breachingdown/startbottom_00.ani";
    phases[2]["fx"] =
        json!([{"at":98,"motion":dust,"rate":100},{"at":161,"motion":dust,"rate":100}]);
    let mut fast = base.clone();
    let factor = 184. / 193.1;
    for stage in &mut fast["stages"].as_array_mut().unwrap()[2..] {
        stage["rate"] = json!(193.1);
        stage["ms"] = json!(stage["ms"].as_f64().unwrap() * factor);
        for point in stage["travel"].as_array_mut().unwrap() {
            point[0] = json!(point[0].as_f64().unwrap() * factor);
        }
        for kind in ["objects", "fx"] {
            if let Some(items) = stage
                .get_mut(kind)
                .and_then(serde_json::Value::as_array_mut)
            {
                for item in items {
                    item["at"] = json!(item["at"].as_f64().unwrap() * factor);
                }
            }
        }
    }
    variants(
        s,
        [
            "命中后五秒内追击，后撤开炮",
            "无需前置，撞击后直接后撤",
            "命中后五秒内追击，撞击后加速",
        ],
        [base, short, fast],
    );
    for vp in [0, 2] {
        s.cases["scenarios"][vp]["inputs"] = json!([
            [0, "X", true],
            [10, "X", false],
            [245, "A", true],
            [300, "A", false]
        ]);
    }
}

fn macpiece(s: &mut SkillRecord) {
    // The source preset is the enlarged VP1 route. Its shock wave has
    // scaled boxes already, while its explosion uses a scaled object.
    let mut wide = s.manifest["live"].clone();
    wide["stages"][1]["fx"][4]["ms"] = json!(1894);
    let mut normal = wide.clone();
    let phase = &mut normal["stages"][1];
    phase["objects"][0]["attacks"][0]["box"] = json!([-218, -75, -85, 450, 150, 170]);
    phase["objects"][1]["scale"] = json!(1);
    for fx in phase["fx"].as_array_mut().unwrap() {
        fx["scale"] = json!(1);
    }
    let mut boost = normal.clone();
    boost["stages"][0]["motion"] = json!("character/gunner/animation/mcpicevpstart_body.ani");
    let attack = &mut boost["stages"][1];
    attack["motion"] = json!("character/gunner/animation/mcpicevpattack_body.ani");
    let layers = attack["fx"].as_array_mut().unwrap();
    layers.truncate(1);
    for (name, at, y, depth, life) in [
        ("attackfloor_00", 9, 1, 2, 1955),
        ("attackfront_02", 10, 2, 1, 568),
        ("trail_01", 11, 3, 1, 338),
        ("ball_00", 12, 4, 1, 738),
        ("explosionfront_00", 252, 1, 1, 1554),
        ("explosionback_00", 252, 1, -1, 1602),
        ("explosionfloor_00", 252, 1, 2, 1894),
    ] {
        layers.push(json!({"motion":format!("passiveobject/character/gunner/animation/mcpice/vp/mcpicevp{name}.ani"),
             "at":at,"pos":[280,y,0],"depth":depth,"ms":life,"rate":100}));
    }
    s.window_ms = Some(2600);
    s.cases["scenarios"][0]["until"] = json!(2600);
    super::variants(
        s,
        [
            "冲击波后四次连爆",
            "扩大冲击波与爆炸，冷却三十秒",
            "超频飞踢，冲击波命中时控制目标",
        ],
        [normal, wide, boost],
    );
}

fn scorch(s: &mut SkillRecord) {
    let base = s.manifest["live"].clone();
    let mut single = base.clone();
    single["stages"][2]
        .as_object_mut()
        .unwrap()
        .retain(|k, _| k != "objects" && k != "fx");
    let mut forward = base.clone();
    let stages = forward["stages"].as_array_mut().unwrap();
    stages.clear();
    stages.push(json!({"motion":"character/gunner/animation/scorchtacticsreadytalisman_body.ani","rate":180.4,"ms":78}));
    for (i, ms, at, life, rate, lives) in [
        (1, 536, 166, 968, 180.4, [749, 350, 1051, 1907]),
        (2, 363, 14, 2513, 100., [369, 188, 2556, 2713]),
    ] {
        let actor = "character/gunner/effect/animation/scorchtactics/talisman";
        let dir = format!(
            "passiveobject/character/gunner/animation/scorchtactics/attack{i}_boom_talisman"
        );
        let mut obj = base["stages"][i]["objects"][0].clone();
        obj["at"] = json!(at);
        obj["ms"] = json!(life);
        obj["pos"] = json!([410, 1, 0]);
        obj["motion"] = json!(format!("{dir}/attack{i}boombacktalisman_00.ani"));
        obj["rate"] = json!(rate);
        let hit = &obj["attacks"][0];
        let pulses = if i == 1 { 5 } else { 3 };
        let hits: Vec<_> = (0..pulses)
            .map(|j| {
                let mut h = hit.clone();
                if i == 1 {
                    h["box"] = json!([-315, -105, -131, 630, 210, 358]);
                }
                let start = if i == 1 { 100 * j } else { 500 + 50 * j };
                h["at"] = json!(start + 2);
                h["end"] = json!(start + if i == 1 { 100 } else { 50 });
                h
            })
            .collect();
        obj["attacks"] = json!(hits);
        let mut fx = Vec::new();
        for (name, delay, pos, depth, speed, life) in [
            (
                format!("{actor}/attack{i}talismanfront_00.ani"),
                1,
                [0, 1, 0],
                1,
                180.4,
                lives[0],
            ),
            (
                format!("{actor}/attack{i}talismanback_00.ani"),
                4,
                [0, -1, 0],
                -1,
                180.4,
                lives[1],
            ),
            (
                format!("{dir}/attack{i}boomfronttalisman_00.ani"),
                at + 1,
                [410, 1, 0],
                1,
                rate,
                lives[2],
            ),
            (
                format!("{dir}/attack{i}boombottomtalisman_00.ani"),
                at + 1,
                [410, 1, 0],
                2,
                rate,
                lives[3],
            ),
        ] {
            fx.push(
                json!({"motion":name,"at":delay,"ms":life,"pos":pos,"depth":depth,"rate":speed}),
            );
        }
        stages.push(json!({"motion":format!("character/gunner/animation/scorchtacticsattack{i}talisman_body.ani"),"ms":ms,"rate":180.4,"objects":[obj],"fx":fx}));
    }
    s.window_ms = Some(3800);
    s.cases["scenarios"][0]["until"] = json!(3800);
    super::variants(
        s,
        [
            "原地或前跳，落下时散射",
            "地面或空中向前发射，两轮爆炸",
            "保留跳跃轰炸，取消散射",
        ],
        [base, forward, single],
    );
}

fn radar(s: &mut SkillRecord) {
    // The original ten-pulse track is the VP2 route demonstrated by
    // Aimed Shot. Keep it intact for the controller's source check.
    let aimed = s.manifest["live"].clone();
    let mut plain = aimed.clone();
    let burst = &mut plain["stages"][2];
    burst["ms"] = json!(812);
    let shots = burst["objects"].as_array_mut().unwrap();
    for n in 10..15 {
        shots.push(json!({"id":30582,"at":54*n+2,"ms":10,"pos":[0,0,0]}));
    }
    let mut wide = plain.clone();
    let fx = wide["stages"][1]["fx"].as_array_mut().unwrap();
    fx.clear();
    for (i, (layer, ms)) in [
        ("cover", 466),
        ("front", 715),
        ("back", 565),
        ("bottom", 315),
    ]
    .into_iter()
    .enumerate()
    {
        let draw = json!({"motion":format!("character/gunner/effect/animation/directfeedback/scan/directfeedback_scantalisman_{layer}_00.ani"),
            "at":1+i,"pos":[0,0,0],"depth":if layer=="bottom"{2}else{1},"rate":100,"ms":ms});
        fx.push(draw);
    }
    fx.push(aimed["stages"][1]["fx"][3].clone());
    super::variants(
        s,
        [
            "前方扫描，命中后十五发",
            "无敌扫描，兼顾身后目标",
            "十发扫射，每次命中追加瞄准射击",
        ],
        [plain, wide, aimed],
    );
}

fn dynamite(s: &mut SkillRecord) {
    let seek = s.manifest["live"].clone();
    let make = |arc: bool| {
        let mut cast = seek.clone();
        let scale = if arc { 1.04 } else { 0.8 };
        let suffix = if arc { "_arcdischarge" } else { "" };
        let start = &mut cast["stages"][0];
        start
            .as_object_mut()
            .unwrap()
            .retain(|k, _| k != "dy" && k != "travel");
        start["ms"] = json!(if arc { 417 } else { 190 });
        start["motion"] = json!(format!(
            "character/gunner/animation/dynamitekick_start{suffix}_body.ani"
        ));
        let dir = "character/gunner/effect/animation/dynamitekick";
        start["fx"] = json!([
            {"at":1,"motion":format!("{dir}/start/dynamitekick_start{suffix}_04.ani"),"ms":265,"rate":184},
            {"at":24,"motion":format!("{dir}/start/dynamitekick_start_front{suffix}_00.ani"),"ms":404,"rate":100}
        ]);
        if arc {
            for (layer, depth) in [("front_00", 1), ("back_04", -1), ("bottom_02", 2)] {
                start["fx"].as_array_mut().unwrap().push(json!({
                    "at":26,"motion":format!("{dir}/vp/vpdynamitekick{layer}.ani"),"ms":720,"rate":100,"depth":depth
                }));
            }
        }
        let kick = &mut cast["stages"][1];
        kick["motion"] = json!(format!(
            "character/gunner/animation/dynamitekick_attack{suffix}_body.ani"
        ));
        for (i, (name, life)) in [
            ("dynamitekickattackback_00", 670),
            ("dynamitekick_attack_bottom_00", 320),
        ]
        .into_iter()
        .enumerate()
        {
            let fx = &mut kick["fx"][i];
            fx["motion"] = json!(format!("{dir}/attack/{name}.ani"));
            fx["scale"] = json!(scale);
            fx["ms"] = json!(life);
        }
        let wave = &mut kick["objects"][0];
        wave.as_object_mut()
            .unwrap()
            .retain(|k, _| k != "fx" && k != "motion_end");
        wave["scale"] = json!(scale);
        wave["at"] = json!(if arc { 11 } else { 16 });
        wave["attacks"][0]["box"] = json!([-145, -95, -60, 580, 190, 328]);
        cast
    };
    super::variants(
        s,
        [
            "原地踢出冲击波",
            "追踪敌人，命中后控制两秒",
            "延长蓄力，冲击波扩大并触发放电",
        ],
        [make(false), seek.clone(), make(true)],
    );
}

fn fortress(s: &mut SkillRecord) {
    let generate = |vp| {
        let mut route = s.manifest["live"].clone();
        let fire = &mut route["stages"][1];
        let scale = if vp == 1 { 1.04 } else { 0.8 };
        for layer in &mut fire["fx"].as_array_mut().unwrap()[1..] {
            layer["scale"] = json!(scale);
        }
        let shield = &mut fire["objects"][0];
        let dir = "passiveobject/character/gunner/animation/fortressblitz";
        let end = if vp == 1 { 5325 } else { 2011 };
        let suffix = match vp {
            1 => "_talisman_00",
            2 => "_00_vp2",
            _ => "_00",
        };
        if vp == 1 {
            shield["motion"] = json!(format!("{dir}/shieldstart_shieldbody_talisman_00.ani"));
        }
        shield["scale"] = json!(scale);
        shield["ms"] = json!(end + 1958);
        shield["motion_end"] = json!(1006);
        shield["fx"] = json!([
            {"motion":format!("{dir}/shieldloop_shieldbody{suffix}.ani"),"follow":true,"rate":100,"scale":scale,"at":1006,"ms":end-1006},
            {"motion":format!("{dir}/shieldend_shieldbody{suffix}.ani"),"follow":true,"rate":100,"scale":scale,"at":end,"ms":1958}
        ]);
        // Landing moves enemies but is not a separate damage event.
        let gun = shield["attacks"][1].clone();
        let count = if vp == 2 { 15 } else { 30 };
        shield["attacks"] = json!(
            (0..count)
                .map(|n| {
                    let mut pulse = gun.clone();
                    pulse["at"] = json!(1010 + 80 * n);
                    pulse["end"] = json!(1090 + 80 * n);
                    pulse
                })
                .collect::<Vec<_>>()
        );
        route
    };
    let routes = [generate(0), generate(1), generate(2)];
    s.window_ms = Some(9000);
    s.cases["scenarios"][0]["until"] = json!(9000);
    super::variants(
        s,
        [
            "三十发扫射，盾消失时爆炸",
            "扩大护盾并延后爆炸",
            "两层充能，每盾十五发",
        ],
        routes,
    );
}

fn arc_discharge(s: &mut SkillRecord) {
    s.registration.as_mut().unwrap().controls = Some(crate::Controls {
        tags: vec!["普通".into()],
        speed: 100.,
        notes: vec!["超频技能命中充能，满充后在支持的技能动作中追加放电。".into()],
        ..Default::default()
    });
    s.cases_schema = crate::CaseSchema::Scenarios;
    s.window_ms = Some(8500);
    s.cases = json!({"scenarios":[{
        "type":"7142 一觉充能、三连霰弹中追加电弧","until":8500,
        "inputs":[[0,"lead",true],[39,"lead",false],[6350,"host",true],[6389,"host",false],[6508,"follow",true],[6547,"follow",false]],
        "options":{"variant":0,"level":s.level,"dir":1,"x":613,"y":255,"z":0,
            "targets":[{"x":713,"y":255,"mode":"lock"}],"stepMs":4.166667}
    }]});
    s.manifest.as_object_mut().unwrap().remove("trial_state");
    // The runtime issues an autonomous command. No action 193 replaces the host.
    s.manifest["live"] = json!({"key":"2:5:400","level":s.level,"action":193,
        "stages":[{"motion":"character/gunner/animation/stay.ani","rate":100,"ms":10}]});
}

fn stop_walker(s: &mut SkillRecord) {
    s.registration.as_mut().unwrap().controls = Some(crate::Controls {
        tags: vec!["普通".into()],
        speed: 100.,
        notes: vec!["部署步行者后中止自动射击，再按恢复。".into()],
        ..Default::default()
    });
    s.cases_schema = crate::CaseSchema::Scenarios;
    s.window_ms = Some(9600);
    s.cases = json!({"scenarios":[{
        "type":"7142 召唤、中止、恢复","until":9600,
        "inputs":[[0,"lead",true],[39,"lead",false],[2350,"follow",true],[2389,"follow",false],[4800,"follow",true],[4839,"follow",false]],
        "options":{"variant":0,"level":s.level,"dir":1,"x":613,"y":255,"z":0,
            "targets":[{"x":713,"y":255,"mode":"lock"}],"stepMs":4.166667}
    }]});
    s.manifest.as_object_mut().unwrap().remove("trial_state");
    s.manifest["live"] = json!({"key":"2:5:379","level":s.level,"action":187,
        "requires":{"method":"consecutive","lead":378,"level":21,"action":186,"at":2350,"check_seq":59066,"entry_seq":59499},
        "stages":[{"motion":"character/gunner/animation/stay.ani","rate":100,"ms":10}]});
}

fn walker(s: &mut SkillRecord) {
    let mut normal = s.manifest["live"].clone();
    let start = &mut normal["stages"][0];
    // The short preset baked in three early volleys. The deployed unit
    // selects its own target and fires for as long as it stays in the room.
    start.as_object_mut().unwrap().remove("fx");
    start["objects"].as_array_mut().unwrap().truncate(2);
    let unit = &mut start["objects"][1];
    unit["motion"] = json!(
        "passiveobject/character/gunner/animation/at_sowalker/atsowalkerstartwalkerbody_00.ani"
    );
    unit["rate"] = json!(100);
    unit["ms"] = json!(31200);
    unit["fx"]
        .as_array_mut()
        .unwrap()
        .retain(|e| e["motion"].as_str().unwrap().contains("smoke"));
    let mut persistent = normal.clone();
    persistent["stages"][0]["objects"][1]["ms"] = json!(40000);
    let mut beacon = normal.clone();
    beacon["stages"][0]["objects"][1] = json!({"id":109129242,"at":354,"pos":[280,0,0],"ms":2540,
        "motion":"passiveobject/character/gunner/animation/at_sowalker/vp/beacon/vpatsowalkerbeaconfront_00.ani","rate":100});
    s.window_ms = Some(4550);
    s.cases["scenarios"][0]["until"] = json!(4550);
    super::variants(
        s,
        [
            "自动射击，再按乘坐或下车",
            "持续部署，乘坐次数可恢复",
            "召唤步行者自爆",
        ],
        [normal, persistent, beacon],
    );
}

fn raytheon(s: &mut SkillRecord) {
    let route = |vp| {
        let mut c = s.manifest["live"].clone();
        let phase = &mut c["stages"][0];
        let fast = vp == 2;
        let rate = if fast { 220.7 } else { 184. };
        let diff = if fast { 53. } else { 10. };
        phase["ms"] = json!(754.425 - diff);
        phase["rate"] = json!(rate);
        for pt in &mut phase["travel"].as_array_mut().unwrap()[1..] {
            pt[0] = json!(pt[0].as_f64().unwrap() - diff);
        }
        let first = &mut phase["attacks"][0];
        first["pause"] = json!(10);
        if fast {
            first["end"] = json!(168);
            for w in &mut first["windows"].as_array_mut().unwrap()[1..] {
                w[0] = json!(w[0].as_f64().unwrap() * 184. / rate);
            }
        }
        let layers = phase["fx"].as_array_mut().unwrap();
        layers.truncate(2);
        if fast {
            layers[0]["ms"] = json!(679);
            layers[1]["ms"] = json!(965);
            for layer in layers {
                layer["rate"] = json!(rate);
            }
        }
        // Register the stake conditionally at the same tick as the blast.
        let fire = if fast { 219 } else { 262 };
        phase["objects"][0]["at"] = json!(fire);
        let shell = &mut phase["objects"][1];
        shell["at"] = json!(fire);
        shell["pos"] = json!([128, 0, 82]);
        if vp != 1 {
            shell
                .as_object_mut()
                .unwrap()
                .retain(|k, _| k != "motion_end" && k != "fx");
            shell["rate"] = json!(184);
            shell["ms"] = json!(1205);
            shell["path"].as_array_mut().unwrap().last_mut().unwrap()[0] = json!(1205);
            shell["attacks"][0]["slot"] =
                json!("passiveobject/character/gunner/attackinfo/raytheoncirtexp.atk");
            shell["attacks"][0]["box"] = json!([25, -80, -161, 480, 160, 376]);
        }
        c
    };
    let routes = [route(0), route(1), route(2)];
    s.window_ms = Some(3350);
    s.cases["scenarios"][0]["until"] = json!(3350);
    super::variants(
        s,
        [
            "出桩并爆炸，桩击目标不重复受击",
            "扩大爆炸范围，命中施加控制",
            "加速出桩",
        ],
        routes,
    );
}

fn body_bunker(s: &mut SkillRecord) {
    // The shield remains in the room after the caster can walk away.
    let shield = &mut s.manifest["live"]["stages"][0]["objects"][0];
    shield["ms"] = json!(4400);
    shield.as_object_mut().unwrap().remove("motion_end");
    shield.as_object_mut().unwrap().remove("fx");
    s.window_ms = Some(4800);
    s.cases["scenarios"][0]["until"] = json!(4800);
}
