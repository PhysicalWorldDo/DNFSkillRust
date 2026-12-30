//! Female Grappler variants. Keep the original imported preset immutable.
use super::variants;
use crate::{SkillCatalog, SkillRecord};
use serde_json::json;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (1, 4) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                // Rucy's last layer outlives both the actor and the original preview.
                116 => s.cases["scenarios"][0]["until"] = json!(2850),
                115 => joint_smash(s),
                105 => death_cradle(s),
                101 => spinning_splash(s),
                95 => torbellino(s),
                94 => giant_swing(s),
                89 => suplex_cyclone(s),
                88 => wild_cannon_spike(s),
                18 => jump_suplex(s),
                _ => {}
            }
        }
    }
}

fn jump_suplex(s: &mut SkillRecord) {
    let routes = [0, 1, 2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let grab = &mut row["stages"][0];
        grab["motion"] = json!(format!("{FIGHTER}/jumpsuplexgrab_body.ani"));
        grab["ms"] = json!(if v == 2 { 474 } else { 719 });
        grab["attacks"] = json!([]);
        grab["fx"] = json!([]);
        let cannon = &mut row["stages"][1];
        cannon["ms"] = json!(185);
        cannon["objects"][0]["scale"] = json!(if v == 1 { 2.25 } else { 1.5 });
        row
    });
    variants(
        s,
        [
            "抓取后发动抓轰炮，跑动时滑行。",
            "扩大抓轰炮特效范围。",
            "缩短抓取收招，加快抓轰炮衔接。",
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

fn wild_cannon_spike(s: &mut SkillRecord) {
    let routes = [0, 1, 2].map(|v| {
        let mut row = s.manifest["live"][0].clone();
        let stages = &mut row["stages"];
        stages[0]["ms"] = json!(104.);
        stages[0].as_object_mut().unwrap().remove("z");
        stages[1]["attacks"] = json!([]);
        stages[2]["ms"] = json!(394.);
        let blast = &mut stages[2]["objects"][0];
        let scale = if v == 1 { 2.59 } else { 1.73 };
        blast["scale"] = json!(scale);
        for fx in blast["fx"].as_array_mut().unwrap() {
            fx["scale"] = json!(scale);
        }
        blast["ms"] = json!(1005.);
        blast["attacks"][0]["pause"] = json!(50.);
        row
    });
    variants(
        s,
        [
            "跳跃中俯冲，按下方向键缩短距离。",
            "扩大落地冲击范围，可储存两次。",
            "跳跃中俯冲，落地结算。",
        ],
        routes,
    );
}

fn suplex_cyclone(s: &mut SkillRecord) {
    let routes = [0, 1, 2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let stages = &mut row["stages"];
        stages[0]["ms"] = json!(400.);
        stages[0]["attacks"] = json!([]);
        let ms = if v == 1 { 121. } else { 1244. };
        stages[1]["ms"] = json!(ms);
        stages[1]["travel"] = json!([[0, [0, 0, 0]], [ms - 0.5, [0, 0, 0]], [ms, [0, 1, 100]]]);
        let finish = &mut stages[2];
        let scale = if v == 1 { 1.95 } else { 1.5 };
        finish["objects"][0]["scale"] = json!(scale);
        finish["fx"][1]["scale"] = json!(scale);
        row
    });
    variants(
        s,
        [
            "抓取后旋转并后跳。",
            "省去长旋转，扩大终结范围。",
            "抓取后旋转并后跳。",
        ],
        routes,
    );
    for v in [0, 2] {
        s.cases["scenarios"][v]["until"] = json!(3000);
    }
    s.registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap()
        .selected = 1;
}

fn giant_swing(s: &mut SkillRecord) {
    const BASE: &str = "passiveobject/character/fighter/animation/elbowthrow";
    const WIND: &str = "character/fighter/effect/animation/elbowthrow/talisman/wind";
    let routes=[0,1,2].map(|v| {
        let mut row=s.manifest["live"].clone();
        let start=&mut row["stages"][0];
        start["ms"]=json!(312.);
        start["travel"][6][0]=json!(312.);
        start["attacks"][0]["pause"]=json!(50.);
        start["attacks"][0]["end"]=json!(273.);
        start["attacks"][0]["windows"][1][0]=json!(196.);
        if v==1 {
            // The initial acceptance stops the actor. The separate
            // tornado owns every one of the fifteen resolutions.
            start["attacks"]=json!([]);
            for (side,depth) in [("front",1),("back",-1)] {
                start["fx"].as_array_mut().unwrap().push(json!({
                    "motion":format!("{WIND}/windend{side}_00.ani"), "at":192., "depth":depth,"rate":100
                }));
            }
            start["objects"]=json!([{
                "id":109064035,"motion":format!("{BASE}/tornado/tornadostartfront_00.ani"),
                "at":196.,"ms":2855.,"rate":100,"scale":1.5,"motion_end":720.,
                "fx":[
                    {"at":720.,"ms":1020.,"rate":100,"scale":1.5,"motion":format!("{BASE}/tornado/tornadoloopfront_00.ani")},
                    {"at":1740.,"ms":1115.,"rate":100,"scale":1.5,"motion":format!("{BASE}/tornado/tornadoendfront_02.ani")}
                ],
                "attacks":[{"slot":"passiveobject/character/fighter/attackinfo/elbowthrowtornado.atk",
                    "at":240.,"end":1740.,"pulses":15,"interval":100.,"box":[-105,-35,0,210,70,240]}]
            }]);
            row["stages"][1]=json!({"motion":format!("{FIGHTER}/elbowthrowendb_vp_body.ani"),"rate":152.1,"ms":410.});
        } else {
            if v==2 {
                start["objects"]=json!([{
                    "id":109130407,"motion":format!("{BASE}/vp/elbowthrowvpturnheelbfront_lucy.ani"),
                    "on_hit":true,"at":209.,"ms":954.,"rate":152.1,"pos":[135,0,75],
                    "attacks":[{"slot":"passiveobject/character/fighter/attackinfo/elbowthrowjumpsuplexobject.atk",
                        "at":114.,"end":230.,"box":[-300,-75,-120,450,150,243]}]
                }]);
            }
            let finish=&mut row["stages"][1];
            finish["ms"]=json!(369.);
            let blast=&mut finish["objects"][0];
            blast["ms"]=json!(444.);
            blast["attacks"][0]["pause"]=json!(100.);
            blast["attacks"][0]["end"]=json!(296.);
            blast["fx"]=json!([{"at":3.,"rate":100,"motion":format!("{BASE}/explosionb_03.ani")}]);
        }
        row
    });
    variants(
        s,
        [
            "回旋踢后引爆。",
            "转为持续攻击的龙卷风。",
            "回旋踢命中后追加协同攻击。",
        ],
        routes,
    );
    s.cases["scenarios"][1]["until"] = json!(3350);
}

fn torbellino(s: &mut SkillRecord) {
    let routes=[0,1,2].map(|v|{
        let mut row=s.manifest["live"].clone();
        let stages=row["stages"].as_array_mut().unwrap();
        let mut slash=stages[1]["objects"][0].clone();
        slash["ms"]=json!(605.);
        slash["attacks"][0]["pause"]=json!(50.);
        stages[0]["rate"]=json!(if v==1 {112.}else{155.8});
        for stage in stages.iter_mut(){
            stage["attacks"]=json!([]);
            stage["objects"]=json!([]);
        }
        if v==2 {
            stages.truncate(3);
            stages.push(json!({
                "motion":format!("{FIGHTER}/torbellino_vpfall_body.ani"),"ms":346.,"rate":155.8,
                "objects":[{"id":109129370,"at":70.,"ms":401.,"rate":100.,
                    "motion":"passiveobject/character/fighter/animation/torbellino/vp/torbellinovpfinishfront_00.ani",
                    "pos":[-40,1,14],"attacks":[{"slot":"passiveobject/character/fighter/attackinfo/torbellinofallshockwave.atk",
                        "at":3.,"end":154.,"pause":50.,"box":[-160,-55,-100,320,110,210]}]}]
            }));
            stages.push(json!({"motion":format!("{FIGHTER}/torbellino_vpfall_landing.ani"),"rate":155.8,"ms":160.}));
        } else {
            // Success leaves delayed cuts in the room. Their origins are
            // fixed around the grabbed target when the spin begins.
            let times:&[i32]=if v==1 {&[307,446,575,693,795,892,975,1050,1112,1163,1200,1228,1250]}else{&[1052,1310,1525,1702,1830,1922,1968]};
            for (i,&at) in times.iter().enumerate(){
                let mut part=slash.clone();
                let (stage,offset)=if at<315 {(1,0)}else if at<813{(2,315)}else{(3,813)};
                part["at"]=json!(at-offset);
                let last=i+1==times.len();
                let x=if last {0} else if matches!(i%4,0|3){-55}else{55};
                part["pos"]=json!([x,1,if i%2==0{111}else{151}]);
                stages[stage]["objects"].as_array_mut().unwrap().push(part);
            }
        }
        row
    });
    variants(
        s,
        [
            "旋转后发动七次追击。",
            "提前发动追击，共十三次。",
            "旋转后俯冲并触发一次冲击波。",
        ],
        routes,
    );
    s.cases["scenarios"][0]["until"] = json!(2900);
    s.registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap()
        .selected = 1;
}

fn spinning_splash(s: &mut SkillRecord) {
    let routes = [0, 1, 2].map(|v| {
        let mut row = s.manifest["live"].clone();
        let slam = &mut row["stages"][2];
        let scale = if v == 1 { 1.30 } else { 1. };
        for fx in slam["fx"].as_array_mut().unwrap().iter_mut().skip(1) {
            fx["scale"] = json!(scale);
        }
        let wave = &mut slam["objects"][0];
        wave["scale"] = json!(scale);
        wave["attacks"][0]["pause"] = json!(50.);
        row
    });
    variants(
        s,
        [
            "地面或空中旋转落地。",
            "扩大冲击波，可储存两次。",
            "地面或空中旋转落地。",
        ],
        routes,
    );
    for scene in s.cases["scenarios"].as_array_mut().unwrap() {
        scene["until"] = json!(2700);
    }
    s.registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap()
        .selected = 1;
}

fn death_cradle(s: &mut SkillRecord) {
    let routes=[0,1,2].map(|v|{
        let mut row=s.manifest["live"].clone();
        if v==1{
            row["stages"]=json!([
                {"motion":format!("{FIGHTER}/suplexcycloneexloop_body.ani"),"rate":152.1,"ms":801.,"turn":true},
                {"motion":format!("{FIGHTER}/suplexcycloneexfinish_body.ani"),"rate":152.1,"ms":1068.,"turn":true,
                 "objects":[{"id":20126,"ms":700.,"at":95.,"pos":[19,0,18],"rate":100,"scale":1.5,
                    "motion":"passiveobject/character/fighter/animation/suplexcycloneex/suplexcycloneexfinishfront_02.ani",
                    "attacks":[{"slot":"passiveobject/character/fighter/attackinfo/suplexcycloneexfinishsub.atk",
                        "at":3.,"end":215.,"pause":50.,"box":[-155,-55,-90,310,110,200]}]}]}
            ]);
        }else{
            let stages=&mut row["stages"];
            stages[1]["attacks"]=json!([]);
            let wave=&mut stages[2]["objects"][0];
            wave["ms"]=json!(650.);
            wave["attacks"][0]["pause"]=json!(50.);
            stages[3]["frame"]=json!(12);
            stages[4]["frame"]=json!(13);
        }
        row
    });
    variants(
        s,
        [
            "跳跃后下砸，反弹期间可移动。",
            "原地旋转后向后跃起。",
            "锁定前方目标时升高跳跃并垂直下砸。",
        ],
        routes,
    );
}

fn joint_smash(s: &mut SkillRecord) {
    // Only the first two forms have consistent hit selectors. The imported
    // VP1 stages include both contact stops in their wall-clock times.
    let routes = [0, 1].map(|v| {
        let mut row = s.manifest["live"].clone();
        let stages = &mut row["stages"];
        let (rate, at, ms, dx) = if v == 0 {
            (152.1, 12., 155., 8)
        } else {
            (115.6, 15., 202., 16)
        };
        let first = &mut stages[1];
        first["rate"] = json!(rate);
        first["ms"] = json!(ms);
        first["dx"] = json!(dx);
        first["travel"] = json!([[0, [0, 0, 0]], [at, [dx, 0, 0]], [ms, [dx, 0, 0]]]);
        let hit = &mut first["attacks"][0];
        hit["at"] = json!(at);
        hit["end"] = json!(ms);
        hit["pause"] = json!(100.);
        let second = &mut stages[3];
        second["ms"] = json!(217.176);
        second["travel"].as_array_mut().unwrap().last_mut().unwrap()[0] = json!(217.176);
        let hit = &mut second["attacks"][0];
        hit["end"] = json!(217.176);
        hit["pause"] = json!(150.);
        for window in hit["windows"].as_array_mut().unwrap().iter_mut().skip(1) {
            window[0] = json!(window[0].as_f64().unwrap() - 150.);
        }
        row
    });
    variants(
        s,
        [
            "锁定前方目标，连续发动两次冲击。",
            "首段向前移动更远，第二次冲击稍晚。",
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

const FIGHTER: &str = "character/fighter/animation";
