use crate::Session;
use dnf_sim::world::EventKind::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Report {
    pub key: String,
    pub variant: u32,
    pub time: f64,
    pub actor: [f64; 6],
    pub targets: Vec<(String, i64)>,
    pub begin: Vec<(f64, u32)>,
    pub end: Vec<(f64, u32, String)>,
    pub motions: Vec<(f64, String, f64)>,
    pub objects: Vec<(f64, u32)>,
    /// Unit placement is separate from the registration of its preparatory object.
    #[serde(default)]
    pub summons: Vec<(f64, u32)>,
    #[serde(default)]
    pub removals: Vec<(f64, u32)>,
    /// Physical contacts are observed independently of damage settlement.
    #[serde(default)]
    pub contacts: Vec<(f64, String)>,
    pub hits: Vec<(f64, String, String, i64)>,
    pub buffs: Vec<(f64, String)>,
    pub states: Vec<(f64, String)>,
    pub costs: Vec<(f64, i64, i64, Option<f64>)>,
    pub refused: Vec<(f64, String)>,
    pub voices: Vec<(f64, String)>,
    pub effects: Vec<(f64, String)>,
    #[serde(default)]
    pub releases: Vec<(f64, String)>,
    #[serde(default)]
    pub missing: Vec<(f64, String, String)>,
}

impl Session {
    pub fn report(&self) -> Report {
        let w = self.world();
        let a = w.actor();
        let mut r = Report {
            key: self.scene().key.to_string(),
            variant: self.scene().variant(),
            time: w.now(),
            actor: [
                a.pose.x,
                a.pose.y,
                a.pose.z,
                a.hp as f64,
                a.mp as f64,
                a.cubes as f64,
            ],
            targets: w
                .targets()
                .iter()
                .map(|t| (t.id.clone(), t.start_hp - t.hp))
                .collect(),
            ..Default::default()
        };
        for e in w.events() {
            let t = e.time;
            match &e.kind {
                Begin { .. } => r.begin.push((t, e.skill.id)),
                End { reason } => r.end.push((t, e.skill.id, reason.to_string())),
                Motion { path, rate, .. } => r.motions.push((t, path.clone(), *rate)),
                Register { object, .. } => r.objects.push((t, *object)),
                Summon { template } => r.summons.push((t, *template)),
                Remove { object } => r.removals.push((t, *object)),
                Accept { target } => r.contacts.push((t, target.clone())),
                Write {
                    target, key, net, ..
                } => r.hits.push((t, target.clone(), key.clone(), *net)),
                Buff { key, .. } => r.buffs.push((t, key.to_string())),
                Status { name, .. } => r.states.push((t, name.to_string())),
                Cost {
                    mp,
                    cubes,
                    cooldown,
                } => r.costs.push((t, *mp, *cubes, Some(*cooldown))),
                StageCost { mp } => r.costs.push((t, *mp, 0, None)),
                RejectCast { reason } => r.refused.push((t, reason.to_string())),
                Voice { actual, .. } => r.voices.push((t, actual.clone())),
                FxCreate { path } => r.effects.push((t, path.clone())),
                FxRelease { path } => r.releases.push((t, path.clone())),
                Missing { kind_name, name } => {
                    r.missing.push((t, kind_name.to_string(), name.clone()))
                }
                _ => {}
            }
        }
        r
    }
}
