//! Practice routes for the male Mechanic's deployed units.
use super::variants;
use crate::{SkillCatalog, SkillRecord};
use serde_json::json;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (2, 3) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                122 => hell_march(s),
                121 => terminator(s),
                120 => special_force(s),
                106 => zero_viper(s),
                105 => counterattack(s),
                83 => sparrow_factory(s),
                67 => {
                    s.window_ms = Some(4200);
                    s.cases["scenarios"][0]["until"] = json!(4200);
                }
                63 => tempester(s),
                59 => airdrop(s),
                28 => countdown(s),
                _ => {}
            }
        }
    }
}

fn enable(s: &mut SkillRecord, note: &str, until: u32) {
    s.registration.as_mut().unwrap().controls = Some(crate::Controls {
        tags: vec!["普通".into()],
        notes: vec![note.into()],
        speed: 100.,
        ..Default::default()
    });
    s.cases_schema = crate::CaseSchema::Scenarios;
    s.window_ms = Some(until);
    s.cases = json!({"scenarios":[{
        "type":format!("7142 {}",s.name),
        "inputs":[[0,"A",true],[55,"A",false]],
        "options":{"variant":0,"level":s.level,"dir":1,"x":613,"y":255,"z":0,
            "targets":[{"x":713,"y":255,"mode":"lock"}],"stepMs":4.166667},
        "until":until
    }]});
    s.manifest.as_object_mut().unwrap().remove("trial_state");
}

fn airdrop(s: &mut SkillRecord) {
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    let base = &s.manifest["live"];
    let route = |slots: [u32; 20]| {
        let mut value = base.clone();
        let source = base["delegated"]["objects"].as_array().unwrap();
        let mut units = vec![source[0].clone()];
        // One child clock per deployment, in release order. Zero denotes
        // a support robot. Use the longer historical route for the tail
        // outside the new 5250 ms observation window.
        let mut late = source
            .iter()
            .skip(1)
            .filter(|o| o["at"].as_f64().unwrap() > 5250.);
        for clock in slots {
            let mut child = source[if clock == 0 { 1 } else { 2 }].clone();
            let at = if clock == 0 {
                late.next().unwrap()["at"].as_f64().unwrap()
            } else {
                f64::from(clock)
            };
            child["at"] = json!(at);
            child["attacks"][0]["at"] = json!(3.);
            units.push(child);
        }
        value["delegated"]["objects"] = json!(units);
        value
    };
    let routes = [
        route([
            3923, 3469, 0, 4036, 4132, 0, 4173, 4635, 4781, 4823, 4798, 5450, 5670, 5840, 0, 0,
            6070, 6290, 6540, 6770,
        ]),
        route([
            0, 3467, 0, 4047, 4622, 4108, 0, 4691, 4713, 4762, 5420, 5640, 5830, 0, 6090, 6250,
            6430, 0, 0, 0,
        ]),
        route([
            3880, 3429, 0, 0, 3430, 3939, 3939, 3905, 3895, 3934, 0, 0, 4463, 4451, 4433, 4917, 0,
            4904, 4933, 4921,
        ]),
    ];
    variants(
        s,
        [
            "运输机分批投放 20 台机器人。",
            "分批投放，保留支援机型差异。",
            "在较窄区域同时投放 20 台机器人。",
        ],
        routes,
    );
}

fn tempester(s: &mut SkillRecord) {
    enable(s, "按技能键召唤风暴。", 10600);
    let route = |objects: Vec<serde_json::Value>, notify: u32| {
        json!({
            "key":"2:3:63","action":136,"level":s.level,"stages":[],
            "delegated":{"passive":119,"notify_seq":notify,"objects":objects}
        })
    };
    let volley = |volleys: [u32; 2], pairs: [u32; 3]| {
        let mut objects = vec![];
        for start in volleys {
            for i in 0..7 {
                objects.push(
                    json!({"id":28000,"at":start+i*100,"ms":9,"rate":100,"pos":[0,0,-110],
                    "motion":"passiveobject/character/gunner/animation/tempester/dummy.ani",
                    "attacks":[{"slot":"gun","at":1,"end":9,"box":[-101,-51,-100,202,104,200]}]}),
                );
            }
        }
        for start in pairs {
            for (offset, flight) in [(0, 650), (150, 630)] {
                objects.push(json!({"id":22225,"at":start+offset,"ms":flight+600,"rate":100,
                    "pos":[15,10,101],"motion":"passiveobject/character/gunner/animation/tempester/missile.ani",
                    "motion_end":flight,"path":[[0,[0,0,0]],[275,[88,-4,98]],[flight,[49,-10,-68]]],
                    "attacks":[{"slot":"missile","at":flight,"end":flight+20,"box":[-10,-10,-11,22,20,22]}],
                    "fx":[{"at":flight,"motion":"passiveobject/character/gunner/animation/tempester/expairdodge.ani","rate":100,"ms":600}]}));
            }
        }
        objects.sort_by_key(|o| o["at"].as_u64());
        route(objects, 2229)
    };
    let crash = route(
        vec![json!({"id":22226,"at":9046,"ms":405,"rate":100,
        "pos":[0,0,0],"motion":"passiveobject/common/animation/fireexplosion.ani",
        "attacks":[{"slot":"crash","at":3,"end":405,"box":[-142.35,-87.6,-109.5,284.7,175.2,219]}]})],
        2228,
    );
    // Both normal routes can choose either opener. Use the two complete
    // missile-first samples to keep the second attack cycle playable.
    variants(
        s,
        [
            "召唤风暴，向目标发射导弹与机枪弹。",
            "召唤风暴，交替发射双导弹与七连射。",
            "快速部署，延时撞向目标并爆炸。",
        ],
        [
            volley([2051, 6112], [1084, 3259, 5281]),
            volley([1951, 6984], [1084, 3162, 5168]),
            crash,
        ],
    );
}

fn sparrow_factory(s: &mut SkillRecord) {
    s.window_ms = Some(2900);
    s.cases["scenarios"][0]["until"] = json!(2900);
    let mut carpet = s.manifest["live"].clone();
    let shoot = &mut carpet["stages"][1];
    let plane = shoot["fx"][0].clone();
    let explosion = shoot["fx"][1].clone();
    shoot["fx"] = json!([plane]);
    let mut rows = vec![];
    // Four successive passes of three explosions. Each position is
    // relative to the fixed bombing zone, not the moving gunner.
    for pass in 0..4 {
        for lane in [-70, 0, 70] {
            let mut fx = explosion.clone();
            fx["at"] = json!(7 + 225 * pass);
            fx["pos"] = json!([9 + 322 * pass, lane, 0]);
            rows.push(fx);
        }
    }
    shoot["objects"][0]["fx"] = json!(rows);
    let mut single = carpet.clone();
    let area = &mut single["stages"][1]["objects"][0];
    let mut hit = area["attacks"][0].clone();
    hit["end"] = json!(1010.);
    area["attacks"] = json!([hit]);
    variants(
        s,
        [
            "轰炸区域内每个目标命中一次。",
            "四排轰炸，每个目标命中一次。",
            "轰炸区域连续命中八次。",
        ],
        [single.clone(), single, carpet],
    );
}

fn counterattack(s: &mut SkillRecord) {
    enable(s, "设置反击者，爆炸时释放三台子机。", 14000);
    let route = |variant: u32, first: u32, last: u32, positions: [[i32; 2]; 4]| {
        let objects=positions.into_iter().enumerate().map(|(i,[x,y])|{
            let main=i==0;
            let area=if !main {[-210.6,-129.6,-162.,421.2,259.2,324.]}
                else if variant==1 {[-599.3,-368.8,-461.,1198.6,737.6,922.]}
                else {[-460.85,-283.6,-354.5,921.7,567.2,709.]};
            // Both disabled phases still register and release a collision
            // clock but their negative attack values never settle a hit.
            let enabled=if main {variant!=2}else{variant!=1};
            let mut o=json!({"id":22215,"at":if main{first}else{last},"ms":405,"rate":100,
                "motion":"passiveobject/common/animation/fireexplosion.ani","pos":[x,y,30]});
            if enabled{
                o["attacks"]=json!([{"at":3,"end":405,"slot":if main{"attack1"}else{"attack2"},"box":area}]);
            }
            o
        }).collect::<Vec<_>>();
        json!({"key":"2:3:105","action":132,"level":s.level,"stages":[],
            "delegated":{"passive":119,"notify_seq":2228,"objects":objects}})
    };
    variants(
        s,
        [
            "反击者爆炸后释放三台延时爆破者。",
            "扩大主爆炸范围，子机仍部署但不结算伤害。",
            "主机分裂，由三台子机分别结算爆炸。",
        ],
        [
            route(0, 3935, 12666, [[100, 10], [67, -6], [113, -3], [66, 28]]),
            route(1, 3932, 12661, [[80, -10], [40, 1], [75, -23], [67, -11]]),
            route(2, 3962, 12804, [[80, -10], [122, -31], [120, -26], [75, 1]]),
        ],
    );
}

fn zero_viper(s: &mut SkillRecord) {
    enable(s, "放置零式毒蛇炮。", 8250);
    const DIR: &str = "passiveobject/character/gunner/animation";
    let route = |v| {
        let mut shots = vec![];
        if v == 0 {
            for i in 0..40 {
                shots.push(json!({"id":22016,"at":789.+151.4*f64::from(i),"ms":1017,"rate":100,
                    "motion":format!("{DIR}/exsviperbulletnormal.ani"),"pos":[55,-1,66],
                    "velocity":[590,0,0],"attacks":[{"at":1,"end":1017,"slot":"bullet","box":[-16,-10,-16,32,20,32]}]}));
            }
        }
        if v < 2 {
            let (count, period, muzzle, z) = if v == 0 {
                (18, 334.6, 50, 65)
            } else {
                (15, 101., 90, 70)
            };
            for i in 0..count {
                let at = 790. + period * f64::from(i);
                shots.push(json!({"id":20111,"at":at,"ms":565,"rate":100,
                    "motion":format!("{DIR}/exslaser/firevolt_laserfire.ani"),"pos":[muzzle,2,z]}));
                if v == 0 {
                    // Default stationary bag intersects the regular muzzle.
                    // The extended VP1 beam starts beyond the bag.
                    shots.push(json!({"id":30582,"at":at+4.,"ms":8,"rate":100,
                        "motion":format!("{DIR}/tempester/dummy.ani"),"pos":[0,0,0]}));
                }
            }
        } else {
            for i in 0..5 {
                shots.push(json!({"id":109127764,"at":792+1003*i,"ms":1770,"rate":100,"pos":[0,0,0],
                    "motion":format!("{DIR}/robotexsex/robotexsexvpexplosion_03.ani"),
                    "attacks":[{"at":264,"end":390,"slot":"explosion","box":[-180,-60,0,360,150,200]}]}));
            }
        }
        shots.sort_by(|a, b| {
            a["at"]
                .as_f64()
                .unwrap()
                .total_cmp(&b["at"].as_f64().unwrap())
        });
        json!({"key":"2:3:106","action":135,"level":s.level,"stages":[],
            "delegated":{"passive":119,"notify_seq":2228,"objects":shots}})
    };
    variants(
        s,
        [
            "机枪与激光交替射击。",
            "连续发射 15 道激光，贴近目标时可后退再施放。",
            "自动追踪目标，发动五次延迟爆炸。",
        ],
        [route(0), route(1), route(2)],
    );
}

fn special_force(s: &mut SkillRecord) {
    s.window_ms = Some(15800);
    s.cases["scenarios"][0]["until"] = json!(15800);
    let route = s.manifest["live"].clone();
    // The five verified body/child bindings stay intact. Runtime chooses
    // which members detonate, their locations and the fuse for each VP.
    variants(
        s,
        [
            "五台机器人分头追击并爆炸。",
            "四台机器人追击，保留第五台支援机。",
            "五台机器人同时传送至目标引爆。",
        ],
        [route.clone(), route.clone(), route],
    );
}

fn terminator(s: &mut SkillRecord) {
    s.window_ms = Some(18100);
    s.cases["scenarios"][0]["until"] = json!(18100);
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    let clip =
        |name: &str| format!("passiveobject/character/gunner/animation/dimensionrunner/{name}.ani");
    let route = |v: u32| {
        let mut route = s.manifest["live"].clone();
        let mut body = route["stages"][1]["objects"][0].clone();
        let mut children = Vec::new();
        if v < 2 {
            let (ready, fire, finish) = if v == 0 {
                (1450, 1436, 3650)
            } else {
                (1090, 510, 2365)
            };
            body["ms"] = json!(finish);
            body["motion_end"] = json!(ready);
            body["fx"] = json!([
                {"motion":clip("new/dimensionrunnerfire_body"),"at":ready,"follow":true,"ms":fire,"rate":100},
                {"motion":clip("new/dimensionrunnersuicideready_body"),"at":ready+fire,"follow":true,"ms":finish-ready-fire,"rate":100}
            ]);
            if v == 0 {
                // Only the invisible area deals the 18 regular hits. The
                // seven salvos of three missiles have no individual strike.
                children.push(json!({"id":26801,"at":1457,"ms":1710,"pos":[120,0,0],
                    "attacks":[{"slot":"passiveobject/character/gunner/attackinfo/dimensionrunnergrenade.atk",
                    "at":505,"end":1710,"pulses":18,"interval":70,"box":[-50,-90,-3,453,180,166]}]}));
            }
            let salvos: &[i32] = if v == 0 {
                &[1512, 1712, 1916, 2121, 2334, 2535, 2739]
            } else {
                &[1136, 1305, 1477]
            };
            let ports = [[19, 1, 148], [-27, 1, 149], [-56, 1, 127], [58, 1, 125]];
            let impact = if v == 0 {
                "new/missileexplosion_04"
            } else {
                "new/missileexplosiontalisman_03"
            };
            let life = if v == 0 { 965 } else { 1070 };
            for (j, at) in salvos.iter().enumerate() {
                for i in 0..3 {
                    let port = ports[if v == 0 {
                        [
                            [0, 1, 2],
                            [0, 3, 1],
                            [3, 1, 2],
                            [3, 1, 2],
                            [0, 3, 2],
                            [0, 3, 2],
                            [3, 1, 2],
                        ][j][i]
                    } else {
                        [[0, 1, 2], [3, 1, 2], [0, 3, 1]][j][i]
                    }];
                    let flight = if v == 0 {
                        [
                            [730, 722, 688],
                            [710, 710, 689],
                            [686, 740, 777],
                            [647, 632, 713],
                            [651, 777, 739],
                            [659, 718, 704],
                            [603, 736, 599],
                        ][j][i]
                    } else {
                        [[756, 681, 697], [697, 845, 571], [625, 637, 711]][j][i]
                    };
                    let scale = if v == 0 { 1. } else { 1.1 };
                    let mut missile = json!({"id":26799,"at":at,"ms":flight+life,"pos":port,"motion":clip("new/missile_01"),"rate":100,"scale":scale,"motion_end":flight,
                        "fx":[{"at":flight,"ms":life,"motion":clip(impact),"scale":scale,"rate":100,"follow":true}]});
                    if v == 1 {
                        missile["attacks"] = json!([{"at":flight,"end":flight+90,"slot":"passiveobject/character/gunner/attackinfo/dimensionrunnerexptalisman.atk","box":[-149.6,-60.5,-100.1,300.3,150.7,220]}]);
                    }
                    children.push(missile);
                }
            }
        } else {
            body["ms"] = json!(6855);
            body["fx"][0]["ms"] = json!(2080);
            let layers = body["fx"].as_array_mut().unwrap();
            layers.push(json!({"motion":clip("vp/dash/dimensionrunner_dashbody"),"at":2080,"follow":true,"ms":310,"rate":100}));
            layers.push(json!({"motion":clip("vp/stay/dimensionrunner_body"),"at":2390,"follow":true,"ms":3170,"rate":100}));
            layers.push(json!({"motion":clip("vp/suicide/dimensionrunner_gundrop"),"at":5560,"follow":true,"ms":160,"rate":100}));
            for i in 0..8 {
                children.push(json!({"id":25717,"at":2402+i*437,"ms":500,"rate":100,"motion":clip("dimensionrunner_gunsmoke"),"pos":[103,0,95],
                    "attacks":[{"at":2,"end":60,"slot":"passiveobject/character/gunner/attackinfo/dimensionrunnershotgunshoot.atk","box":[11,-60,-105,233,120,200]}]}));
            }
        }
        let at = [3655, 2368, 6865][v as usize];
        children.push(json!({"id":26800,"at":at,"ms":1070,"rate":100,"scale":1.69,
            "motion":clip("new/suisideexplosionb_04"),
            "attacks":[{"at":3,"end":130,"slot":"passiveobject/character/gunner/attackinfo/dimensionrunnersuiside.atk","box":[-236.6,-92.95,-25.35,479.96,185.9,476.58]}]}));
        children.insert(0, body);
        route["stages"][1]["objects"] = json!(children);
        route
    };
    variants(
        s,
        [
            "发射七轮导弹，持续轰炸前方区域后自爆。",
            "三轮共九枚导弹分开爆炸，随后自爆。",
            "追踪目标连续射击八次，冲向目标自爆。",
        ],
        [route(0), route(1), route(2)],
    );
}

fn hell_march(s: &mut SkillRecord) {
    s.window_ms = Some(6500);
    s.cases["scenarios"][0]["until"] = json!(6500);
    s.cases["scenarios"][0]["options"]["stepMs"] = json!(4.166667);
    let phase = &mut s.manifest["live"]["stages"][0];
    let source = phase["objects"].as_array().unwrap();
    let clip =
        |name: &str| format!("passiveobject/character/gunner/animation/hellmarch/{name}.ani");
    let mut objects = vec![source[0].clone()];
    objects[0]["ms"] = json!(3080);
    // Preserve both opposing formations, including the mirrored blue
    // leader and its six followers. Finish the march after actor recovery.
    for old in source
        .iter()
        .filter(|o| matches!(o["id"].as_u64(), Some(26715 | 26716 | 25681)))
    {
        let soldier = old["id"] == 25681;
        let (dir, name, steps, at, blast, scale, life) = if soldier {
            ("soldier", "soldier", 3, 1957, 4232, 0.9, 3550)
        } else {
            (
                if old["id"] == 26716 {
                    "leaderred"
                } else {
                    "leaderblue"
                },
                "leader",
                4,
                1602,
                4710,
                1.,
                if old["id"] == 26716 { 4345 } else { 4520 },
            )
        };
        let motion = |pose: &str| clip(&format!("{dir}/{name}_{pose}"));
        let mut path = vec![json!([0, [0, 0, 0]])];
        let mut fx = vec![];
        for step in 0..steps {
            let start = step * 353;
            path.push(json!([start + 45, [96 * step + 63, 0, 0]]));
            path.push(json!([start + 103, [96 * (step + 1), 0, 0]]));
            path.push(json!([start + 353, [96 * (step + 1), 0, 0]]));
            if step > 0 {
                let pose = if (step + i32::from(soldier)) % 2 == 0 {
                    "leftfootmove"
                } else {
                    "rightfootmove"
                };
                fx.push(json!({"motion":motion(pose),"at":start,"ms":353,"scale":scale,"rate":250,"follow":true}));
            }
        }
        for (pose, begin, end) in [("sir", 3018, 4065), ("readytoexplosion", 4065, blast)] {
            fx.push(json!({"motion":motion(pose),"at":begin-at,"ms":end-begin,"scale":scale,"rate":100,"follow":true}));
        }
        fx.push(json!({"motion":clip("bombnew/explosion_04"),"at":blast-at,"ms":life+at-blast,"pos":[0,0,78],"scale":if soldier {0.73}else{0.95},"rate":100,"follow":true}));
        objects.push(json!({"id":old["id"],"pos":old["pos"],"reverse":old["reverse"]==true,"motion":motion("leftfootmove"),
            "at":at,"ms":life,"rate":250,"motion_end":353,"scale":scale,"path":path,"fx":fx}));
    }
    // Four widening pairs of push fields make three non-damaging contacts
    // each. Only the final single field produces nine explosion hits.
    for (n, (at, ms, x0, w0, x1, w1)) in [
        (1609, 380, 19, 121, 860, 121),
        (1980, 375, -31, 267, 764, 267),
        (2351, 405, -51, 403, 668, 383),
        (2720, 344, -51, 550, 501, 550),
    ]
    .into_iter()
    .enumerate()
    {
        objects.push(
            json!({"id":109064719+n,"at":at,"pos":[-70,-114,0],"ms":ms,"rate":100,
            "motion":clip(&format!("hellmarchdummy{}",n+2)),
            "attacks":[{"at":3,"end":50,"pulses":3,"interval":18,
                "slot":"passiveobject/character/gunner/attackinfo/hellmarchmoveattack.atk",
                "windows":[[3,[[x0,0,-130,w0,220,300],[x1,0,-130,w1,220,300]]]]}]}),
        );
    }
    objects.push(
        json!({"id":109064717,"at":4227,"pos":[-70,-114,0],"ms":704,"rate":100,
        "motion":clip("hellmarchdummyexplosion"),
        "attacks":[{"at":3,"end":495,"pulses":9,"interval":60,
            "slot":"passiveobject/character/gunner/attackinfo/hellmarchexplosion.atk",
            "box":[-187,-50,-315,1243,300,500]}]}),
    );
    objects.sort_by(|l, r| {
        l["at"]
            .as_f64()
            .unwrap()
            .total_cmp(&r["at"].as_f64().unwrap())
    });
    phase["objects"] = json!(objects);
}

fn countdown(s: &mut SkillRecord) {
    enable(s, "按技能键在前方放置爆破者，倒计时结束时原地爆炸。", 9900);
    s.manifest["live"] = json!({
        "key":"2:3:28","action":131,"level":s.level,"stages":[],
        "delegated":{"passive":119,"notify_seq":2228,"objects":[{
            "id":22215,"at":9110,"ms":405,"rate":100,"pos":[100,10,30],
            "motion":"passiveobject/common/animation/fireexplosion.ani",
            "attacks":[{"slot":"EZ-8","at":4,"end":405,"stagger":1,
                "box":[-210.6,-129.6,-162,421.2,259.2,324]}]
        }]}
    });
}
