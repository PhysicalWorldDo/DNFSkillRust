//! Elementalist practice routes. Keep the historical imports untouched.
use crate::{SkillCatalog, SkillRecord};
use serde_json::json;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (3, 1) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                391 => cosmic_calamity(s),
                307 => crystal(s),
                113 => quake(s),
                111 => curtain(s),
                59 => arctic(s),
                58 => black_hole(s),
                56 => ice_wall(s),
                55 => lightning(s),
                34 => gate(s),
                27 => halloween(s),
                26 => void_orb(s),
                _ => {}
            }
        }
    }
}

fn halloween(s: &mut SkillRecord) {
    let meteor = |flight: i32| {
        let mut route = s.manifest["live"].clone();
        let rock = &mut route["stages"][1]["objects"][1];
        // The sampled trajectory includes a stop on the training bag.
        // Recreate that stop only when the falling body actually connects.
        rock["path"] = json!([[0, [0, 0, 0]], [flight, [500, 0, -400]]]);
        rock["velocity"] = json!([0, 0, 0]);
        rock["ms"] = json!(flight + 963);
        rock["motion"] = rock["fx"][0]["motion"].clone();
        rock["motion_end"] = json!(flight);
        rock["scale"] = json!(1.10132);
        let attacks = rock["attacks"].as_array().unwrap();
        let mut fall = attacks[0].clone();
        let mut burst = attacks.last().unwrap().clone();
        fall["end"] = json!(flight);
        fall["pause"] = json!(50);
        fall["box"] = json!([-101, -25, -23, 139, 50, 155]);
        burst["at"] = json!(flight + 5);
        burst["end"] = json!(flight + 538);
        burst["pause"] = json!(50);
        burst["box"] = json!([-200, -55, -26, 400, 110, 175]);
        rock["attacks"] = json!([fall, burst]);
        let layers = rock["fx"].as_array_mut().unwrap();
        let mut explosion = layers.pop().unwrap();
        let particle = layers[1].clone();
        layers.clear();
        for at in (51..flight).step_by(51) {
            let mut trail = particle.clone();
            trail["at"] = json!(at);
            layers.push(trail);
        }
        explosion["at"] = json!(flight);
        explosion["ms"] = json!(963);
        layers.push(explosion);
        route
    };
    let base = meteor(667);
    let fast = meteor(394);
    let mut rain = s.manifest["live"].clone();
    let pulses: Vec<_> = (0..8)
        .map(|i| {
            let at = 650 + i * 201;
            json!({"at":at,"end":at+6,"pause":if i==7 {0}else{50},"stagger":1,
        "slot":"passiveobject/character/mage/attackinfo/elementalpotentialhalloweenbustervp.atk",
        "box":[-400,-90,0,800,180,200]})
        })
        .collect();
    rain["stages"][1]["objects"] = json!([{
        "id":109127726,"at":4,"ms":2064,"pos":[300,0,0],"rate":100,"scale":1.1,
        "motion":"passiveobject/character/mage/animation/elementalpotential/vp/ephalloweenbustervpattackbox_00.ani",
        "attacks":pulses
    }]);
    s.window_ms = Some(3700);
    s.cases["scenarios"][0]["until"] = json!(3700);
    super::variants(
        s,
        [
            "斜向落下，碰撞后在地面爆炸",
            "施放起无敌一秒，南瓜加速下落",
            "前方小南瓜雨，范围内连续攻击八次",
        ],
        [base, fast, rain],
    );
}

fn gate(s: &mut SkillRecord) {
    // The original demo was recorded with the selection-free VP2.
    let mut rain = s.manifest["live"].clone();
    let gate = &mut rain["stages"][1]["objects"][0];
    gate["at"] = json!(13);
    gate["ms"] = json!(3126);
    gate["fx"].as_array_mut().unwrap().push(json!({
        "motion":"passiveobject/character/mage/animation/thegate/vp/thegatevpend_00.ani",
        "at":2080,"ms":1046,"rate":100,"follow":true
    }));
    let mut choose = rain.clone();
    choose["stages"] = json!([{
        "motion":"character/mage/animation/thegatecast_body.ani",
        "rate":295.8,"ms":529
    }]);
    s.window_ms = Some(4000);
    s.cases["scenarios"][0]["until"] = json!(4000);
    super::variants(
        s,
        [
            "需目标，起手后按左火、上冰、右暗或下光，跟随目标攻击十次",
            "需目标，按左火、上冰、右暗或下光，以融合结晶攻击一次",
            "无需选择，前方巨门自动攻击十次",
        ],
        [choose.clone(), choose, rain],
    );
    for demo in &mut s.cases["scenarios"].as_array_mut().unwrap()[..2] {
        demo["inputs"]
            .as_array_mut()
            .unwrap()
            .extend([json!([520, "left", true]), json!([559, "left", false])]);
    }
}

fn lightning(s: &mut SkillRecord) {
    let auto = s.manifest["live"].clone();
    let aimed = |count: usize| {
        let mut route = auto.clone();
        let mut stages =
            vec![json!({"motion":"character/mage/animation/wink1.ani","rate":295.8,"ms":158})];
        let shoot = json!({"motion":"character/mage/animation/wink2.ani","rate":295.8,"ms":270});
        stages.push(shoot.clone());
        for _ in 0..count {
            stages
                .push(json!({"motion":"character/mage/animation/wink1.ani","rate":295.8,"ms":160}));
            stages.push(shoot.clone());
        }
        route["stages"] = json!(stages);
        route
    };
    s.window_ms = Some(3800);
    s.cases["scenarios"][0]["until"] = json!(3800);
    super::variants(
        s,
        [
            "方向键瞄准，按攻击键或技能键落雷，最多三次，跳跃键结束",
            "前方起始，移动速度提高，延迟落下一道大范围天雷",
            "无需瞄准，在周围连续攻击六次",
        ],
        [aimed(3), aimed(1), auto],
    );
    for (v, count) in [3, 1].into_iter().enumerate() {
        let inputs = s.cases["scenarios"][v]["inputs"].as_array_mut().unwrap();
        for at in [630, 1190, 1750].into_iter().take(count) {
            inputs.extend([json!([at, "X", true]), json!([at + 39, "X", false])]);
        }
    }
}

fn ice_wall(s: &mut SkillRecord) {
    // The import cuts off before either the manager or its pillars retire.
    let parts = s.manifest["live"]["stages"][1]["objects"]
        .as_array_mut()
        .unwrap();
    parts[0]["ms"] = json!(3015);
    parts[0]["attacks"] = json!([{"at":3,"end":290,"slot":"passiveobject/character/mage/attackinfo/wallofice.atk","pause":50}]);
    for part in &mut parts[1..] {
        part["ms"] = json!(3320);
        part["attacks"] = json!([]);
    }
    s.window_ms = Some(3800);
    s.cases["scenarios"][0]["until"] = json!(3800);
}

fn black_hole(s: &mut SkillRecord) {
    let variant = |vp: u32| {
        let mut route = s.manifest["live"].clone();
        let object = &mut route["stages"][1]["objects"][0];
        // The imported object was VP1. Keep a single entity across
        // opening, suction/hold and explosion, including early detonation.
        if vp == 2 {
            *object = json!({"id":109129026,"at":5,"pos":[250,0,120],"ms":305,"rate":100,
                "motion":"passiveobject/character/mage/animation/nighthollow/vp/vpblackholestart_05.ani"});
            route["cooldown"] = json!(52500);
        } else {
            let opening = object["motion"].clone();
            *object = json!({"id":26415,"at":5,"pos":[200,0,80],"ms":605,"rate":100,"motion":opening,
                "scale":if vp==1 {1.3}else{1.}});
        }
        route
    };
    let routes = [variant(0), variant(1), variant(2)];
    s.window_ms = Some(5000);
    s.cases["scenarios"][0]["until"] = json!(5000);
    super::variants(
        s,
        [
            "持续攻击期间再次施放可提前引爆",
            "黑洞扩大，加快连续攻击，终结附加失明和减速",
            "短暂控制后爆炸一次，无持续攻击",
        ],
        routes,
    );
}

fn arctic(s: &mut SkillRecord) {
    let field = |stacked: bool| {
        let mut route = s.manifest["live"].clone();
        let stages = &mut route["stages"];
        stages[0]["ms"] = json!(215);
        stages[1]["ms"] = json!(if stacked { 265 } else { 303 });
        stages[1]["objects"] = json!([{
            "id":26219,"at":4,"pos":[350,0,0],"rate":100,"ms":305,
            "motion":"passiveobject/character/mage/animation/elementalpotential/icearea/field2floorappear.ani"
        }]);
        if stacked {
            route["cooldown"] = json!(9500);
        }
        route
    };
    let mut aim = s.manifest["live"].clone();
    let cast = json!({"motion":"character/mage/animation/arcticpiste_twohandthrowcast.ani","ms":215,"rate":295.8});
    let shot = json!({"motion":"character/mage/animation/arcticpiste_twohandthrowattack.ani","ms":270,"rate":295.8});
    aim["stages"] = json!([cast, shot, cast, shot]);
    let routes = [field(false), field(true), aim];
    s.window_ms = Some(6400);
    s.cases["scenarios"][0]["until"] = json!(6400);
    super::variants(
        s,
        [
            "在前方冰阵内攻击八次",
            "扩大冰阵、缩短攻击间隔，可储存两次，每次恢复9.5秒",
            "方向键瞄准，按攻击键或技能键召唤巨型冰柱，跳跃键取消",
        ],
        routes,
    );
    s.cases["scenarios"][2]["inputs"]
        .as_array_mut()
        .unwrap()
        .extend([json!([932, "X", true]), json!([971, "X", false])]);
}

fn curtain(s: &mut SkillRecord) {
    let make = |vp: u32| {
        let mut route = s.manifest["live"].clone();
        // Shattering belongs to the field, including a VP1 re-entry after
        // recovery. The old action tail always shattered at three seconds.
        let objects = route["stages"][1]["objects"].as_array_mut().unwrap();
        objects.truncate(1);
        let field = &mut objects[0];
        field["ms"] = json!(if vp == 1 { 5645 } else { 3645 });
        if vp == 1 {
            field["attacks"] = json!([]);
        }
        if vp == 2 {
            field["pos"] = json!([250, 0, 0]);
            field["scale"] = json!(1.4);
        }
        if let Some(hit) = field["attacks"].as_array_mut().unwrap().last_mut() {
            hit["end"] = json!(3000);
        }
        route
    };
    let routes = [make(0), make(1), make(2)];
    super::variants(
        s,
        [
            "持续攻击二十次后粉碎",
            "控制并减速，五秒后粉碎，持续期间可再次施放提前引爆",
            "帷幕扩大，位于帷幕内时获得霸体并减伤",
        ],
        routes,
    );
}

fn quake(s: &mut SkillRecord) {
    let make = |mobile: bool| {
        let mut route = s.manifest["live"].clone();
        let stages = route["stages"].as_array_mut().unwrap();
        stages[0]["ms"] = json!(337);
        let (x, scale) = if mobile {
            (401, 1.14674)
        } else {
            (334, 0.95472)
        };
        stages[1]["objects"] = json!([{"id":26218,"at":4,"pos":[x,0,0],"rate":100,"scale":scale,"ms":405,
            "motion":"passiveobject/character/mage/animation/elementalquake/magiccircle.ani"}]);
        if !mobile {
            stages[1]["motion"] =
                json!("character/mage/animation/elementalquake_castingloopa_body.ani");
            stages[1]["ms"] = json!(160);
            stages.push(json!({"motion":"character/mage/animation/elementalquake_castingloopb_body.ani","rate":100,"ms":1550}));
            stages.push(json!({"motion":"character/mage/animation/elementalquake_castingend_body.ani","rate":100,"ms":240}));
        }
        route
    };
    let routes = [make(false), make(false), make(true)];
    s.window_ms = Some(5100);
    s.cases["scenarios"][0]["until"] = json!(5100);
    super::variants(
        s,
        [
            "持续施法至第三次震荡，随后地面爆炸",
            "施法期间所受伤害减半",
            "扩大范围，生成魔法阵后可提前移动",
        ],
        routes,
    );
}

fn crystal(s: &mut SkillRecord) {
    let make = |vp: u32| {
        let mut route = s.manifest["live"].clone();
        let release = &mut route["stages"][1];
        let scale = if vp == 1 { 1.5 } else { 1. };
        let last = if vp == 1 { 0 } else { 1960 };
        let fx = release["fx"].as_array_mut().unwrap();
        for layer in &mut fx[2..] {
            layer["scale"] = json!(scale);
        }
        let mut growth = fx.split_off(3);
        for layer in &mut growth {
            layer["pos"][0] = json!(0);
            layer["at"] = json!(last);
            layer["follow"] = json!(true);
        }
        if vp == 2 {
            fx.remove(2);
        }
        let id = if vp == 2 { 109127728 } else { 26501 };
        for (index, at, end) in [
            (1, 0, 604),
            (2, 604, 1261),
            (3, 1261, 1960),
            (4, last, if vp == 1 { 3155 } else { 3170 }),
        ] {
            if vp == 1 && index != 4 {
                continue;
            }
            growth.push(json!({"motion":format!("passiveobject/character/mage/animation/crystalofovermind/crystalofovermind_grow0{index}_loop.ani"),
                "at":at, "ms":end-at, "scale":scale, "follow":true,"rate":100}));
            if index != 4 {
                growth.push(json!({"motion":format!("character/mage/effect/animation/crystalofovermind/groweffect/crystalofovermind_grow0{index}_start.ani"),
                    "at":at,"ms":if index==1 {866}else{845},"follow":true,"rate":100}));
            }
        }
        release["objects"] =
            json!([{"id":id,"at":5,"pos":[300,0,0],"ms":if vp==1 {3155}else{3170},"fx":growth}]);
        route
    };
    let routes = [make(0), make(1), make(2)];
    s.window_ms = Some(5100);
    s.cases["scenarios"][0]["until"] = json!(5100);
    super::variants(
        s,
        [
            "水晶分四阶膨胀，最后爆炸",
            "直接生成终阶水晶，范围扩大，可再次施放引爆",
            "四阶膨胀，使用属性水晶的独立爆炸对象",
        ],
        routes,
    );
}

fn cosmic_calamity(s: &mut SkillRecord) {
    // Both planets share the object number. The second instance starts
    // directly on the explosion and outlives its 300 ms collision clip.
    let planets = s.manifest["live"]["stages"][1]["objects"]
        .as_array_mut()
        .unwrap();
    planets[0]["attacks"][0]["end"] = json!(300);
    let blast = &mut planets[1];
    blast["motion"] = blast["fx"][0]["motion"].clone();
    let fields = blast.as_object_mut().unwrap();
    fields.remove("motion_end");
    fields.remove("fx");
    let mut hit = blast["attacks"][0].clone();
    hit["end"] = json!(490);
    hit["pulses"] = json!(7);
    hit["interval"] = json!(70);
    blast["attacks"] = json!([hit]);
}

fn void_orb(s: &mut SkillRecord) {
    // The original window stops during the loop. Two more pulses and the
    // wider finishing hit belong to the same stationary object.
    let orb = &mut s.manifest["live"]["stages"][1]["objects"][0];
    orb["ms"] = json!(3068);
    let attacks = orb["attacks"].as_array_mut().unwrap();
    let mut pulse = attacks.last().unwrap().clone();
    for at in [2201, 2371] {
        pulse["at"] = json!(at);
        pulse["end"] = json!(at + 170);
        attacks.push(pulse.clone());
    }
    attacks.push(
        json!({"slot":"passiveobject/character/mage/attackinfo/voidassimilateexplosion.atk",
        "at":2542,"end":3062,"stagger":1,"box":[-127,-55,-127,254,110,260]}),
    );
    let layers = orb["fx"].as_array_mut().unwrap();
    let loop_layer = layers.last_mut().unwrap();
    loop_layer["ms"] = json!(2542. - loop_layer["at"].as_f64().unwrap());
    let mut end = loop_layer.clone();
    end["motion"] = json!("passiveobject/character/mage/animation/void/lv95assimilate/end_04.ani");
    end["at"] = json!(2542);
    end["ms"] = json!(526);
    layers.push(end);
    s.window_ms = Some(3550);
    s.cases["scenarios"][0]["until"] = json!(3550);
}
