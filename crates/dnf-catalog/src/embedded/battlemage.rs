//! Battle Mage actions and local skill options.
use crate::{SkillCatalog, SkillRecord};
use serde_json::json;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (3, 3) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                321 => chaser_cluster(s),
                320 => {
                    s.manifest["chaser_launcher"] = true.into();
                    let c = s.registration.as_mut().unwrap().controls.as_mut().unwrap();
                    c.tags[0] = "炫纹发射".into();
                    c.notes[0] = "普攻或技能命中后按技能键，向刚命中的敌人发射一枚炫纹。F3 演示流星闪影击生成炫纹。".into();
                }
                304 => apostle_dance(s),
                117 => twinkle_smash(s),
                112 => draconic_descent(s),
                68 => meteor_assault(s),
                66 => punto_wave(s),
                10 => chaser_press(s),
                _ => {}
            }
        }
    }
}

fn punto_wave(s: &mut SkillRecord) {
    let mut normal = s.manifest["live"].clone();
    let stages = normal["stages"].as_array_mut().unwrap();
    stages[0]["ms"] = 149.into();
    // The saved finishing swing includes 20 ms of contact freeze.
    stages[4]["ms"] = 348.into();
    let mut sweep = stages[4].clone();
    sweep["rate"] = 198.into();
    sweep["ms"] = 363.into();
    let hit = &mut sweep["attacks"][0];
    hit["at"] = 181.into();
    hit["end"] = 331.into();
    for (window, at) in hit["windows"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip([181, 241, 271])
    {
        window[0] = at.into();
    }
    for layer in sweep["fx"].as_array_mut().unwrap() {
        layer["at"] = 180.into();
        layer["rate"] = 198.into();
    }
    let after =
        "character/mage/effect/animation/randompiercestrike/cpver/randompiercestrikecp_after";
    for (i, ms) in [(3, 112), (4, 600), (5, 662)] {
        let scale = if i == 3 { 1. } else { 1.2 };
        sweep["fx"].as_array_mut().unwrap().push(json!({
            "motion":format!("{after}{i:02}.ani"),"at":0,"pos":[0,0,0],
            "rate":100,"depth":1,"ms":ms,"scale":scale
        }));
    }
    let arc = |at, end| {
        json!({"slot":"92","at":at,"end":end,"stagger":3,
        "box":[-164.4,-60,-9.6,571.2,120,199.2]})
    };
    let mut wide = normal.clone();
    wide["stages"] = json!([normal["stages"][0],{
        "motion":"character/mage/animation/randompiercestrikecp_body.ani","rate":198,"ms":290,
        "attacks":[arc(40,181),arc(182,290)]
    },sweep]);
    let mut stock = normal.clone();
    let stages = stock["stages"].as_array_mut().unwrap();
    stages.pop();
    for phase in &mut stages[1..] {
        phase["motion"] = "character/mage/animation/randompiercestrikenewloopbody_vp2.ani".into();
        for hit in phase["attacks"].as_array_mut().unwrap() {
            hit["box"] = json!([-49, -55, -60, 474, 110, 220]);
        }
    }
    super::variants(
        s,
        [
            "连续刺击后横扫。连刺中再按技能可提前横扫，按跳跃可取消。",
            "改为两次大范围挥击，随后横扫。",
            "两次充能，每次恢复需 10 秒。起手补充九枚炫纹，扩大连刺范围，移除收尾。",
        ],
        [normal, wide, stock],
    );
}

fn meteor_assault(s: &mut SkillRecord) {
    let mut dash = s.manifest["live"].clone();
    // Run time excludes target and room collisions. The return starts
    // at the actual wall-clipped position, even when facing left.
    let phases = dash["stages"].as_array_mut().unwrap();
    for stage in &mut phases[2..] {
        for k in ["travel", "dx", "z", "arc"] {
            stage.as_object_mut().unwrap().remove(k);
        }
    }
    phases[2]["ms"] = 183.into();
    let poke = &mut phases[2]["attacks"][0];
    poke["end"] = 183.into();
    poke["pause"] = 110.into();
    let layer = |name: &str, at: u32, ms: u32, depth: u32| {
        json!({
            "motion":format!("character/mage/effect/animation/strengthhandstrike/{name}.ani"),
            "at":at,"ms":ms,"rate":100,"depth":depth,"pos":[0,0,0]
        })
    };
    let mut shot = dash.clone();
    let phases = shot["stages"].as_array_mut().unwrap();
    phases.truncate(2);
    let path: Vec<_> = (0..=20)
        .map(|i| {
            let u = f64::from(i) / 20.;
            json!([i * 40, [1000. * u * (2. - u), 0, 0]])
        })
        .collect();
    phases.push(json!({
        "motion":"character/mage/animation/strengthhandstrikeattack_body_talisman.ani",
        "rate":198,"ms":282,"fx":[layer("talismanattackfront_00",0,843,1),layer("talismanattackback_00",0,843,2)],
        "objects":[{
            "id":109049803,"motion":"passiveobject/character/mage/animation/strengthhandstrike/talismanprojectile_00.ani",
            "at":5,"ms":800,"pos":[57,0,61],"scale":1.8,"rate":100,"path":path,
            "attacks":[{"at":0,"end":800,"box":[-270,-50,-125,345,100,250]}]
        }]
    }));
    let mut charged = dash.clone();
    let attack = &mut charged["stages"][2];
    attack["attacks"][0]["pause"] = 50.into();
    attack["attacks"][0]["box"] = json!([-105, -73.5, 0, 315, 147, 252]);
    attack["fx"] = json!([
        layer("explosionbfront_00", 4, 725, 1),
        layer("explosionbback_00", 4, 1204, 2),
        layer("explosioncback_05", 4, 725, 2)
    ]);
    super::variants(
        s,
        [
            "快速冲刺后跳回起点。采用短按距离。",
            "原地发射减速前进的冲击波，命中后控制目标 2.5 秒。",
            "立即满蓄力冲刺，可融合已有炫纹，折返时回到施放位置。",
        ],
        [dash, shot, charged],
    );
}

fn draconic_descent(s: &mut SkillRecord) {
    let route = |v| {
        let mut cast = s.manifest["live"].clone();
        let stages = cast["stages"].as_array_mut().unwrap();
        let (scale, offset) = match v {
            1 => (1.56, 160),
            2 => (1.2, 260),
            _ => (1.2, 160),
        };
        let hit = &mut stages[2];
        for fx in hit["fx"].as_array_mut().unwrap() {
            fx["scale"] = scale.into();
            fx["pos"][0] = offset.into();
        }
        let spear = &mut hit["objects"][0];
        spear["scale"] = scale.into();
        spear["pos"][0] = offset.into();
        // Frames 0 through 4 have an attack area. Contact freezes the
        // spear for 50 ms without extending the caster's recovery.
        spear["ms"] = 1918.into();
        let attack = &mut spear["attacks"][0];
        attack["box"] = json!([-348, -90, -66, 697, 180, 379]);
        attack["end"] = 300.into();
        attack["pause"] = 50.into();
        if v == 2 {
            let layer = |suffix: &str, at: i32, dy: i32, life: i32, depth: i32| {
                json!({
                    "motion":format!("character/mage/effect/animation/dragonspearadvent/dragonspearadventvp{suffix}.ani"),
                    "at":at,"ms":life,"pos":[0,dy,0],"rate":100,"depth":depth
                })
            };
            stages.remove(0);
            stages[0] = json!({
                "motion":"character/mage/animation/dragonspearadventvpbody_body.ani","ms":322,"rate":198,
                "fx":[layer("bottom_00",0,0,883,2),layer("startfront_01",0,0,441,1),
                    layer("body_06",0,5,282,1),layer("body_06",4,5,279,1),layer("body_07",15,6,423,1)]
            });
        } else {
            stages[0].as_object_mut().unwrap().remove("travel");
            stages[0]["dx"] = 18.into();
        }
        cast
    };
    let routes = [route(0), route(1), route(2)];
    super::variants(
        s,
        [
            "跃起并在前方砸下煌龙矛，起手按前可向前移动。",
            "可储存两次，每次恢复需 25 秒。扩大冲击波范围，按前可跳得更远，按上下可斜移。",
            "在地面原地砸下煌龙矛。空中和收招取消分支待证。",
        ],
        routes,
    );
}

fn twinkle_smash(s: &mut SkillRecord) {
    let swing = |scale: f64| {
        let mut cast = s.manifest["live"].clone();
        // The push uses a separate contact slot that does not deal damage.
        cast["stages"] = json!([
            {"motion":"character/mage/animation/twinklesmashpush.ani","rate":198,"ms":120},
            {"motion":"character/mage/animation/twinklesmashattack.ani","rate":198,"ms":304,
             "attacks":[{"slot":"39","at":40,"end":171,"pause":100,
                "box":[-133.*scale,-33.*scale,-40.*scale,377.*scale,66.*scale,188.*scale]}],
             "fx":[{"motion":"character/mage/effect/animation/swingex/smashaftereffect_07.ani",
                "pos":[0,0,0],"depth":1,"rate":198,"at":303,"ms":563,"scale":scale}]}
        ]);
        cast
    };
    let mut quasar = s.manifest["live"].clone();
    let ball = &mut quasar["stages"][1]["objects"][0];
    ball.as_object_mut().unwrap().remove("velocity");
    ball["path"] = json!([[0, [0, 0, 0]], [79, [0, 0, 0]], [80, [0, 2, 0]]]);
    ball["scale"] = 1.32.into();
    ball["ms"] = 1528.into();
    for fx in ball["fx"].as_array_mut().unwrap() {
        fx["scale"] = 1.32.into();
    }
    let hit = &mut ball["attacks"][0];
    hit["box"] = json!([-364, -100, -240, 728, 200, 480]);
    hit["end"] = 788.into();
    hit["pause"] = 50.into();
    let routes = [swing(1.32), swing(1.51), quasar];
    super::variants(
        s,
        [
            "转身挥击周围敌人。命中时停顿，空挥时直接收招。",
            "扩大挥击范围，命中时重置碎霸冷却。追加伤害和强化范围待证。",
            "融合炫纹，在前方引爆。超级炫纹可用时会消耗其冷却并在命中后追加攻击。",
        ],
        routes,
    );
}

fn apostle_dance(s: &mut SkillRecord) {
    // The saved preset is the spinning Presencia option. The ordinary
    // spear and the Primitive Chaser option share only the opening swings.
    let mut spin = s.manifest["live"].clone();
    let stages = spin["stages"].as_array_mut().unwrap();
    for (stage, ms) in stages.iter_mut().zip([140, 194, 728, 218, 178, 98, 454]) {
        stage["ms"] = ms.into();
        if stage["rate"] != 201 {
            stage["rate"] = 198.into();
        }
    }
    for (hit, at) in stages[2]["attacks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .zip([70, 247, 358, 579])
    {
        hit["at"] = at.into();
        hit["end"] = (at + 54).into();
    }
    stages[4]["travel"] = json!([
        [0, [0, 0, 0]],
        [7, [0, 0, 0]],
        [18, [-2, 0, 68]],
        [30, [-5, 0, 110]],
        [178, [-5, 0, 110]]
    ]);
    stages[6]["travel"] = json!([
        [0, [0, 0, 0]],
        [8, [0, 0, 0]],
        [30, [0, 0, -75]],
        [58, [5, 0, -110]],
        [454, [5, 0, -110]]
    ]);
    stages[6]["fx"][2]["at"] = 454.into();

    let phase = |part: &str, ms| {
        json!({
            "motion":format!("character/mage/animation/avatardance_{part}.ani"),"rate":198,"ms":ms
        })
    };
    let fx = |part: &str, at, ms| {
        json!({
            "motion":format!("character/mage/effect/animation/avatardance/avatardance_{part}.ani"),
            "at":at,"pos":[0,0,0],"rate":198,"ms":ms,"depth":1
        })
    };
    let mut side = phase("b", 124);
    side["fx"] = json!([fx("b_back_eff01", 25, 400), fx("b_eff01", 25, 355)]);
    side["attacks"] = json!([{"slot":"34","at":25,"end":73,"pause":100,"stagger":2.3,
        "box":[-207.6,-36,-60,642,144,242.4]}]);
    let mut cross = phase("c", 173);
    cross["fx"] = json!([fx("c_eff01", 0, 503)]);
    cross["attacks"] = json!([{"slot":"35","at":48,"end":97,"pause":100,"stagger":2.3,
        "windows":[[48,[[-207.6,-108,-26.4,627.6,144,178.8]]],[73,[[-208.8,-108,-40.8,662.4,144,194.4]]]]}]);
    let mut stab = phase("d", 251);
    stab["fx"] = json!([fx("d_eff03", 0, 503)]);
    stab["travel"] = json!([
        [0, [0, 0, 0]],
        [66, [0, 0, 0]],
        [100, [5, 0, 0]],
        [137, [20, 0, 0]],
        [251, [20, 0, 0]]
    ]);
    stab["attacks"] = json!([{"slot":"36","at":65,"end":166,"pause":100,"stagger":3,
        "box":[-171.6,-72,-20.4,638.4,144,272.4]}]);
    let mut rush = phase("e01", 111);
    rush["travel"] = json!([
        [0, [0, 0, 0]],
        [50, [0, 0, 0]],
        [80, [25, 0, 0]],
        [111, [100, 0, 0]]
    ]);
    rush["fx"] = json!([fx("e01_moveeff01", 0, 354), fx("e01_eff01", 0, 300)]);
    let mut launch = phase("e02", 178);
    launch["travel"] = json!([
        [0, [0, 0, 0]],
        [8, [0, 0, 0]],
        [40, [2, 0, 108]],
        [68, [5, 0, 140]],
        [178, [5, 0, 140]]
    ]);
    launch["fx"] = json!([fx("e02_backeff03", 0, 665), fx("e02_eff03", 0, 550)]);
    launch["attacks"] = json!([{"slot":"37","at":4,"end":48,"pause":100,"stagger":3,
        "box":[-140.4,-72,-2.4,428.4,144,338.4]}]);
    let mut slam = phase("f02", 460);
    slam["travel"] = json!([
        [0, [0, 0, 0]],
        [5, [0, 0, -12]],
        [30, [1, 0, -100]],
        [55, [5, 0, -140]],
        [460, [5, 0, -140]]
    ]);
    slam["attacks"] = json!([{"slot":"38","at":4,"end":245,"pause":100,"stagger":5,
        "windows":[[4,[[-104.4,-90,-98.4,624,180,476.4]]],[54,[[-104.4,-90,-7.2,624,180,500.4]]]]}]);
    slam["fx"] = json!([fx("f02_eff05", 55, 1020), fx("f02_flooreff01", 55, 820)]);
    slam["fx"][1]["depth"] = 2.into();
    let mut normal = spin.clone();
    normal["stages"] = json!([
        phase("a", 290),
        side,
        cross,
        stab,
        rush,
        launch,
        phase("f01", 99),
        slam
    ]);

    let mut torrent = spin.clone();
    let mut push = phase("chaserpush", 457);
    push["travel"] = json!([
        [0, [0, 0, 0]],
        [330, [0, 0, 0]],
        [364, [5, 0, 0]],
        [400, [20, 0, 0]],
        [457, [20, 0, 0]]
    ]);
    push["attacks"] = json!([{"slot":"36","at":330,"end":430,"pause":100,"stagger":3,
        "box":[-171.6,-72,-20.4,638.4,144,272.4]}]);
    for stage in [&mut side, &mut cross, &mut push] {
        stage["scale"] = 1.2.into();
    }
    torrent["stages"] = json!([phase("a", 290), side, cross, push]);
    super::variants(
        s,
        [
            "横扫、刺击后上挑并下砸。",
            "消耗炫纹生成十枚原初炫纹，横扫和刺击范围增加 20%。刺击未命中时改为轰炸。",
            "施放时变身，以连续旋转攻击代替刺击。",
        ],
        [normal, torrent, spin],
    );
}

fn chaser_cluster(s: &mut SkillRecord) {
    // The preset recorded only the first two seconds of the giant orb.
    // The spell itself owns a dormant cluster, with a second input in
    // the normal option. Its explosion runs on the object's own clock.
    let mut swing = s.manifest["live"].clone();
    let stage = &mut swing["stages"][0];
    stage.as_object_mut().unwrap().remove("objects");
    stage["ms"] = 555.into();
    stage["fx"][0]["at"] = 334.into();
    let mut quick = swing.clone();
    quick["stages"][0] = json!({
        "motion":"character/mage/animation/chaserclustervpbodystart_09.ani",
        "rate":198,"ms":418,"fx":[{
            "motion":"character/mage/effect/animation/chasercluster/vp/chaserclusterbodystartobj_05.ani",
            "at":222,"pos":[0,1,0],"depth":1,"rate":100
        }]
    });
    s.window_ms = Some(13300);
    s.cases["scenarios"][0]["until"] = 13300.into();
    super::variants(
        s,
        [
            "在前方生成炫纹簇，再按技能键引爆。也可等待自动爆炸，造成七次攻击。",
            "生成一枚大型炫纹，自动爆炸时攻击一次。",
            "优先在附近的强敌处生成炫纹簇，立即引爆，造成十四次攻击。",
        ],
        [swing.clone(), swing, quick],
    );
}

fn chaser_press(s: &mut SkillRecord) {
    let template = &s.manifest["live"];
    let route = |v| {
        let mut cast = template.clone();
        let stages = cast["stages"].as_array_mut().unwrap();
        // The old preset had the fast fusion. All three phases use the
        // same clip, continuing on frames 6 and 7 instead of restarting.
        let fuse: f64 = if v == 1 { 102. } else { 203. };
        stages[0]["travel"] = json!([
            [0, [0, 0, 0]],
            [126, [0, 0, 0]],
            [210, [0, 0, 19]],
            [275, [0, 0, 46]],
            [377.124, [0, 0, 54]]
        ]);
        stages[1]["frame"] = 6.into();
        stages[1]["ms"] = fuse.into();
        stages[1]["travel"] = json!([[0, [0, 0, 0]], [16, [0, 0, 5]], [fuse, [0, 0, 5]]]);
        stages[0]["fx"][0]["ms"] = fuse.into();
        stages[1]["fx"][0]["at"] = (fuse - 0.1).into();
        stages[2]["frame"] = 7.into();
        stages[2]["travel"] = json!([
            [0, [0, 0, 0]],
            [32, [0, 0, -20]],
            [64, [0, 0, -37]],
            [113, [0, 0, -59]],
            [366.668, [0, 0, -59]]
        ]);
        stages[3]["travel"] = json!([[0, [0, 0, 0]], [4.142, [0, 0, 0]]]);
        let floor = &mut stages[2]["objects"][0];
        let scale: f64 = if v == 2 { 1.92 } else { 1.54 };
        floor["scale"] = scale.into();
        for window in floor["attacks"][0]["windows"].as_array_mut().unwrap() {
            if !window[1].as_array().unwrap().is_empty() {
                window[1] = json!([
                    [-264, -36, -60, 528, 72, 192],
                    [-198, -56, -60, 396, 108, 192],
                    [-132, -72, -60, 264, 144, 192]
                ]);
            }
        }
        if v == 2 {
            let base = "passiveobject/character/mage/animation/chasersexplosion/chasersexplosionvp";
            let layer = |name: &str, at: u32, ms: u32| json!({"motion":format!("{base}{name}.ani"),"at":at,"ms":ms,"rate":100,"pos":[0,0,0],"scale":scale});
            stages[4]["objects"] = json!([{
                "id":109128847,"pos":[77,1,0],"at":29,"ms":3440,
                "fx":[layer("starteffect_03",0,728),layer("loopeffect_00",728,1822),layer("endeffect_00",2550,890)],
                "attacks":[{"at":731,"end":2550,"pulses":10,"interval":201,
                    "windows":[[731,[[-380.16,-107.52,-46.08,760.32,207.36,696.96],[-253.44,-138.24,-46.08,506.88,276.48,696.96]]]]}]
            }]);
        }
        cast
    };
    let routes = [route(0), route(1), route(2)];
    super::variants(
        s,
        [
            "在武器上融合炫纹，砸向前方。采用试玩初始数量的爆炸范围。",
            "缩短融合时间。牵引位移与多枚融合范围待证。",
            "砸地后留下炫纹风暴，约每 0.2 秒攻击一次，共十次。",
        ],
        routes,
    );
    for case in s.cases["scenarios"].as_array_mut().unwrap() {
        case["until"] = 4400.into();
    }
}
