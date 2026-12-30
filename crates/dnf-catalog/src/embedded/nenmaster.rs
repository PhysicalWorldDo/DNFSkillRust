//! Qualified practice routes built from the imported clips and internal events.
//! Keep the original batch, observation digests and preset metadata intact.
use super::variants;
use crate::{SkillCatalog, SkillRecord};
use serde_json::{Value, json};
mod light_dragon;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (1, 1) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                15 => lion_roar(s),
                16 => energy_field(s),
                17 => air_walk(s),
                24 => nen_implosion(s),
                25 => illusion_flash(s),
                84 => tiger_chain(s),
                90 => soaring_dragon(s),
                100 => roaring_tiger(s),
                110 => light_dragon::register(s),
                _ => {}
            }
        }
    }
}

fn roaring_tiger(s: &mut SkillRecord) {
    // The imported preset uses option 1. Its attraction table, ground
    // effect and larger wave must not leak into the two ordinary waves.
    let mut wide = s.manifest["live"].clone();
    let body = &mut wide["stages"][1];
    body["objects"][0]["at"] = json!(4);
    for fx in body["fx"].as_array_mut().unwrap() {
        fx["at"] = json!(4);
    }
    let mut normal = wide.clone();
    normal["stages"][0]["fx"] = json!([]);
    let wave = &mut normal["stages"][1]["objects"][0];
    wave["scale"] = json!(2.3);
    for hit in wave["attacks"].as_array_mut().unwrap() {
        hit["slot"] = json!("passiveobject/character/fighter/attackinfo/roarstunex.atk");
    }
    let mut fast = normal.clone();
    fast["stages"][0]["ms"] = json!(218);
    variants(
        s,
        [
            "施放五段咆哮。",
            "增加蓄力地面特效，扩大声波范围。",
            "提前结束蓄力，保留五段攻击。",
        ],
        [normal, wide, fast],
    );
}

fn soaring_dragon(s: &mut SkillRecord) {
    let mut normal = s.manifest["live"].clone();
    let obj = &mut normal["stages"][1]["objects"][0];
    obj["ms"] = json!(2055);
    obj["fx"][0]["ms"] = json!(2046);
    obj["fx"][1]["ms"] = json!(1540);
    // The second option retains the original two motions and all eleven
    // collision windows. No damage multiplier follows from these timings.
    let second = normal.clone();
    let mut fast = normal.clone();
    fast["stages"].as_array_mut().unwrap().remove(0);
    let dragon = &mut fast["stages"][0]["objects"][0];
    dragon["id"] = json!(109121727);
    dragon["scale"] = json!(1.3);
    dragon["ms"] = json!(2120);
    dragon["motion"] = json!(
        "passiveobject/character/fighter/animation/soaringlightdragon/soaringlightdragontalismanfront_00.ani"
    );
    for (i, part) in ["back", "bottom"].iter().enumerate() {
        let fx = &mut dragon["fx"][i];
        fx["motion"] = json!(format!(
            "character/fighter/effect/animation/soaringlightdragon/soaringlightdragontalisman{part}_00.ani"
        ));
        fx["ms"] = json!([2048, 1524][i]);
        fx["scale"] = json!(1.3);
    }
    for (i, hit) in dragon["attacks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
    {
        hit["slot"] =
            json!("passiveobject/character/fighter/attackinfo/soaringlightdragontalisman.atk");
        hit["at"] = json!(4 + i * 66);
        hit["end"] = json!(if i < 10 { 4 + (i + 1) * 66 } else { 1460 });
    }
    variants(
        s,
        [
            "先蓄力再升龙，连续攻击 11 次。",
            "直接升龙，龙形扩大并加快连续攻击。",
            "保留两段动作和 11 次攻击，附加效果待验证。",
        ],
        [normal, fast, second],
    );
}

fn tiger_chain(s: &mut SkillRecord) {
    s.registration.as_mut().unwrap().controls = Some(crate::Controls {
        tags: vec!["冲刺追击".into()],
        notes: vec!["双击方向键跑动，按 X 冲刺攻击，收招时再按 X 或技能键追击。".into()],
        speed: 214.4,
        ..Default::default()
    });
    s.cases_schema = crate::CaseSchema::Scenarios;
    s.window_ms = Some(3400);
    s.cases = json!({"scenarios":[{
        "type":"7142 冲刺攻击接疾风追击",
        "inputs":[[0,"right",true],[45,"right",false],[90,"right",true],
            [205,"X",true],[250,"X",false],[460,"A",true],[505,"A",false],[590,"right",false]],
        "options":{"variant":0,"level":s.level,"dir":1,"x":613,"y":255,"z":0,
            "targets":[{"x":713,"y":255,"mode":"lock"}],"stepMs":4.166667},
        "until":3400
    }]});
    s.manifest.as_object_mut().unwrap().remove("trial_state");
    s.manifest["live"] = json!({
        "key":"1:1:84","level":s.level,"action":59,
        "stages":[{"motion":"character/fighter/animation/dashafterdashcombo1.ani","rate":214.4,
            "attacks":[{"slot":"30","at":0,"single":true}]}]
    });
}

fn air_walk(s: &mut SkillRecord) {
    s.registration.as_mut().unwrap().controls = Some(crate::Controls {
        tags: vec!["空中施放".into()],
        notes: vec!["按 C 跳起，在空中按技能键。弹起后可再按一次。".into()],
        speed: 214.4,
        ..Default::default()
    });
    s.cases_schema = crate::CaseSchema::Scenarios;
    s.window_ms = Some(3400);
    s.cases = json!({"scenarios":[{
        "type":"7142 跳跃后鹰踏",
        "inputs":[[0,"jump",true],[50,"jump",false],[220,"A",true],[280,"A",false]],
        "options":{"variant":0,"level":s.level,"dir":1,"x":613,"y":255,"z":0,
            "targets":[{"x":713,"y":255,"mode":"lock"}],"stepMs":4.166667},
        "until":3400
    }]});
    s.manifest.as_object_mut().unwrap().remove("trial_state");
    s.manifest["live"] = json!({
        "key":"1:1:17","level":s.level,"action":34,"air":true,
        "stages":[
            {"motion":"character/fighter/animation/stomp.ani","rate":214.4,
             "attacks":[{"slot":"6","at":0,"single":true}]},
            {"motion":"character/fighter/animation/jump.ani","rate":100}
        ]
    });
}

fn nen_implosion(s: &mut SkillRecord) {
    let detached = s.manifest["live"].clone();
    // The projectile is constructed just after the recoil starts. It follows
    // the remaining travel, then stays at the final world position.
    let recoil = |ms: f64| {
        let t = ms.min(687.5) * 0.001;
        (-220. + 160. * t) * t
    };
    let path: Vec<_> = (0..=14)
        .map(|i| {
            let ms = 50. * f64::from(i);
            json!([ms, [(recoil(ms + 10.) - recoil(10.)).round(), 0, 0]])
        })
        .collect();
    let beam = |single: bool| {
        json!({
            "key":"1:1:24","action":82,"level":s.level,
            "stages":[
                {"motion":"character/fighter/animation/inhaledenergycast_body.ani",
                 "rate":254.8,"ms":505,
                 "fx":[
                    {"motion":"character/fighter/effect/animation/inhaledenergyshot/inhaledenergycasteffect_00.ani",
                     "rate":254.8,"ms":514,"pos":[-40,0,60]},
                    {"motion":"character/fighter/effect/animation/inhaledenergyshot/inhaledenergycastbottomfront_00.ani",
                     "rate":100,"ms":514,"pos":[0,0,0]},
                    {"motion":"character/fighter/effect/animation/inhaledenergyshot/inhaledenergycastbottomback_00.ani",
                     "rate":100,"ms":514,"pos":[0,0,0],"depth":-1}
                 ]},
                {"motion":"character/fighter/animation/inhaledenergyattack_body.ani",
                 "rate":100,"ms":711,
                 "axis":{"at":0,"speed":-220,"accel":320,"stop_ms":687.5},
                 "objects":[{
                    "id":25641,"motion":"passiveobject/character/fighter/animation/inhaleenergyball/inhaledenergyattack_04.ani",
                    "rate":100,"ms":if single {1656} else {1872},"at":10,"pos":[107,0,60],"path":path,
                    "attacks":[{
                        "slot":"passiveobject/character/fighter/attackinfo/absorbenergyball.atk",
                        "stagger":1.5,"at":1,"end":if single {100} else {500},
                        "box":[-142,-56,-140,1400,150,280],"interval":100,"pulses":if single {1} else {5}
                    }]
                 }]}
            ]
        })
    };
    let routes = [beam(false), detached, beam(true)];
    variants(
        s,
        [
            "蓄力后向前发射念气炮，自身后退。",
            "由分身发射念气炮，自身可提前行动。",
            "后退并集中释放一次攻击。",
        ],
        routes,
    );
}

fn illusion_flash(s: &mut SkillRecord) {
    let mut fast = s.manifest["live"].clone();
    let mut normal = fast.clone();
    // The fast form sends its blasts ahead. Neither its travelling image
    // nor the healing object produces a hostile contact.
    for phase in fast["stages"].as_array_mut().unwrap() {
        if let Some(objects) = phase.get_mut("objects").and_then(Value::as_array_mut) {
            for o in objects {
                if o["id"] != 25652 {
                    o.as_object_mut().unwrap().remove("attacks");
                }
            }
        }
    }
    // Attach the second blast to its own cast so skipping the third punch
    // does not discard an already launched image.
    let stages = fast["stages"].as_array_mut().unwrap();
    let mut pair: Vec<_> = stages[3]["objects"]
        .as_array_mut()
        .unwrap()
        .drain(..2)
        .collect();
    for o in &mut pair {
        o["at"] = json!(o["at"].as_f64().unwrap() + 133.);
    }
    stages[2]["objects"].as_array_mut().unwrap().extend(pair);

    let src = &s.manifest["live"]["stages"];
    let stages = normal["stages"].as_array_mut().unwrap();
    for (index, ms) in [117, 161, 161, 176, 204, 95, 194].into_iter().enumerate() {
        let phase = &mut stages[index];
        phase["ms"] = json!(ms);
        if index != 6 {
            phase["rate"] = json!(136);
        }
        phase.as_object_mut().unwrap().remove("objects");
    }
    for layer in stages[0]["fx"].as_array_mut().unwrap() {
        layer["rate"] = json!(136);
        layer["ms"] = json!(450);
    }
    for (phase, mover, owner, pair, at, reach) in [
        (1usize, 0usize, 2usize, 1usize, 46, 26),
        (2, 0, 3, 0, 44, 34),
        (3, 2, 4, 0, 74, 26),
        (5, 0, 5, 1, 4, 25),
    ] {
        let mut image = src[phase]["objects"][mover].clone();
        image["at"] = json!(at);
        image["ms"] = json!(if phase == 5 { 340 } else { 292 });
        image["rate"] = json!(136);
        image["attacks"][0]["end"] = json!(if phase == 5 { 133 } else { 174 });
        image["attacks"][0]["single"] = json!(true);
        image["path"] = if phase == 5 {
            json!([
                [0, [0, 0, 0]],
                [4, [0, 0, 0]],
                [34, [80, 0, 0]],
                [68, [150, 0, 0]],
                [100, [188, 0, 0]],
                [133, [200, 0, 0]]
            ])
        } else {
            json!([[0, [0, 0, 0]], [4, [0, 0, 0]], [174, [160, 0, 0]]])
        };
        for layer in image["fx"].as_array_mut().unwrap() {
            layer["rate"] = json!(136);
            layer["ms"] = json!(if phase == 5 { 340 } else { 292 });
        }
        let mut blast = src[owner]["objects"][pair].clone();
        let mut heal = src[owner]["objects"][pair + 1].clone();
        heal.as_object_mut().unwrap().remove("attacks");
        for o in [&mut blast, &mut heal] {
            o["scale"] = json!(2.04);
            o["pos"] = json!([reach, if phase == 5 { -1 } else { 1 }, 74]);
            o["at"] = json!(0);
            o["on_hit"] = json!(true);
        }
        stages[phase]["objects"] = json!([image, blast, heal]);
    }
    let front = &mut stages[5]["fx"][2];
    front["pos"] = json!([25, -1, 74]);
    front["on_hit"] = json!(true);
    let mut finisher = fast.clone();
    let mut cast = stages[0].clone();
    cast["motion"] = json!("character/fighter/animation/saintillusionvpcast_body.ani");
    cast["ms"] = json!(326);
    for layer in cast["fx"].as_array_mut().unwrap() {
        layer["motion"] = json!(layer["motion"].as_str().unwrap().replace(
            "saintillusion/saintillusioncast",
            "saintillusion/vp2/saintillusionvpcast"
        ));
    }
    let mut strike = stages[5].clone();
    let mut recovery = stages[6].clone();
    for phase in [&mut strike, &mut recovery] {
        phase["motion"] = json!("character/fighter/animation/saintillusionvpattack04_body.ani");
    }
    recovery["ms"] = json!(401);
    let image = &mut strike["objects"][0];
    image["scale"] = json!(1.03);
    for layer in image["fx"].as_array_mut().unwrap() {
        layer["scale"] = json!(1.03);
    }
    strike["objects"][1]["motion"] = json!(
        "passiveobject/character/fighter/animation/saintillusion/vp2/saintillusionvpex03back_00.ani"
    );
    for index in [1, 2] {
        strike["objects"][index]["pos"] = json!([17, -1, 54]);
    }
    strike["fx"][2]["pos"] = json!([17, -1, 54]);
    finisher["stages"] = json!([cast, strike, recovery]);
    variants(
        s,
        [
            "分身依次前冲，按 C 提前进入最后一击。",
            "连续引爆分身，角色留在原地。",
            "直接前冲并引爆最后一击。",
        ],
        [normal, fast, finisher],
    );
}

fn lion_roar(s: &mut SkillRecord) {
    let mut normal = s.manifest["live"].clone();
    let stages = &mut normal["stages"];
    stages[0]["ms"] = json!(195);
    stages[1]["objects"][0]["at"] = json!(0);
    stages[1]["fx"][0]["at"] = json!(6);
    let mut impact = normal.clone();
    impact.as_object_mut().unwrap().remove("empty");
    let mut illusion = impact.clone();
    // Each accepted target has its own impact. A second scenery prop in the
    // practice room must not be replayed as another strike on the same bag.
    impact["stages"][1]["objects"][0]["fx"] = json!([{
        "motion":"passiveobject/character/fighter/animation/roarstun/dragonboom_normal.ani",
        "on_hit":true,"target":true,"at":0,"pos":[0,0,111],"ms":985,"rate":100
    }]);
    let mut wave = illusion["stages"][1]["objects"][0].take();
    wave["at"] = json!(399);
    wave["pos"] = json!([170, 0, 0]);
    let mut front = illusion["stages"][1]["fx"][0].take();
    front["at"] = json!(400);
    front["pos"] = json!([170, 0, 80]);
    // Control returns as soon as the clone appears. Both delayed cues use
    // the exit pose, even if the player walks or turns afterward.
    let stages = illusion["stages"].as_array_mut().unwrap();
    stages.truncate(1);
    stages[0]["objects"] = json!([{
        "id":109121728,"at":195,"ms":1230,"pos":[170,0,0],
        "motion":"character/fighter/animation/roarstun_illusion.ani","rate":254.8
    },wave]);
    stages[0]["fx"] = json!([front]);
    variants(
        s,
        [
            "原地发出狮子吼。",
            "命中时在目标处产生爆破特效。",
            "向前放出分身，由分身发动狮子吼。",
        ],
        [normal, impact, illusion],
    );
}

fn energy_field(s: &mut SkillRecord) {
    // The original preset is the moving shot (VP1), including its measured path.
    // The 30582 receivers depend on a target and are scheduled at contact.
    let mut shot = s.manifest["live"].clone();
    shot["stages"][1]["objects"]
        .as_array_mut()
        .unwrap()
        .retain(|o| o["id"] != 30582);
    let mut normal = shot.clone();
    normal["stages"][0]["ms"] = json!(195);
    let shoot = &mut normal["stages"][1];
    shoot["ms"] = json!(1200);
    shoot["fx"].as_array_mut().unwrap().truncate(1);
    shoot["fx"][0]["ms"] = json!(1200);
    // The first repeat takes longer. Both periods exclude the 10 ms stop
    // applied by the simulation for each target contact.
    let attack = "passiveobject/character/fighter/attackinfo/energyfield.atk";
    shoot["objects"] = json!([{
        "id":21006, "motion":"passiveobject/character/fighter/animation/energyfield.ani",
        "at":0,"ms":985,"pos":[107,1,62],"scale":1.32,"rate":100,
        "attacks":[
            {"slot":attack,"at":70,"end":185,"pause":10},
            {"slot":attack,"at":185,"end":980,"pause":10,"pulses":14,"interval":46}
        ]
    }]);
    let mut burst = shot.clone();
    burst["stages"] = json!([
        {"motion":"character/fighter/animation/energyfieldvpcast_body.ani","rate":100,"ms":521,
         "objects":[{
            "id":109129316,"pos":[200,1,0],"at":12,"rate":100,"ms":2036,"scale":1.32,
            "motion":"passiveobject/character/fighter/animation/energyfield/energyfieldvpcasteffect_12.ani",
            "motion_end":540,
            "fx":[{"motion":"passiveobject/character/fighter/animation/energyfield/energyfieldvpattackeffect_00.ani",
                  "at":540,"follow":true,"ms":1496,"scale":1.32,"rate":100}],
            "attacks":[{"slot":"passiveobject/character/fighter/attackinfo/energyfieldexp.atk",
                        "at":540,"end":650,"box":[-205,-63,-62,412,120,253],"pause":10}]
         }],
         "fx":[{"motion":"character/fighter/effect/animation/energyfield/vp/energyfieldvpcasteffectbottom_00.ani",
                "at":14,"pos":[200,1,0],"ms":542,"depth":2,"rate":100}]},
        {"motion":"character/fighter/animation/energyfieldvpattack_body.ani","rate":100,"ms":482,
         "fx":[{"motion":"character/fighter/effect/animation/energyfield/vp/energyfieldvpattackeffectbottom_00.ani",
                "at":31,"pos":[200,1,0],"ms":2070,"depth":2,"rate":100}]}
    ]);
    variants(
        s,
        [
            "在前方持续释放念气场。",
            "发射移动的念气场，接触后连续攻击目标。",
            "向前方蓄力，随后引爆念气场。",
        ],
        [normal, shot, burst],
    );
}
