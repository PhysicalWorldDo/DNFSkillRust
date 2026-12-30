//! Linked VP choices belong to the cast of Mount, not to a second shortcut.
use super::variants;
use crate::{SkillCatalog, SkillRecord};
use serde_json::{Value, json};

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (1, 3) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                14 => mount(s),
                52 => web(s),
                61 => poison_explosion(s),
                76 => venom_mines(s),
                77 => junk_spin(s),
                92 => dragon_mine(s),
                99 => venom_grab(s),
                104 => block_buster(s),
                106 => ground_kick(s),
                _ => {}
            }
        }
    }
}

fn web(s: &mut SkillRecord) {
    let routes = [0, 1, 2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let stages = &mut row["stages"];
        let ready = if v == 1 {
            "throwwebvp01ready_body"
        } else {
            "throwweb_ready"
        };
        let release = [
            "throwweb_spread",
            "throwwebvp01throw_body",
            "vpthrowweb_body",
        ][v];
        stages[0]["motion"] = json!(format!("character/fighter/animation/{ready}.ani"));
        // Contact stop belongs to the actor only for the two spread motions.
        stages[1] = json!({
            "motion":format!("character/fighter/animation/{release}.ani"),
            "rate":stages[0]["rate"], "ms":if v==1 {241} else {641}
        });
        row
    });
    variants(
        s,
        [
            "展开天罗地网。按住下施放时向前抛网。",
            "直接抛网，角色可在网消失前行动。",
            "向前展开大网，按住下仍使用展开动作。",
        ],
        routes,
    );
}

fn poison_explosion(s: &mut SkillRecord) {
    let routes = [0, 1, 2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let stages = &mut row["stages"];
        let grab = &mut stages[1]["attacks"][0];
        grab["at"] = json!(70);
        grab["end"] = json!(280);
        grab["pause"] = json!(70);
        grab["single"] = json!(true);
        let kick = &mut stages[2];
        kick["when"] = json!("hit");
        if v == 1 {
            // Higher jump with a shorter retreat. Time excludes kick stop.
            let path = [
                (0, 0, 0),
                (6, -2, 6),
                (35, -14, 29),
                (55, -23, 42),
                (75, -32, 49),
                (95, -40, 51),
                (116, -48, 48),
                (137, -55, 39),
                (158, -62, 23),
                (180, -68, 3),
                (184, -69, 0),
                (199, -73, 0),
                (230, -81, 0),
                (258, -86, 0),
                (288, -91, 0),
                (326, -96, 0),
                (350, -98, 0),
                (365, -99, 0),
                (403, -99, 0),
            ];
            kick["ms"] = json!(403);
            kick["dx"] = json!(-99);
            kick["travel"] = json!(path.map(|(t, x, z)| (t, [x, 0, z])));
        }
        let blast = &mut kick["objects"][0];
        blast["at"] = json!(0);
        blast["pos"] = json!([70, 0, 53]);
        blast["ms"] = json!(1080);
        blast["attacks"][0]["pause"] = json!(50);
        blast["attacks"][0]["end"] = json!(548);
        row
    });
    variants(
        s,
        [
            "抓中后踢击并后退，引爆毒弹。",
            "抓中后高跳踢击，缩短后退距离。",
            "抓中后后退并引爆毒弹，省去踢击判定。",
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

fn venom_mines(s: &mut SkillRecord) {
    let ordinary = s.manifest["live"].clone();
    let mut wide = ordinary.clone();
    for mine in wide["stages"][0]["objects"].as_array_mut().unwrap() {
        for fx in mine["fx"].as_array_mut().unwrap() {
            if fx["motion"]
                .as_str()
                .is_some_and(|p| p.contains("/venommine/explosion"))
            {
                fx["scale"] = json!(1.1284);
            }
        }
        // The imported volumes already include the normal 0.806 scale.
        for hit in mine["attacks"].as_array_mut().unwrap() {
            for window in hit["windows"].as_array_mut().unwrap() {
                for volume in window[1].as_array_mut().unwrap() {
                    for n in volume.as_array_mut().unwrap() {
                        *n = json!(n.as_f64().unwrap() * 1.4);
                    }
                }
            }
        }
    }
    variants(
        s,
        [
            "向两侧散布六枚毒雷。",
            "扩大毒雷的爆炸范围。",
            "可在跳跃中同时投放六枚毒雷，不中断跳跃。",
        ],
        [ordinary.clone(), wide, ordinary],
    );
}

fn junk_spin(s: &mut SkillRecord) {
    let source = &s.manifest["live"];
    let mut junk: Vec<_> = source["stages"].as_array().unwrap()[..2]
        .iter()
        .flat_map(|p| p["objects"].as_array().unwrap())
        .cloned()
        .collect();
    assert_eq!(junk.len(), 100);
    let mut finish = source["stages"][2]["objects"][0].clone();
    finish["at"] = json!(0);
    // Every projectile keeps its sampled trajectory. Use the actual body
    // from the first drawing tick, without a one-tick barrel underneath it.
    for o in &mut junk {
        if let Some(other) = o.get("fx").and_then(|fx| fx.get(0)).cloned() {
            o["motion"] = other["motion"].clone();
            o.as_object_mut().unwrap().remove("fx");
            o.as_object_mut().unwrap().remove("motion_end");
            for n in o["attacks"][0]["box"].as_array_mut().unwrap() {
                *n = json!(n.as_f64().unwrap() / 1.3);
            }
        }
        o["attacks"][0]["at"] = json!(0);
    }
    let routes = [0, 1, 2].map(|v| {
        let fast = v == 1;
        let (rate, cycle, until, spacing) = if fast {
            (258.3, 305, 1270, 48)
        } else {
            (172.2, 464, 3656, 145)
        };
        let motion = &source["stages"][0]["motion"];
        let mut stages: Vec<_> = (0..until)
            .step_by(cycle)
            .map(|start| {
                json!({
                    "motion":motion,"rate":rate,"ms":(until-start).min(cycle),"objects":[]
                })
            })
            .collect();
        for (index, mut item) in junk.iter().cloned().enumerate() {
            let at = (index / 4 * spacing).max(7);
            item["at"] = json!(at % cycle);
            item["scale"] = json!(if fast { 1.3 } else { 1. });
            stages[at / cycle]["objects"]
                .as_array_mut()
                .unwrap()
                .push(item);
        }
        let mut bomb = finish.clone();
        bomb["scale"] = json!(if fast { 1.43 } else { 1.1 });
        stages.push(
            json!({"motion":motion,"rate":rate,"ms":if fast{118}else{58},
          "frame":if fast{1}else{7},"objects":[bomb]}),
        );
        if !fast {
            stages.push(json!({"motion":motion,"rate":rate,"ms":117}));
        }
        let mut row = source.clone();
        row["stages"] = Value::Array(stages);
        row
    });
    variants(
        s,
        [
            "连续投掷，按 X 加速，按 C 提前引爆。",
            "快速投掷并扩大爆炸范围，按 C 提前收尾。",
            "连续投掷，按 X 加速，按 C 提前引爆。",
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
        scene["until"] = json!(4900);
    }
}

fn dragon_mine(s: &mut SkillRecord) {
    const EFFECT: &str = "character/fighter/effect/animation/dragonmine";
    const OBJECT: &str = "passiveobject/character/fighter/animation/dragonmine";
    let routes = [0,1,2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let mut poison = row["stages"][2]["objects"][1].clone();
        let scale = if v == 2 {1.5} else {1.};
        // The box route ends with an explicit poison-end effect. For the
        // other routes only seven ticks are visible before the sample ends.
        let ticks = if v == 1 {5} else {7};
        poison["ms"] = json!(ticks * 500);
        let mut hit = poison["attacks"][0].clone();
        hit["at"] = json!(7);
        hit["end"] = json!(ticks * 500);
        hit["pulses"] = json!(ticks);
        hit["interval"] = json!(502);
        if v==2 {
            poison["scale"] = json!(scale);
            poison["motion"] = json!(format!("{OBJECT}/vp/vpdragonminegroundloopa_00.ani"));
            poison["fx"] = json!([{"motion":format!("{OBJECT}/vp/vpdragonminegroundloopb_00.ani"),"ms":3500}]);
            // Object collision already applies its sprite scale.
            hit["box"] = json!([-269.,-50.,-83.,575.,100.,140.]);
        }
        poison["attacks"] = json!([hit]);
        if v==1 {
            poison["fx"] = json!([{"at":2499,"motion":format!("{OBJECT}/poisonend_dragonmine_bottom.ani")}]);
            row["stages"][2]["objects"][1] = poison;
            return row;
        }
        poison["at"] = json!(236);
        let motion = |suffix:&str| format!("character/fighter/animation/dragonmine{suffix}.ani");
        let boom = json!({
            "id":26049,"ms":750,"motion":format!("{OBJECT}/explosion/boom_dragonmine_boom4.ani"),"rate":172.2,"scale":scale,
            "attacks":[{"slot":"passiveobject/character/fighter/attackinfo/dragonmineboom.atk","at":8,"end":236,"stagger":3,
                "pulses":5,"interval":50,"box":[-328.,-75.,-93.,662.,150.,533.]}]
        });
        row["stages"]=json!([
            {"motion":motion("start"),"ms":147,"rate":172.2,"dx":182,"z":96,
                "fx":[{"motion":format!("{EFFECT}/start_dragonmine_dust.ani")}]},
            {"motion":motion("jumpspin"),"ms":291,"rate":172.2},
            {"motion":motion("drop"),"ms":56,"rate":172.2,"z":0,"arc":-24},
            {"motion":motion("impact"),"ms":459,"rate":172.2,
                "attacks":[{"slot":"90","at":4,"end":36,"pause":13,"box":([-220.,-75.,-57.,440.,150.,205.].map(|n| n*scale))}],
                "fx":[{"motion":format!("{EFFECT}/impact_dragonmine_smash.ani")},
                    {"motion":format!("{EFFECT}/impact_dragonmine_boom_bottom.ani")},
                    {"motion":format!("{EFFECT}/impact_dragonmine_bottom.ani"),"rate":172.2,"scale":scale,"ms":459}]},
            {"motion":motion("boom"),"ms":521,"rate":172.2,"objects":[boom,poison],
                "fx":[{"motion":format!("{EFFECT}/boom_dragonmine_bottom.ani"),"rate":172.2,"scale":scale,"ms":521}]}
        ]);
        row
    });
    variants(
        s,
        [
            "前跳后砸地引爆。按住下原地起跳，空中可直接旋转下落。",
            "前跳投箱并留下毒区。按住下或空中施放时原地投箱。",
            "扩大落地冲击和爆炸范围，按住下或空中施放时原地攻击。",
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
        scene["until"] = json!(4900);
    }
}

fn venom_grab(s: &mut SkillRecord) {
    let ordinary = s.manifest["live"].clone();
    let mut wide = ordinary.clone();
    let blast = &mut wide["stages"][0]["objects"][0];
    // Scale both drawing layers. The attack uses the front layer scale.
    blast["scale"] = json!(1.5);
    blast["fx"][0]["scale"] = json!(1.5);
    variants(
        s,
        [
            "抓取成功后引发延迟爆炸。",
            "扩大抓取成功后的爆炸范围。",
            "抓取成功后引发延迟爆炸。",
        ],
        [ordinary.clone(), wide, ordinary],
    );
}

fn block_buster(s: &mut SkillRecord) {
    let routes = [0,1,2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let phases = row["stages"].as_array_mut().unwrap();
        if v == 2 {
            phases.truncate(2);
        } else {
            // The ordinary finishing blow stops only on contact.
            let end = &mut phases[2];
            end["ms"] = json!(298);
            if v == 1 {end["attacks"] = json!([]);}
            else {
                end["attacks"][0]["pause"] = json!(200);
                end["attacks"][0]["end"] = json!(263);
            }
        }
        let jump = &mut phases[1];
        let pieces = &mut jump["objects"];
        pieces[0]["at"] = json!(150);
        let block = &mut pieces[1];
        block["at"] = json!(150);
        if v == 1 {
            block["attacks"] = json!([]);
            block["motion_end"] = json!(298);
            block["ms"] = json!(1752);
            block["path"] = json!([[0,[0,0,0]],[295,[0,0,0]],[790,[693,0,0]]]);
            block["fx"].as_array_mut().unwrap().truncate(2);
            for (at,ms,name) in [(298,75,"block3"),(373,1088,"talismanblock01_00"),(1461,291,"talismanblock_00")] {
                block["fx"].as_array_mut().unwrap().push(json!({
                    "at":at,"ms":ms,"follow":true,
                    "motion":format!("passiveobject/character/fighter/animation/blockbusterex/throw/{name}.ani")
                }));
            }
        } else if v == 2 {
            let motion=|name:&str|format!("passiveobject/character/fighter/animation/blockbusterex/vp/{name}.ani");
            let mut fx=block["fx"].as_array().unwrap()[..2].to_vec();
            for layer in &mut fx {layer["pos"]=json!([0,0,0]);}
            for (at,ms,name,depth) in [
                (487,910,"vpblockstartfront_01",1),(487,846,"vpblockstartback_00",-1),
                (487,1204,"vpblockstartbottom_01",2),(487,1204,"vpblockloopbottom_00",2),
                (489,1202,"vpblockloop_00",1),(1691,1263,"vpexplosionback_07",-1),
                (1691,1020,"vpexplosionbottom_01",2)
            ] {
                fx.push(json!({"motion":motion(name),"at":at,"ms":ms,"depth":depth}));
            }
            fx.push(json!({"motion":motion("vpexplosionfront_18"),"at":1691,"ms":1380,"scale":1.2}));
            let mut attacks=block["attacks"].take();
            for hit in attacks.as_array_mut().unwrap() {
                hit["slot"]=json!("passiveobject/character/fighter/attackinfo/blockbusterexvpexplosion.atk");
                hit["at"]=json!(hit["at"].as_f64().unwrap()+1398.);
                hit["end"]=json!(hit["end"].as_f64().unwrap()+1398.);
                hit["box"][2]=json!(-114.);
            }
            *block=json!({"id":109128822,"pos":[122,0,0],"at":150,"motion":motion("vpblockstart_00"),
                "ms":3071,"motion_end":487,"fx":fx,"attacks":attacks});
            pieces[0]["attacks"][0]["slot"]=json!("passiveobject/character/fighter/attackinfo/blockbusterexshockwavevp.atk");
        }
        row
    });
    variants(
        s,
        [
            "挥拳引爆砖块，按方向调整跳跃距离。",
            "向前投出砖块，沿途爆炸五次。空中可施放。",
            "落地后留下砖块，延时爆炸。",
        ],
        routes,
    );
    for scene in s.cases["scenarios"].as_array_mut().unwrap() {
        scene["until"] = json!(3600);
    }
}

fn ground_kick(s: &mut SkillRecord) {
    let routes = [0, 1, 2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let ready = &mut row["stages"][0];
        ready["rate"] = json!(if v == 1 { 150 } else { 100 });
        ready["ms"] = json!(if v == 1 { 206 } else { 309 });
        // Both body files create their own draw layers at the frame cue.
        ready["fx"] = json!([]);
        if v == 2 {
            ready["motion"] = json!("character/fighter/animation/groundkicknewreadyvp_body.ani");
        }
        let kick = &mut row["stages"][1];
        if v == 2 {
            kick["motion"] = json!("character/fighter/animation/groundkicknewattackvp_body.ani");
        }
        kick["ms"] = json!(363);
        kick["fx"] = json!([]);
        kick["attacks"] = json!([{"slot":"58","at":5,"pause":300,"stagger":1}]);
        row
    });
    variants(
        s,
        [
            "向前踢出飞沙。",
            "加快起手，踢击时恢复正常速度。",
            "使用强化动作向前踢出飞沙。",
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
}

const BASE: &str = "passiveobject/character/fighter/animation/crazymount";
const BOTTOM: &str = "poisonrigidty/mountattackbottomb_00.ani";

fn wave(small: bool, poison: bool, miss: bool, at: f64) -> Value {
    let (motion, life) = if poison {
        ("110lvepicweapona/mountpoisonattackbottom_00.ani", 1000)
    } else if miss {
        ("mountattackbottoma_00.ani", 300)
    } else {
        (BOTTOM, 840)
    };
    let name = if small {
        "crazymountshockwave"
    } else {
        "crazymountfinishshockwave"
    };
    json!({
        "id": if small {109122849} else {109122850},
        "motion": format!("{BASE}/{motion}"), "pos": [60,0,0], "ms":life, "at":at,
        "scale": if small {1.5} else if miss {3.15} else {3.0},
        "attacks": [{
            "slot": format!("passiveobject/character/fighter/attackinfo/{name}.atk"),
            "stagger":1,"pause":50,"at": if poison {48} else {0},
            "end": if poison {295} else {250}, "box":[-150,-50,0,300,100,60]
        }]
    })
}

fn finish(stage: &mut Value, poison: bool, miss: bool) {
    stage["objects"] = json!([wave(false, poison, miss, 308.)]);
    if !poison {
        let fx = "character/fighter/effect/animation/crazymount";
        stage["fx"] = json!([
            {"motion":format!("{fx}/end_02.ani"),"ms":261,"rate":stage["rate"],"pos":[0,1,0]},
            {"motion":format!("{fx}/end_00.ani"),"ms":392,"rate":stage["rate"],"pos":[0,-1,0],"depth":-1}
        ]);
    }
}

fn mount(s: &mut SkillRecord) {
    let routes = [0, 1, 2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let mut preset = s.manifest["observation"]["empty"]["options"].clone();
        preset["variant"] = json!(v);
        row["empty_options"] = preset;
        finish(&mut row["empty"]["stages"][1], v == 1, true);
        let stages = row["stages"].as_array_mut().unwrap();
        let mut end = stages.pop().unwrap();
        finish(&mut end, v == 1, false);
        if v == 2 {
            let rate = stages[2]["rate"].clone();
            stages[2]["ms"] = json!(478);
            stages[2]["objects"] = json!([wave(true, false, false, 386.)]);
            for hand in ["left", "right", "left", "right", "left"] {
                stages.push(json!({
                    "motion":format!("character/fighter/animation/crazymount{hand}.ani"),
                    "ms":117,"rate":rate,"objects":[wave(true,false,false,0.)]
                }));
            }
        }
        stages.push(end);
        row
    });
    variants(
        s,
        [
            "抓取后骑乘并释放冲击波。",
            "狂 · 霸王拳 VP1，终结时释放毒雾冲击波。",
            "狂 · 霸王拳 VP2，抓取后连打六次。连打期间按 C 提前终结。",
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
    s.cases["scenarios"][2]["until"] = json!(2800);
}
