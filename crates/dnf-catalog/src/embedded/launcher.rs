//! Launcher practice routes, keyed separately from other gunner branches.
use super::variants;
use crate::{SkillCatalog, SkillRecord};
use serde_json::json;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (2, 2) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                334 => mldrs(s),
                275 => msc7(s),
                123 => seismic_wave(s),
                108 => stinger_sw(s),
                107 => plasma(s),
                75 => stinger(s),
                71 => extruder(s),
                54 => s.cases["scenarios"][0]["until"] = json!(7800),
                45 => quantum(s),
                38 => fm31(s),
                _ => {}
            }
        }
    }
}

fn extruder(s: &mut SkillRecord) {
    let controls = s.registration.as_mut().unwrap().controls.as_mut().unwrap();
    controls.tags = vec!["VP2".into()];
    controls.notes = vec!["在前方放置压缩量子炮，收招后自动引爆。".into()];
    let scene = &mut s.cases["scenarios"][0];
    scene["type"] = json!("7142 VP 2");
    scene["until"] = json!(3300);
    // The original preview ended just before the explosion.
    let objects = &mut s.manifest["live"]["stages"][1]["objects"];
    objects[0]["ms"] = json!(202);
    let shot = &mut objects[1];
    shot["at"] = json!(207);
    shot["ms"] = json!(2985);
    shot["fx"][2]["ms"] = json!(726);
    shot["fx"].as_array_mut().unwrap().push(json!({
        "motion":format!("passiveobject/{GUNNER}/extruder/vp/explosion/extrudervpexplosion_01.ani"),
        "at":2143,"ms":840,"rate":100,"follow":true
    }));
    shot["attacks"] = json!([{
        "at":2143,"end":2463,"slot":"passiveobject/character/gunner/attackinfo/extrudercpexp.atk","pause":20,
        "windows":[
            [2143,[[-99,-30,-50,199,60,100],[-50,-30,-98,100,60,198],[-74,-60,-68,145,120,144],[-50,-90,-50,100,180,100]]],
            [2228,[[-157,-60,-60,319,120,120],[-60,-60,-130,120,120,266],[-90,-90,-90,180,180,180]]]
        ]
    }]);
}

fn mldrs(s: &mut SkillRecord) {
    let objects = &mut s.manifest["live"]["stages"][0]["objects"];
    // The push-out detector has a hit call, but no damage summary.
    assert_eq!(objects[1]["id"], 109064029);
    objects[1]["attacks"] = json!([]);
    let missile = &mut objects[2];
    assert_eq!(missile["id"], 109064028);
    missile["ms"] = json!(2174);
    missile["fx"][0]["ms"] = json!(2024);
    s.cases["scenarios"][0]["until"] = json!(3300);
}

fn fm31(s: &mut SkillRecord) {
    // This import only contains the two-grenade VP2 route.
    let controls = s.registration.as_mut().unwrap().controls.as_mut().unwrap();
    controls.tags = vec!["VP2".into()];
    controls.notes = vec!["连续发射两枚榴弹，撞击后爆炸并产生后坐力。".into()];
    s.cases["scenarios"][0]["type"] = json!("7142 VP 2");
}

fn quantum(s: &mut SkillRecord) {
    let base = s.manifest["live"].clone();
    let mut mini = base.clone();
    mini["stages"][0] =
        json!({"motion":format!("{GUNNER}/uraniumbombready.ani"),"rate":161.6,"ms":215});
    let objects = &mut mini["stages"][1]["objects"];
    objects[0]["at"] = json!(7);
    objects[1] = json!({
        "id":109049302,"at":109,"ms":2850,"motion":format!("passiveobject/{GUNNER}/uraniumbomb/minibomb/attackbox.ani"),"scale":1.3575,
        "attacks":[{"slot":"passiveobject/character/gunner/attackinfo/miniuraniumbomb.atk","at":1050,"end":1776,"pulses":10,"interval":80,
            "windows":[[1050,[[-271.5,-54.3,-122.175,543,108.6,203.625],[-217.2,-81.45,-122.175,434.4,162.9,366.525],[-162.9,-108.6,-122.175,325.8,217.2,447.975]]]]}]
    });
    let mut big = base.clone();
    let dir = format!("passiveobject/{GUNNER}/uraniumbomb/vp2");
    let layers = [json!({"motion":format!("{dir}/cloud_dodge.ani"),"at":918,"ms":1255})];
    big["stages"][0]["ms"] = json!(9);
    big["stages"][1]["objects"][1] = json!({
        "id":109129286,"at":107,"ms":2175,"motion":format!("{dir}/missile.ani"),"motion_end":918,"scale":1.5,
        "pos":[-550,0,700],"path":[[0,[0,0,0]],[107,[51,0,-51]],[212,[139,0,-139]],[315,[264,0,-264]],[419,[428,0,-428]],[524,[629,0,-629]],[559,[708,0,-700]]],
        "fx":layers,"attacks":[{"slot":"passiveobject/character/gunner/attackinfo/uraniumbombexp.atk","at":918,"end":1675,
            "windows":[[918,[[-407,-81.4,-183.15,814,162.8,305.25],[-325.6,-122.1,-183.15,651.2,244.2,549.45],[-244.2,-162.8,-183.15,488.4,325.6,671.55]]]]}]
    });
    variants(
        s,
        [
            "投下量子爆弹，弹体和爆炸分别命中。",
            "锁定前方目标，连续投放小型爆弹，分十次结算。",
            "投放大型量子爆弹，落地后集中爆炸一次。",
        ],
        [base, mini, big],
    );
    s.cases["scenarios"][1]["until"] = json!(3300);
}

fn stinger(s: &mut SkillRecord) {
    // The original import is the VP1 lock-on path. The dispersed rounds
    // are independent visuals with a single shared attack object.
    let locked = s.manifest["live"].clone();
    let spread = |fast: bool| {
        let mut row = locked.clone();
        let ready = &mut row["stages"][0];
        if fast {
            ready["rate"] = json!(317.2);
            ready["ms"] = json!(300);
            let hit = &mut ready["attacks"][0];
            hit["at"] = json!(61);
            hit["end"] = json!(110);
            hit["windows"][0][0] = json!(61);
            hit["windows"][1][0] = json!(92);
            for (i, f) in ready["fx"].as_array_mut().unwrap().iter_mut().enumerate() {
                f["at"] = json!(if i == 0 { 256 } else { 299 });
                if i == 0 {
                    f["ms"] = json!(44);
                    f["rate"] = json!(317.2);
                }
            }
        }
        let (split, flight, x, z, size) = if fast {
            (305, 445, 262, 257, 1.68)
        } else {
            (203, 572, 212, 234, 1.2)
        };
        let dir = format!("passiveobject/{GUNNER}/stinger");
        let path = if fast {
            json!([
                [0, [0, 0, 0]],
                [150, [68, 0, 57]],
                [305, [141, 0, 94]],
                [450, [206, 0, 105]],
                [600, [275, 0, 96]],
                [750, [344, 0, 63]],
                [900, [413, 0, 9]]
            ])
        } else {
            json!([
                [0, [0, 0, 0]],
                [133, [61, 0, 53]],
                [203, [91, 0, 71]],
                [400, [184, 0, 104]],
                [533, [244, 0, 102]],
                [666, [307, 0, 84]],
                [800, [367, 0, 47]]
            ])
        };
        let mut objects = vec![
            json!({"id":22240,"at":4,"pos":[121,-1,163],"ms":split+600,"path":path,
                "motion":format!("{dir}/mainnormal.ani"),"motion_end":split,
                "fx":[
                    {"at":0,"depth":1,"motion":format!("{dir}/maindodge.ani"),"ms":split,"follow":true},
                    {"at":split-100,"depth":2,"motion":format!("{dir}/maindisjointeffect.ani"),"ms":100,"follow":true},
                    {"at":split,"motion":format!("{dir}/maindisjoint.ani"),"ms":600,"follow":true}
                ]
            }),
        ];
        let offsets: &[(f64, f64)] = if fast {
            &[
                (-31., 33.),
                (-104., 17.),
                (-116., -9.),
                (-60., -30.),
                (31., -33.),
                (104., -17.),
                (116., 9.),
                (60., 30.),
            ]
        } else {
            &[
                (-44., 35.),
                (-127., 6.),
                (-83., -28.),
                (44., -35.),
                (127., -6.),
                (83., 28.),
            ]
        };
        for &(dx, dy) in offsets {
            let path = [0., 0.25, 0.5, 0.75, 1.].map(|u| {
                let planar = u * (if fast { 1.5 - 0.5 * u } else { 2. - u });
                let fall = u
                    * (if fast {
                        0.48 + 0.52 * u
                    } else {
                        0.62 + 0.38 * u
                    });
                (
                    u * flight as f64,
                    [dx * planar, dy * planar, -(z as f64) * fall],
                )
            });
            objects.push(
                json!({"id":22241,"at":4+split,"pos":[x,-1,z],"ms":flight+770,"path":path,
                    "motion":format!("{dir}/subnormal.ani"),"motion_end":flight,
                    "fx":[
                        {"at":0,"depth":1,"motion":format!("{dir}/subdodge.ani"),"ms":flight,"follow":true},
                        {"at":flight,"depth":-1,"motion":format!("{dir}/expnormal.ani"),"ms":770},
                        {"at":flight,"depth":0,"motion":format!("{dir}/expdodge.ani"),"ms":770},
                        {"at":flight,"depth":1,"motion":format!("{dir}/expfloornormal.ani")},
                        {"at":flight,"depth":2,"motion":format!("{dir}/expfloordodge.ani")}
                    ]
                }),
            );
        }
        objects.push(json!({"id":38953,"at":4+split+flight,"pos":[x,-1,0],"ms":300,"motion":format!("{dir}/attackbox.ani"),"scale":size,
            "attacks":[{"slot":"passiveobject/character/gunner/attackinfo/stinger.atk","at":2,"end":300,"box":[-175,-60,-30,352,110,200],"pulses":5,"interval":45,"pause":30}]
        }));
        row["stages"][1]["objects"] = json!(objects);
        row
    };
    let normal = spread(false);
    let fast = spread(true);
    variants(
        s,
        [
            "六枚刺弹落地，共用五次爆炸判定。",
            "前方有目标时改为一次集中爆炸，未锁定时散射。",
            "加快起手，八枚刺弹覆盖更大范围。",
        ],
        [normal, locked, fast],
    );
}

fn plasma(s: &mut SkillRecord) {
    let mut floor = s.manifest["live"].clone();
    // Hits on the travelling field are target-dependent. Its update
    // controls both the loop and the attached discharges.
    floor["stages"][1]["fx"] = json!([]);
    floor["stages"][1]["objects"][1] = json!({
        "id":109129299,"at":104,"ms":4000,"pos":[200,0,0],
        "motion":format!("passiveobject/{GUNNER}/plasmaboost/vp/plasmaboostcpcirclestart_00.ani")
    });
    let beam = |quick: bool| {
        let mut row = floor.clone();
        let life = if quick { 125 } else { 250 };
        let fx = "character/gunner/effect/animation/plasmaboost/gunner";
        row["stages"] = json!([
            {"motion":format!("{GUNNER}/plasmabooststart_body.ani"),"ms":187,"rate":211.4,
            "attacks":[{"slot":"4","at":93,"end":162,"box":[-22,-15,54,125,30,187]}],
            "fx":[{"motion":format!("{fx}/startbackglow.ani"),"at":164,"depth":-1,"follow":true},
                  {"motion":format!("{fx}/startfrontglow_00.ani"),"at":164,"follow":true},
                  {"motion":format!("passiveobject/{GUNNER}/plasmaboost/plasmaboostlaserend_00.ani"),"at":164+life,"pos":[106,0,80]}],
            "objects":[{"id":26636,"motion":format!("passiveobject/{GUNNER}/plasmaboost/plasmaboostlaserloop_00.ani"),"at":164,"ms":life,"pos":[106,0,80],
                "attacks":[{"at":3,"end":life,"slot":"passiveobject/character/gunner/attackinfo/plasmaboost.atk","windows":[[3,[[85,-40,-50,65,80,100],[150,-40,-100,425,80,200],[-9,-40,-50,94,80,100]]]]}]}]},
            {"motion":format!("{GUNNER}/plasmaboostend_body.ani"),"rate":if quick{2737.8}else{5202.},"ms":if quick{12}else{8}}
        ]);
        row
    };
    variants(
        s,
        [
            "架起武器向前放射等离子光束。",
            "缩短光束的持续时间。",
            "在前方生成缓慢移动的放电区域。",
        ],
        [beam(false), beam(true), floor],
    );
    s.cases["scenarios"][2]["until"] = json!(4250);
}

fn stinger_sw(s: &mut SkillRecord) {
    let routes=[0,1,2].map(|v|{
        let mut row=s.manifest["live"].clone();
        let shot=&mut row["stages"][1];
        // The main missile controls the split, acquisition and landing
        // points. The imported four rounds assumed a fixed target.
        shot["objects"].as_array_mut().unwrap().truncate(1);
        if v==2{
            shot["fx"]=json!([]);
            shot["objects"][0]=json!({
                "id":109115278,"at":5,"ms":2160,"pos":[121,-1,163],"motion":format!("passiveobject/{GUNNER}/fm92stingersw/main_normal.ani")
            });
        }
        row
    });
    variants(
        s,
        [
            "四枚子弹依次落下，前方有目标时追踪。",
            "六枚子弹向锁定目标散开，共用六次判定。",
            "主弹升空后从上方返回，可锁定身后目标。",
        ],
        routes,
    );
    for case in s.cases["scenarios"].as_array_mut().unwrap() {
        case["until"] = json!(3150);
    }
}

fn seismic_wave(s: &mut SkillRecord) {
    let mut normal = s.manifest["live"].clone();
    let dir = format!("passiveobject/{GUNNER}/seismicwave");
    let fire = &mut normal["stages"][1];
    fire["fx"] = json!([]);
    fire["objects"].as_array_mut().unwrap().truncate(2);
    let device = &mut fire["objects"][1];
    // The import incorporated three hit stops before the pulse train.
    // Use active time so a miss also starts and ends the pulses earlier.
    device["path"] = json!([
        [0, [0, 0, 0]],
        [140, [0, 0, -98]],
        [220, [0, 0, -242]],
        [291, [0, 0, -419]],
        [352, [0, 0, -600]]
    ]);
    device["ms"] = json!(4470);
    device["motion_end"] = json!(355);
    device["fx"][0]["at"] = json!(355);
    device["fx"][0]["ms"] = json!(1285);
    device["fx"][1]["at"] = json!(357);
    let fx = device["fx"].as_array_mut().unwrap();
    fx.truncate(2);
    for n in 0..6 {
        fx.push(json!({"at":1640+225*n,"motion":format!("{dir}/loop/loop_seismicwave.ani"),"rate":400,"ms":225,"follow":true}));
    }
    fx.push(
        json!({"at":2990,"motion":format!("{dir}/end/end_exp_dodge.ani"),"ms":1480,"follow":true}),
    );
    let hits = &mut device["attacks"];
    hits[0]["end"] = json!(355);
    hits[1]["at"] = json!(357);
    hits[1]["end"] = json!(769);
    hits[1]["windows"][0][0] = json!(357);
    hits[1]["windows"][1][0] = json!(445);
    hits[2]["at"] = json!(1160);
    hits[2]["end"] = json!(1326);
    hits[2]["windows"][0][0] = json!(1160);
    hits[2]["windows"][1][0] = json!(1243);
    hits.as_array_mut().unwrap().push(json!({"at":3470,"end":3860,"slot":"passiveobject/character/gunner/attackinfo/seismicwave/endexplosion.atk",
        "windows":[[3470,[[-223,-50,-50,439,100,426]]],[3550,[[-222,-50,-50,447,100,407]]],[3670,[[-232,-50,-50,468,100,407]]]]}));
    for h in hits.as_array_mut().unwrap() {
        h["pause"] = json!(50);
    }
    let mut charged = normal.clone();
    let tal = format!("{dir}/talisman");
    let layers=[(350,675,"startfront_00",1),(350,675,"startbottom_00",-1),(1025,410,"charge_02",1),(1025,410,"charge_ottom_00",-1),(1435,565,"endfront_00",1),(1435,565,"endbottom_00",-1),(2000,1180,"endexplosion_20",1)]
        .map(|(at,ms,name,depth)|json!({"at":at,"ms":ms,"motion":format!("{tal}/{name}.ani"),"depth":depth,"follow":true}));
    charged["stages"][1]["objects"][1] = json!({
        "id":109070316,"at":110,"ms":3180,"pos":[150,0,600],"motion":format!("{tal}/drop_00.ani"),"motion_end":350,
        "path":[[0,[0,0,0]],[175,[0,0,-150]],[260,[0,0,-330]],[350,[0,0,-600]]],"fx":layers,
        "attacks":[{"at":1656,"end":1940,"pause":50,"slot":"passiveobject/character/gunner/attackinfo/seismicwave/talisman/end.atk","box":[-261,-62,-50,522,124,124]},
            {"at":2000,"end":2410,"pause":50,"slot":"passiveobject/character/gunner/attackinfo/seismicwave/talisman/endexplosion.atk","box":[-223,-50,-38,447,100,407]}]
    });
    let mut vp = normal.clone();
    let cp = format!("{dir}/vp/seismicwavecp");
    let mut pulses: Vec<_> = (0..6)
        .map(|n| json!({"at":847+196*n,"ms":196,"rate":400,"motion":format!("{cp}attack_00.ani")}))
        .collect();
    pulses.push(json!({"at":2023,"ms":1020,"motion":format!("{cp}end_00.ani")}));
    vp["stages"][1]["objects"][1] = json!({"id":109129287,"at":104,"ms":3043,"pos":[150,0,0],"motion":format!("{cp}start_00.ani"),"motion_end":847,"fx":pulses});
    variants(
        s,
        [
            "落下震荡器，连续震击六次后爆炸。",
            "震荡器蓄力后集中震击和爆炸。",
            "展开震荡区域并连续发动六次地震。",
        ],
        [normal, charged, vp],
    );
    for scene in s.cases["scenarios"].as_array_mut().unwrap() {
        scene["until"] = json!(4900);
    }
}

fn msc7(s: &mut SkillRecord) {
    let mut diagonal = s.manifest["live"].clone();
    // The knockback detector pauses on overlap but never settles a hit.
    diagonal["stages"][0]["objects"][0]["attacks"] = json!([]);
    let mut straight = diagonal.clone();
    let ready = &mut straight["stages"][0];
    ready["motion"] = json!(format!("{GUNNER}/msc7motiona_body.ani"));
    ready["ms"] = json!(313);
    ready["rate"] = json!(262);
    ready["objects"] = json!([{
        "id":26635,"pos":[168,-1,92],"at":290,"ms":2200,
        "motion":format!("passiveobject/{GUNNER}/msc7/missile_01.ani"),"velocity":[1200,0,0],
        "attacks":[{"at":2,"end":219,"slot":"passiveobject/character/gunner/attackinfo/msc7bullet.atk","box":[-60,-30,-90,122,60,110]}]
    }]);
    straight["stages"][1] = json!({
        "motion":format!("{GUNNER}/msc7motionb_body.ani"),"rate":100,"ms":524,
        "travel":[[0,[0,0,0]],[21,[-9,0,0]],[54,[-20,0,0]],[84,[-25,0,0]],[524,[-25,0,0]]]
    });
    let delayed = straight.clone();
    variants(
        s,
        [
            "平射炮弹，击中后引爆。",
            "斜向发射，在空中引爆。",
            "平射炮弹，命中后延迟爆炸。",
        ],
        [straight, diagonal, delayed],
    );
}

const GUNNER: &str = "character/gunner/animation";
