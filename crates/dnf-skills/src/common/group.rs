use crate::profile::learned;
use dnf_catalog::SkillRecord;
use dnf_sim::world::World;
use serde_json::Value;

pub(crate) fn select<'a>(w: &World, s: &'a SkillRecord, variant: u32) -> Option<&'a Value> {
    let groups = s.manifest["groups"].as_array()?;
    let subtype = match w.actor().weapon.as_str() {
        "short" => 0,
        "katana" => 1,
        "blunt" => 2,
        "heavy" => 3,
        "light" => 5,
        _ => 0,
    };
    let selector = if groups
        .iter()
        .any(|g| g["selector"].as_u64().unwrap_or(0) > 0)
    {
        variant
    } else {
        0
    };
    // Keep source order on ties. The most constrained valid rule wins.
    let mut best = None;
    let mut score = 0;
    for group in groups {
        if group["selector"] != selector {
            continue;
        }
        let cond = &group["conditions"];
        let list = |i: usize| cond[i].as_array().map(Vec::as_slice).unwrap_or_default();
        let matches = |i: usize, n: u32| list(i).is_empty() || list(i).iter().any(|v| v == n);
        let knows = |id: &Value| id.as_u64().is_some_and(|n| learned(w, n as u32) > 0);
        if !matches(0, s.branch)
            || !list(1).iter().all(knows)
            || list(2).iter().any(knows)
            || !matches(3, subtype)
        {
            continue;
        }
        let size = (0..4).map(|i| list(i).len()).sum::<usize>();
        if best.is_none() || size > score {
            best = Some(group);
            score = size;
        }
    }
    best
}

/// Multi-hit divisors belong to the selected skill group and damage key.
pub(crate) fn multi(w: &World, r: dnf_sim::rule::Request, key: &str) -> (u32, f64) {
    let skill = crate::profile::record(r.key);
    let Some(group) = select(w, skill, r.variant) else {
        return (1, 100.);
    };
    let desc = skill.manifest["damageKeys"]
        .as_array()
        .and_then(|keys| keys.iter().find(|d| d["name"] == key));
    let row = group["multi"]
        .as_array()
        .and_then(|rows| rows.iter().find(|v| desc.is_some_and(|d| v[0] == d["key"])));
    row.map_or((1, 100.), |row| {
        (
            row[2].as_u64().unwrap_or(1).max(1) as u32,
            row[3].as_f64().filter(|&ms| ms > 0.).unwrap_or(100.),
        )
    })
}
