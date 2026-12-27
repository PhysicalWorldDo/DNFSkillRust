use crate::{common::damage::*, profile::*};
use dnf_catalog::six_profession_catalog;
use dnf_sim::{damage::DamageInput, rule::Request, world::World};

pub(crate) fn resolve(w: &World, r: Request, key: &str, bonus: f64) -> Option<DamageInput> {
    let id = r.key.id;
    let s = six_profession_catalog().find(r.key)?;
    let m = &s.manifest;
    let basic = id == 174
        || m["hooks"]
            .as_array()
            .is_some_and(|a| a.iter().any(|v| v == "use basic attack all"));
    let owner = if basic { 174 } else { id };
    let mut multiplier = 1f32;
    for p in m["passives"].as_array().into_iter().flatten() {
        let n = p["id"].as_u64()? as u32;
        let level = w
            .actor()
            .passives
            .get(&n)
            .copied()
            .unwrap_or_else(|| p["level"].as_u64().unwrap_or(0) as u32);
        if level == 0
            || p["excluded"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == owner))
        {
            continue;
        }
        multiplier *= factor(p["values"][level as usize - 1].as_f64()?);
    }
    let prior = w.selection();
    if matches!(prior.key.id, 237 | 241 | 245) && prior.variant >= 2 {
        let data = &record(prior.key).manifest["prior"];
        let target = data["targets"][(prior.variant - 2) as usize].as_u64();
        if target.is_none_or(|a| a == owner as u64)
            && !data["excluded"]
                .as_array()
                .is_some_and(|a| a.iter().any(|v| v == owner))
        {
            multiplier *= factor(rank(
                w,
                prior.key.id,
                data["column"].as_u64().unwrap_or(0) as usize,
            ));
        }
    }
    if id == 174 {
        return Some(percent(
            ((training(w, key) * multiplier) as f64 * (1. + bonus / 100.)) as f32,
            false,
        ));
    }
    if basic {
        multiplier = training(w, key) * multiplier * 0.001;
    }
    let group = match id {
        4 | 6 | 80 => u32::from(learned(w, 122) > 0),
        19 | 28 | 47 | 68 | 82 | 83 | 102 | 103 => r.variant,
        _ => 0,
    };
    let g = m["groups"]
        .as_array()?
        .iter()
        .find(|g| g["group"] == group)?;
    let divisor = match (id, key) {
        (17 | 68 | 82, "attack1") => g["multi"][0][2].as_f64().unwrap_or(1.),
        (58, "attack1") => row(s, r.level, 1),
        (83, "attack1") if r.variant != 2 => field(s, 1),
        (83, "attack2") if r.variant == 2 => 4.,
        (_, "attack1") => g["n"].as_f64().unwrap_or(1.),
        _ => 1.,
    };
    let weight = g["weights"][key].as_f64()? as f32 / divisor.max(1.) as f32;
    let mut raw = grown(m, r.level, false) * weight * multiplier;
    raw *= match (id, r.variant) {
        (19 | 68, 1) | (28, 0) => 1.55,
        (80, 0) => 0.75,
        _ => 1.,
    };
    if id == 86 {
        let q = w.actor().stats;
        return Some(DamageInput {
            power: Some(raw * ((q.independent_base + q.independent_bonus) / 100.)),
            ..Default::default()
        });
    }
    Some(percent(raw, false))
}
