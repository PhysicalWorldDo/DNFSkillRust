use crate::{
    profile::{legacy, record},
    registry::linked,
};
use dnf_catalog::{ProfessionKey, SkillKind, six_profession_catalog};
use dnf_sim::{rule::Request, world::World};

pub fn default_chain(key: ProfessionKey) -> &'static [u32] {
    match (key.job, key.branch) {
        (1, 2) => &[6, 80, 19, 5],
        (0, 1) => &[46, 107, 68, 9],
        (0, 2..=5) => &[46, 5, 20, 65],
        _ => &[],
    }
}

pub fn allowed(key: ProfessionKey, id: u32) -> bool {
    let Some(s) = six_profession_catalog().find(key.skill(id)) else {
        return false;
    };
    if !legacy(key) || id == 452 || s.kind == SkillKind::Passive {
        return false;
    }
    match (key.job, key.branch) {
        (1, 2) => member_variant(key, id).is_some(),
        (0, 1) => matches!(
            id,
            5 | 31
                | 46
                | 1
                | 16
                | 8
                | 58
                | 65
                | 105
                | 107
                | 108
                | 109
                | 68
                | 7
                | 9
                | 72
                | 73
                | 98
                | 97
                | 64
                | 77
                | 20
                | 235
                | 236
                | 258
                | 113
        ),
        _ => s.manifest["preset"] == true,
    }
}
fn member_variant(key: ProfessionKey, id: u32) -> Option<u32> {
    let members = record(key.skill(452)).manifest["presetMembers"].as_array()?;
    members
        .iter()
        .find(|v| v["id"] == id)?
        .get("variant")?
        .as_u64()
        .map(|v| v as u32)
}

pub(crate) fn next(w: &World) -> Option<(Request, usize)> {
    let p = w.selection().key.profession();
    let default = default_chain(p);
    let (order, delay) = w.chain().unwrap_or((default, 1500.));
    if !legacy(p) || order.is_empty() {
        return None;
    }
    let start = w.var("chainIndex") as usize % order.len();
    let priority = order.iter().position(|&id| {
        w.ready_at(id).is_some_and(|t| {
            let anchor = if (p.job, p.branch) == (1, 2) {
                t.max(w.var("chainLast"))
            } else {
                t
            };
            w.now() >= anchor + delay
        })
    });
    let index = priority
        .or_else(|| {
            (0..order.len())
                .map(|i| (i + start) % order.len())
                .find(|&i| w.cooldown(order[i]) == 0.)
        })
        .unwrap_or(start);
    let id = order[index];
    let variant = if (p.job, p.branch) == (1, 2) {
        member_variant(p, id)
    } else {
        None
    };
    Some((linked(w, id, variant)?, (index + 1) % order.len()))
}
