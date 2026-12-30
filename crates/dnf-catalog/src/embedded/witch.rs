//! Witch machine timing and skill options.
use crate::{SkillCatalog, SkillRecord};
use serde_json::json;

pub(super) fn register(catalog: &mut SkillCatalog) {
    for p in &mut catalog.professions {
        if (p.job, p.branch) != (3, 4) {
            continue;
        }
        for s in &mut p.skills {
            match s.skill {
                87 => shaved_ice(s),
                // Both passive demonstrations replay the ordinary machine.
                // Let the last explosion and its draw finish before closing.
                86 | 195 => {
                    s.window_ms = Some(5400);
                    s.cases["scenarios"][0]["until"] = 5400.into();
                }
                _ => {}
            }
        }
    }
}

fn shaved_ice(s: &mut SkillRecord) {
    // All three native options used the same talisman assembly and
    // the same two object IDs. The rider and machine finish independently.
    let route = |v: usize| {
        let mut cast = s.manifest["live"].clone();
        let phases = cast["stages"].as_array_mut().unwrap();
        phases[0]["ms"] = 768.into();
        phases[0]["travel"] = json!([[0, [0, 0, 0]], [767, [0, 0, 0]], [768, [177, 0, 0]]]);
        phases[1]["ms"] = 382.into();
        for (stage, at) in phases[..2].iter_mut().zip([40, 264]) {
            let obj = &mut stage["objects"][0];
            obj["at"] = at.into();
            // The Rust object controller owns the later animations and
            // collision intervals, including an early dismount.
            for field in ["motion_end", "attacks", "ms"] {
                obj.as_object_mut().unwrap().remove(field);
            }
            obj["fx"]
                .as_array_mut()
                .unwrap()
                .retain(|fx| fx["motion"].as_str().unwrap().ends_with("startback_04.ani"));
        }
        phases.remove(3);
        phases[2]["ms"] = [948, 100, 12][v].into();
        phases[2]["rate"] = 200.into();
        if v == 2 {
            phases.truncate(3);
        } else {
            let release = if v == 0 { 93 } else { -95 };
            let at = if v == 0 { 948 } else { 100 };
            phases[2]["travel"] =
                json!([[0, [0, 0, 0]], [at - 1, [0, 0, 0]], [at, [release, 0, 275]]]);
            phases[3]["ms"] = 350.into();
            phases[3]["travel"] = json!([
                [0, [0, 0, 0]],
                [60, [-30, 0, -32]],
                [120, [-60, 0, -69]],
                [180, [-90, 0, -112]],
                [240, [-120, 0, -161]],
                [300, [-150, 0, -217]],
                [350, [-175, 0, -275]]
            ]);
            phases[4]["ms"] = 502.into();
            phases[4].as_object_mut().unwrap().remove("travel");
        }
        cast
    };
    let routes = [route(0), route(1), route(2)];
    s.window_ms = Some(5400);
    s.cases["scenarios"][0]["until"] = 5400.into();
    super::variants(
        s,
        [
            "组装后旋转并弹出，装置留场继续攻击。骑乘中可按跳跃键提前引爆。",
            "高速旋转并提早弹出，装置继续运转至爆炸。弹出前可按跳跃键离开。",
            "装配后快速收招，搅拌及爆炸范围扩大。配料联动待验证。",
        ],
        routes,
    );
}
