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
    /// Contacts by registered minions, including those after caster recovery.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub summon_contacts: Vec<(f64, u32, String)>,
    /// Child registrations and retirements (time, summoning unit, object).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub summon_objects: Vec<(f64, u32, u32)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub summon_removals: Vec<(f64, u32, u32)>,
    pub hits: Vec<(f64, String, String, i64)>,
    pub buffs: Vec<(f64, String)>,
    pub states: Vec<(f64, String)>,
    pub costs: Vec<(f64, i64, i64, Option<f64>)>,
    pub refused: Vec<(f64, String)>,
    pub voices: Vec<(f64, String)>,
    /// Time, cast and resolved tag of each targeted playback stop.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub voice_stops: Vec<(f64, u64, String)>,
    /// (time, requested cue, unresolved tag, reason). Excluded from playback.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unresolved_voices: Vec<(f64, String, String, String)>,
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
        let mut minions = std::collections::BTreeMap::new();
        for e in w.events() {
            let t = e.time;
            match &e.kind {
                Begin { .. } => r.begin.push((t, e.skill.id)),
                End { reason } => r.end.push((t, e.skill.id, reason.to_string())),
                Motion { path, rate, .. } => r.motions.push((t, path.clone(), *rate)),
                Register { object, .. } => {
                    r.objects.push((t, *object));
                    // The cast can be shared by fifteen different units.
                    // Follow the entity chain even after an ancestor retires.
                    if let Some(&template) = minions.get(&e.parent) {
                        minions.insert(e.entity, template);
                        r.summon_objects.push((t, template, *object));
                    }
                }
                Summon { template } => {
                    minions.insert(e.entity, *template);
                    r.summons.push((t, *template));
                }
                Remove { object } => {
                    r.removals.push((t, *object));
                    if let Some(&template) = minions.get(&e.entity)
                        && template != *object
                    {
                        r.summon_removals.push((t, template, *object));
                    }
                }
                Accept { target } => {
                    r.contacts.push((t, target.clone()));
                    if let Some(&template) = minions.get(&e.entity) {
                        r.summon_contacts.push((t, template, target.clone()));
                    }
                }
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
                VoiceStop { actual } => r.voice_stops.push((t, e.cast, (*actual).into())),
                UnresolvedVoice { key, tag, reason } => {
                    r.unresolved_voices
                        .push((t, key.clone(), tag.clone(), reason.clone()))
                }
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
