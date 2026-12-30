//! The trial preset has only the short dive. Normal and double-sided
//! barrages share the takeoff, but have separate floor and finisher clocks.
use super::*;

const OBJ: &str = "passiveobject/character/fighter/animation/lightdragonthirteen";
const FX: &str = "character/fighter/effect/animation/lightdragonthirteen";
const ATK: &str = "passiveobject/character/fighter/attackinfo";

pub(super) fn register(s: &mut SkillRecord) {
    let quick = s.manifest["live"].clone();
    let normal = barrage(quick.clone(), false);
    let double = barrage(quick.clone(), true);
    variants(
        s,
        [
            "起跳后连续发射五轮小龙，再俯冲引爆。也可空中施放。",
            "跳过小龙齐射，直接向前俯冲。也可空中施放。",
            "与对面的分身同时发射小龙，地面和收尾各有二次爆炸。",
        ],
        [normal, quick, double],
    );
}

fn barrage(mut live: Value, double: bool) -> Value {
    let stages = &mut live["stages"];
    let dx = if double { 209 } else { 220 };
    let palm = &mut stages[1];
    palm["ms"] = json!(if double { 766 } else { 758 });
    let mut objects = Vec::new();
    let mut layers = Vec::new();
    // A reproducible spread for the visual missiles. Only the shared
    // explosion object in each volley can touch a target.
    let spread = [(-162, -38), (-68, 52), (0, 0), (64, -50), (150, 41)];
    for (round, at) in [128, 228, 328, 481, 608].into_iter().enumerate() {
        let at = at + if double { round as i32 * 2 } else { 0 };
        let impact = at + if double { 92 } else { 86 };
        for mirror in [false, true].into_iter().take(if double { 2 } else { 1 }) {
            let x = if mirror { 499 } else { 51 };
            for (k, &(delta, y)) in spread.iter().enumerate() {
                let side = if mirror { -1 } else { 1 };
                let burst = if double { 275 } else { 220 } + delta * side;
                let path_dx = (burst - x) * side;
                let scale = [0.96, 1., 1.04, 1.02, 0.98][(round + k) % 5];
                objects.push(json!({
                    "id":26235,"motion":format!("{OBJ}/shoot_dragon.ani"),
                    "at":at+if mirror{5}else{0},"ms":85,"pos":[x,0,-3],
                    "rate":100,"reverse":mirror,"scale":scale,
                    "path":[[0,[0,0,0]],[85,[path_dx,y,-197]]]
                }));
                let name = if mirror { "smallvp" } else { "small" };
                layers.push(json!({
                    "motion":format!("{FX}/lightdragonthirteenexplosion{name}_02.ani"),
                    "at":impact+if mirror{5}else{0},"pos":[burst,y,-200],
                    "rate":100,"scale":scale
                }));
            }
        }
        let (path, suffix, area) = if double {
            (
                "vp/floor_explosionvp",
                "vp",
                [-190, -65, -65, 432, 130, 144],
            )
        } else {
            ("floor_explosion", "", [-188, -50, -48, 332, 100, 110])
        };
        let mut hits = vec![
            json!({"slot":format!("{ATK}/lightdragonthirteenminiexp{suffix}.atk"),
            "at":4,"end":130,"box":area}),
        ];
        if double {
            let mut echo = hits[0].clone();
            echo["at"] = json!(134);
            echo["end"] = json!(260);
            hits.push(echo);
        }
        objects.push(json!({
            "id":26236,"motion":format!("{OBJ}/{path}.ani"),
            "pos":[dx,0,-200],"scale":2,"rate":100,
            "at":impact,"ms":if double{270}else{210},"attacks":hits
        }));
    }
    let dragon = &palm["objects"][0];
    let mut dive = |copy: bool| {
        let mut o = dragon.clone();
        o["at"] = json!(if double { 686 } else { 678 });
        o["ms"] = json!(224);
        o["path"] = json!([[0, [0, 0, 0]], [80, [0, 0, 0]], [152, [dx, 0, -200]]]);
        o["motion_end"] = json!(80);
        o["fx"][0]["at"] = json!(80);
        o["fx"][0]["ms"] = json!(72);
        o["fx"][1]["at"] = json!(152);
        o["fx"][1]["ms"] = json!(72);
        if copy {
            o["id"] = json!(109129315);
            o["motion"] = json!(format!("{OBJ}/vp/lightdragonthirteenvpdragonstart_00.ani"));
            for (i, suffix) in ["move", "end"].into_iter().enumerate() {
                o["fx"][i]["motion"] = json!(format!(
                    "{OBJ}/vp/lightdragonthirteenvpdragon{suffix}_00.ani"
                ));
            }
        } else if double {
            o["pos"] = json!([498, 0, -8]);
            o["reverse"] = json!(true);
        }
        objects.push(o);
    };
    if double {
        dive(true);
    }
    dive(false);
    objects.sort_by_key(|o| o["at"].as_i64().unwrap());
    palm["objects"] = Value::Array(objects);
    palm["fx"] = Value::Array(layers);
    stages[2] = json!({"motion":"character/fighter/animation/lightdragonthirteenmove_body.ani",
        "ms":70,"rate":312.4,"dx":dx,"z":0});
    let end = &mut stages[3];
    if double {
        end["fx"][0]["pos"] = json!([66, 0, 0]);
        let last = &mut end["objects"][0];
        last["pos"] = json!([66, 0, 0]);
        last["ms"] = json!(1380);
        last["motion"] = json!(format!(
            "{OBJ}/vp/lightdragonthirteenexplosionlargvp_00.ani"
        ));
        last["attacks"] = json!([{"slot":format!("{ATK}/lightdragonthirteenlastexpvp.atk"),
            "at":6,"end":430,"pulses":2,"interval":66,"box":[-413,-130,-166,896,260,485]}]);
        stages[0]["objects"] = json!([{
            "id":109129314,"pos":[550,0,0],"at":0,"ms":868,"reverse":true,
            "motion":"character/fighter/animation/lightdragonthirteenstartjumpillusion_body.ani",
            "motion_end":16,"rate":312.4,"path":[[0,[0,0,0]],[16,[0,0,200]]],
            "fx":[
                {"motion":format!("{FX}/lightdragonthirteenvpstartdust_00.ani"),"at":0,"depth":2},
                {"motion":format!("{FX}/startjump_effectillusion.ani"),"at":0,"follow":true,"rate":312.4,"ms":16},
                {"motion":"character/fighter/animation/lightdragonthirteennenhitillusion_body.ani","at":16,"follow":true,"ms":766,"rate":312.4},
                {"motion":format!("{FX}/lightdragonthirteennenhitillusion_02.ani"),"at":16,"follow":true,"ms":766,"rate":312.4}
            ]
        }]);
    }
    live
}
