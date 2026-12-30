//! Skill owner, selected damage group and attribution of passive bonuses.
//! Unsupported auxiliary coefficients stay explicit (None) in the event log.
use super::group;
use crate::profile::*;
use dnf_catalog::{SkillRecord, six_profession_catalog};
use dnf_sim::{damage::DamageInput, rule::Request, world::World};
use serde_json::Value;

pub(crate) fn grown(m: &Value, rank: u32, constant: bool) -> f32 {
    let base = m["base"].as_f64().unwrap_or(0.) as f32;
    let scale = match m["growth"].as_u64() {
        Some(2) => 8.,
        Some(3) => 12.,
        Some(5) => 17.,
        _ => 1.,
    };
    if constant {
        base
    } else {
        (base * scale - base) * (rank.saturating_sub(1) as f32) * (1. / 69.) + base
    }
}
pub(crate) fn factor(v: f64) -> f32 {
    1. + v as f32 * 0.001
}
pub(crate) fn rank(w: &World, id: u32, col: usize) -> f64 {
    let level = learned(w, id);
    if level == 0 {
        return 0.;
    }
    six_profession_catalog()
        .find(w.selection().key.profession().skill(id))
        .map_or(0., |s| row(s, level, col))
}
pub(crate) fn training(w: &World, key: &str) -> f32 {
    let col = match key {
        "jump_attack" | "basicattackjump" => 2,
        "dash_attack" | "basicattackdash" => 1,
        _ => 0,
    };
    let v = rank(w, 174, col) as f32;
    if v > 0. { v } else { 1000. }
}
pub(crate) fn percent(input: f32, light: bool) -> DamageInput {
    DamageInput {
        attack: (input - 100.) as i64,
        light,
        power: None,
    }
}
fn details<'a>(s: &'a SkillRecord, key: &str) -> Option<&'a Value> {
    s.manifest["damageKeys"]
        .as_array()?
        .iter()
        .find(|a| a["name"] == key)
}
pub(crate) fn resolve(
    w: &World,
    r: Request,
    key: &str,
    bonus: f64,
    object: Option<u32>,
) -> Option<DamageInput> {
    if r.key.profession() != w.selection().key.profession() {
        return None;
    }
    if (r.key.job, r.key.branch) == (14, 5) {
        if matches!(r.key.id, 174 | 287 | 289) {
            return if object.is_none() {
                crate::live::infighter::basic::resolve(w, r, key)
            } else {
                None
            };
        }
        return crate::live::infighter::damage::resolve(w, r, key, object);
    }
    if !legacy(r.key.profession()) {
        return None;
    }
    if (r.key.job, r.key.branch) == (1, 2) {
        return crate::fighter::striker::damage::resolve(w, r, key, bonus);
    }
    let catalog = six_profession_catalog();
    let skill = catalog.find(r.key)?;
    let id = r.key.id;
    let b = r.key.branch;
    let prof = r.key.profession();
    if id == 174 || id == 17 && key == "jump_attack" {
        let (modifier, _, _) = crate::swordman::damage::modifiers(w, 174, key, None);
        if (r.key.job, b) == (0, 1) && object.is_none() && w.actor().weapon == "light" {
            // 7142: BasicAttackGrowType1 (482), group 0, uses indices 3/4
            // instead of the ATK bonus. Both read 174.attack (column 0).
            let coefficient = match (id, key) {
                (174, "dash_attack") => Some(344.7),
                (17, "jump_attack") => Some(734.7),
                _ => None,
            };
            if let Some(base) = coefficient {
                let actor = training(w, "attack") * modifier * 0.001;
                return Some(percent(base * actor, false));
            }
        }
        let raw = training(w, key) * modifier;
        return Some(percent((raw as f64 * (1. + bonus / 100.)) as f32, false));
    }
    let g = group::select(w, skill, r.variant)?;
    let desc = details(skill, key);
    let mut weight = g["weights"][key].as_f64()?;
    let (source, owner, level) = if let Some(redirect) = desc
        .and_then(|d| d["redirect_skill"].as_u64())
        .filter(|id| *id != 0)
    {
        let s = catalog.find(prof.skill(redirect as u32))?;
        let owner = desc?["redirect_name"].as_str()?;
        weight = (weight * group::select(w, s, 0)?["weights"][owner].as_f64()?) as f32 as f64;
        (s, owner, learned(w, s.skill))
    } else {
        (skill, key, r.level)
    };
    let divisor = group::multi(w, r, key).0.max(1);
    let constant = b != 1
        && details(source, owner)
            .and_then(|a| a["growth"].as_array())
            .is_some_and(|items| items.iter().any(|v| v[0] == 1 && v[1] == 0));
    let weighted = grown(&source.manifest, level, constant) * (weight / divisor as f64) as f32;
    let (mut multiplier, potential, basic) =
        crate::swordman::damage::modifiers(w, source.skill, owner, object);
    if basic {
        multiplier = training(w, owner) * multiplier * 0.001;
    }
    let mut scaled = weighted * multiplier;
    for f in potential {
        scaled *= f;
    }
    if (r.key.job, b, id, object) == (0, 2, 87, Some(20054))
        && matches!(key, "attack1" | "attack2")
        && let Some(scale) = crate::swordman::soulbringer::blache_preset_scale(w, r)
    {
        scaled *= scale;
    }
    let light = match b {
        2 => !matches!(id, 8 | 20 | 31 | 64 | 65),
        4 => !matches!(id, 8 | 31 | 64 | 65 | 46),
        5 => id == 77,
        _ => matches!(id, 5 | 77),
    };
    let frenzy = b == 3
        && matches!(id, 11 | 17)
        && g["conditions"][1]
            .as_array()
            .is_some_and(|a| a.iter().any(|n| n == 76));
    if frenzy
        || matches!(id, 20 | 31 | 64 | 65)
        || matches!(b, 3 | 4) && !matches!(id, 1 | 5 | 8 | 11 | 16 | 17 | 77)
    {
        let stats = w.actor().stats;
        let mut independent = stats.independent_base + stats.independent_bonus;
        if b == 3 && w.has("memory") {
            independent = (independent * factor(rank(w, 90, 1))).trunc();
        }
        return Some(DamageInput {
            attack: 0,
            power: Some(scaled * 0.01 * independent),
            light,
        });
    }
    Some(percent(scaled, light))
}
