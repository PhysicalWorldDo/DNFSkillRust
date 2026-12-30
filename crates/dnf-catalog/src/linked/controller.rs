//! Single-input observations whose secondary also has a real controller.
//! Only the primary is playable. A notification and an object origin are
//! distinct evidence, and neither can substitute for the solo receipt.
use super::{Linked, SkillKey, SkillRecord, digest};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;

const PUNTO: SkillKey = SkillKey::new(13, 3, 2);
const PIERCE: SkillKey = SkillKey::new(3, 3, 66);
const RADAR: SkillKey = SkillKey::new(2, 5, 372);
const LANCE: SkillKey = SkillKey::new(13, 3, 73);
const CHASER: SkillKey = SkillKey::new(3, 3, 320);
const AIM: SkillKey = SkillKey::new(2, 5, 360);
const RADAR_LOOP: &str = "character/gunner/animation/directfeedback_shotloop_body.ani";

impl SkillRecord {
    /// Resolve the primary's variant after validating the demonstration.
    /// The imported Radar Sweep preset became VP2 when its other forms
    /// were added. Aimed Shot itself still exposes only local scenario zero.
    pub fn demonstration_variant(&self, primary: &SkillRecord) -> u32 {
        if !self.has_linked_observation() {
            return primary.controls().selected;
        }
        if self.key() == AIM && primary.key() == RADAR && primary.manifest["live"].is_array() {
            2
        } else {
            0
        }
    }
}

// The nineteen chasers in the original receipt accompany the ordinary
// twenty pokes and a finishing sweep. The other forms have distinct actions.
pub(super) fn pierce_normal<'a>(main: &SkillRecord, rules: &'a [Value]) -> Option<&'a Value> {
    if main.key() != PIERCE || main.manifest.get("followups").is_some() || rules.len() != 3 {
        return None;
    }
    for (i, rule) in rules.iter().enumerate() {
        let options = &main.cases["scenarios"][i]["options"];
        let stages = rule["stages"].as_array()?;
        let body = [
            "randompiercestrikenewloopbody_body",
            "randompiercestrikecp_body",
            "randompiercestrikenewloopbody_vp2",
        ][i];
        let n = [5, 3, 4][i];
        if options["variant"] != i
            || options["level"] != main.level
            || rule["key"] != PIERCE.to_string()
            || rule["action"] != 35
            || rule["level"] != main.level
            || ["requires", "empty", "delegated", "ring", "status"]
                .iter()
                .any(|k| rule.get(*k).is_some())
            || stages.len() != n
            || stages[0]["motion"] != "character/mage/animation/randompiercestrikenewready_body.ani"
        {
            return None;
        }
        let end = if i == 2 { n } else { n - 1 };
        let mut hits = 0;
        for stage in &stages[1..end] {
            let attacks = stage["attacks"].as_array()?;
            let slot = if i == 1 { "92" } else { "12" };
            if stage["motion"] != format!("character/mage/animation/{body}.ani")
                || attacks.iter().any(|a| a["slot"] != slot)
            {
                return None;
            }
            hits += attacks.len();
        }
        if hits != [20, 2, 20][i]
            || (i != 2
                && (stages[end]["motion"]
                    != "character/mage/animation/randompiercestrikenewfinishbody_body.ani"
                    || stages[end]["attacks"].as_array()?.len() != 1
                    || stages[end]["attacks"][0]["slot"] != "13"))
        {
            return None;
        }
    }
    Some(&rules[0])
}

// All three forms share a loop animation. Only the ten-shot form can
// supply the ten parent resolutions in the Aimed Shot receipt.
pub(super) fn radar_vp2<'a>(main: &SkillRecord, rules: &'a [Value]) -> Option<&'a Value> {
    if main.key() != RADAR || main.manifest.get("followups").is_some() || rules.len() != 3 {
        return None;
    }
    for (i, rule) in rules.iter().enumerate() {
        let options = &main.cases["scenarios"][i]["options"];
        let burst = &rule["stages"][2];
        let shots = burst["objects"].as_array()?;
        if options["variant"] != i
            || options["level"] != main.level
            || rule["key"] != RADAR.to_string()
            || rule["action"] != 180
            || rule["level"] != main.level
            || ["requires", "empty", "delegated", "ring", "status"]
                .iter()
                .any(|k| rule.get(*k).is_some())
            || burst["motion"] != RADAR_LOOP
            || shots.len() != [15, 15, 10][i]
            || shots.iter().any(|shot| shot["id"] != 30582)
        {
            return None;
        }
    }
    Some(&rules[2])
}

// Match the same role paths as controller_link._Route. A skill number
// alone does not establish the controller owner's identity.
fn source(s: &SkillRecord) -> bool {
    s.path
        == match s.key() {
            PUNTO => "skill/demoniclancer/quickpunto.skl",
            LANCE => "skill/demoniclancer/serverntlance.skl",
            PIERCE => "skill/mage/randompiercestrike.skl",
            CHASER => "skill/mage/chaser.skl",
            RADAR => "skill/gunner/directfeedback.skl",
            AIM => "skill/gunner/aimshoot.skl",
            _ => return false,
        }
}

pub(super) fn child(primary: SkillKey) -> Option<SkillKey> {
    match primary {
        PUNTO => Some(LANCE),
        PIERCE => Some(CHASER),
        RADAR => Some(AIM),
        _ => None,
    }
}

pub(super) fn route_matches(s: &SkillRecord, link: &Linked<'_>) -> bool {
    match s.key() {
        LANCE => s.manifest["route"] == "controller" && link.kind == "controller_notify",
        CHASER | AIM => s.manifest["route"] == "controller" && link.kind == "controller_object",
        // The solo Super Chaser object requires a separate investigation.
        k if k == SkillKey::new(3, 3, 123) || k == SkillKey::new(13, 1, 73) => false,
        _ => {
            s.manifest["route"] == "no-cast-route"
                && !matches!(link.kind, "controller_notify" | "controller_object")
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Solo {
    state: String,
    sha256: String,
    request: u64,
}

#[derive(Deserialize)]
struct Receipt {
    active: String,
    linked: String,
    kind: String,
    condition: String,
    action: i32,
    linked_action: i32,
    level: u32,
    origin: u32,
    actor_seq: u64,
    linked_controller_seq: u64,
    seq: u64,
    anchor_seq: u64,
    listener_seq: u64,
    query_seq: u64,
    check_seq: u64,
    request_seq: u64,
    notify_seq: u64,
    marker_seq: u64,
    entry_seq: u64,
    controller_seq: u64,
    sample_seq: u64,
    phase_controller_seq: u64,
    phase_seq: u64,
    idle_seq: u64,
    target: u64,
    count: usize,
    units: Vec<Unit>,
    solo: Solo,
    // Decode the remaining fields against the exact route below. In
    // particular a controller_object has no secondary check or notification.
    #[serde(flatten)]
    extra: Value,
}

fn ordered<const N: usize>(seq: [u64; N]) -> bool {
    seq[0] > 0 && seq.windows(2).all(|w| w[0] < w[1])
}

// A row in the cast window cannot prove two distinct unit events. Role
// snapshot sequences and the receipt's aliases are outside this check.
fn distinct_unit_events(rows: &Value) -> bool {
    let mut events = BTreeSet::new();
    rows.as_array().is_some_and(|rows| {
        rows.iter().all(|u| {
            u.as_object().is_some_and(|fields| {
                fields.iter().all(|(name, value)| {
                    !name.ends_with("_seq") || value.as_u64().is_some_and(|seq| events.insert(seq))
                })
            })
        })
    })
}

pub(super) fn matches(
    link: &Linked<'_>,
    s: &SkillRecord,
    main: &SkillRecord,
    live: &Value,
) -> bool {
    let m = &main.manifest;
    let obs = &m["observation"];
    let Some([row]) = obs["controller_links"].as_array().map(Vec::as_slice) else {
        return false;
    };
    let Ok(p) = Receipt::deserialize(row) else {
        return false;
    };
    let (level, action, child_level, slot, phase, motion, count) = match main.key() {
        PUNTO => (
            58,
            28,
            2,
            82,
            0,
            "character/demoniclancer/animation/quickpunto_body.ani",
            2,
        ),
        PIERCE => (
            41,
            35,
            1,
            189,
            1,
            "character/mage/animation/randompiercestrikenewloopbody_body.ani",
            19,
        ),
        RADAR => (36, 180, 1, 168, 2, RADAR_LOOP, 10),
        _ => return false,
    };
    let variant = s.demonstration_variant(main) as usize;
    let variants = if variant == 2 || (main.key() == PIERCE && m["live"].is_array()) {
        3
    } else {
        1
    };
    let scene = &main.cases["scenarios"][variant];
    child(main.key()) == Some(s.key())
        && source(main)
        && source(s)
        && p.active == main.key().to_string()
        && p.linked == s.key().to_string()
        && p.kind == link.kind
        && !p.condition.trim().is_empty()
        && p.seq == link.seq
        && p.actor_seq == link.actor_seq
        && ordered([p.linked_controller_seq, p.actor_seq])
        && m["actor_seq"]
            .as_u64()
            .is_some_and(|seq| seq > p.linked_controller_seq && seq != p.actor_seq)
        && p.origin == s.job * 10000 + s.skill
        && main.level == level
        && main.action == Some(action)
        && m["index_action"] == action
        && p.action == action
        && p.linked_action == slot
        && s.action == Some(slot)
        && p.level == child_level
        && link.level == child_level
        && p.solo.state == "no-action"
        && p.solo.request > 0
        && digest(&p.solo.sha256)
        && p.solo.sha256 != link.sha256
        && s.manifest.get("trial_state").is_none()
        && m.get("trial_state").is_none()
        && m["route"] == "controller"
        && obs["op"] == "cast"
        && obs["request"].as_u64().is_some_and(|v| v > 0)
        && ["redirect", "empty", "ring", "status"]
            .iter()
            .all(|k| obs.get(*k).is_none())
        && ["empty", "delegated", "ring", "status"]
            .iter()
            .all(|k| live.get(*k).is_none())
        && live["stages"][phase]["motion"] == motion
        && main.scenario_count() == variants
        && main.controls().tags.len() == variants
        && main.window_ms.is_some_and(|ms| scene["until"] == ms)
        && scene["options"]["variant"] == variant
        && scene["options"]["targets"]
            .as_array()
            .is_some_and(|v| v.len() == 1 && v[0]["mode"] == "lock")
        && scene["inputs"] == serde_json::json!([[0, "A", true], [39, "A", false]])
        && p.count == count
        && p.units.len() == count
        && p.target > 0
        && distinct_unit_events(&row["units"])
        && ordered([
            p.anchor_seq,
            p.listener_seq,
            p.query_seq,
            p.check_seq,
            p.request_seq,
            p.notify_seq,
            p.marker_seq,
            p.entry_seq,
            p.controller_seq,
            p.sample_seq,
            p.seq,
            p.idle_seq,
        ])
        && p.valid_units()
        && match main.key() {
            PUNTO => p.lance(),
            _ => {
                ordered([p.sample_seq, p.phase_controller_seq, p.phase_seq, p.seq])
                    && p.seq == p.units[0].submit_seq
                    && if main.key() == PIERCE {
                        p.chasers()
                    } else {
                        p.radar()
                    }
            }
        }
}

#[derive(Deserialize)]
struct Unit {
    object: u32,
    entity: u64,
    unit: u64,
    target: u64,
    submit_seq: u64,
    submit_result_seq: u64,
    registration_seq: u64,
    birth_seq: u64,
    first_update_seq: u64,
    update_end_seq: u64,
    #[serde(flatten)]
    extra: Value,
}

#[derive(Deserialize)]
struct Landing {
    hit_seq: u64,
    accepted_seq: u64,
    resolution_seq: u64,
    summary_seq: u64,
    resolution_end_seq: u64,
    retire_seq: u64,
    destructor_seq: u64,
    #[serde(flatten)]
    extra: Value,
}

impl Unit {
    fn landing(&self, idle: u64) -> Option<Landing> {
        let hit = Landing::deserialize(&self.extra).ok()?;
        // A script object may hit before its first update. The resolution
        // still follows that update, and retirement may precede the summary.
        (ordered([
            self.birth_seq,
            hit.hit_seq,
            hit.accepted_seq,
            hit.resolution_seq,
            hit.summary_seq,
            hit.resolution_end_seq,
            idle,
        ]) && ordered([
            self.update_end_seq,
            hit.resolution_seq,
            hit.retire_seq,
            hit.destructor_seq,
        ]) && hit.resolution_end_seq < hit.destructor_seq)
            .then_some(hit)
    }
}

impl Receipt {
    fn valid_units(&self) -> bool {
        let mut entities = BTreeSet::new();
        let mut units = BTreeSet::from([self.target]);
        let mut previous = self.phase_seq;
        self.units.iter().all(|u| {
            let ok = u.target == self.target
                && u.entity > 0
                && entities.insert(u.entity)
                && u.unit > 0
                && units.insert(u.unit)
                && ordered([
                    previous,
                    u.submit_seq,
                    u.submit_result_seq,
                    u.registration_seq,
                    u.birth_seq,
                    u.first_update_seq,
                    u.update_end_seq,
                    self.idle_seq,
                ])
                && u.submit_result_seq - u.submit_seq == 1;
            previous = u.submit_seq;
            ok
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Notification {
    gate_seq: u64,
    refresh_seq: u64,
    eligibility_seq: u64,
    descriptor_seq: u64,
    linked_begin_seq: u64,
    linked_check_seq: u64,
    linked_end_seq: u64,
    linked_notify_seq: u64,
    linked_marker_seq: u64,
    linked_done_seq: u64,
    key_seq: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Visual {
    visual_seq: u64,
    fx_seq: u64,
    render_seq: u64,
    release_seq: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chasers {
    key_seq: u64,
    cutoff_seq: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Chaser {
    parent_hit_seq: u64,
    parent_accepted_seq: u64,
    parent_resolution_seq: u64,
    parent_end_seq: u64,
    last_update_seq: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Shot {
    text_seq: u64,
    parent_submit_seq: u64,
    parent_birth_seq: u64,
    parent_unit: u64,
    parent_hit_seq: u64,
    parent_resolution_seq: u64,
    value_seq: u64,
    command_seq: u64,
    key_seq: u64,
    close_seq: u64,
    parent_end_seq: u64,
}

impl Receipt {
    fn lance(&self) -> bool {
        let Ok(n) = Notification::deserialize(&self.extra) else {
            return false;
        };
        if self.phase_controller_seq != self.controller_seq
            || self.phase_seq != self.sample_seq
            || n.linked_notify_seq != self.seq
            || !ordered([
                self.controller_seq,
                n.gate_seq,
                n.refresh_seq,
                self.phase_seq,
                n.eligibility_seq,
                n.linked_begin_seq,
                n.linked_check_seq,
                n.linked_end_seq,
                n.descriptor_seq,
                self.seq,
                n.linked_marker_seq,
                n.linked_done_seq,
                n.key_seq,
                self.units[0].submit_seq,
            ])
            || n.linked_begin_seq - n.eligibility_seq != 1
            || n.descriptor_seq - n.linked_end_seq != 1
            || self.units[0].submit_seq - n.key_seq != 1
        {
            return false;
        }
        // Only the two launched projectiles qualify, never a resident lance.
        self.units.iter().zip([26566, 26567]).all(|(u, id)| {
            let Some(hit) = u.landing(self.idle_seq) else {
                return false;
            };
            let Ok(v) = Visual::deserialize(&hit.extra) else {
                return false;
            };
            u.object == id
                && ordered([
                    n.linked_done_seq,
                    v.visual_seq,
                    v.fx_seq,
                    u.submit_seq,
                    v.render_seq,
                    v.release_seq,
                ])
                && (id != 26566 || (v.visual_seq - n.linked_done_seq == 1 && v.fx_seq < n.key_seq))
        })
    }

    fn chasers(&self) -> bool {
        let Ok(c) = Chasers::deserialize(&self.extra) else {
            return false;
        };
        if c.key_seq.checked_add(1) != Some(self.seq) {
            return false;
        }
        self.units.iter().enumerate().all(|(i, u)| {
            let Ok(h) = Chaser::deserialize(&u.extra) else {
                return false;
            };
            u.object == 25223
                && ordered([
                    self.phase_seq,
                    h.parent_hit_seq,
                    h.parent_accepted_seq,
                    h.parent_resolution_seq,
                    u.submit_seq,
                    u.submit_result_seq,
                    h.parent_end_seq,
                    u.birth_seq,
                ])
                && u.submit_seq - h.parent_resolution_seq == if i == 0 { 3 } else { 1 }
                && ordered([self.idle_seq, h.last_update_seq, c.cutoff_seq])
        })
    }

    fn radar(&self) -> bool {
        let mut ids: BTreeSet<_> = self.units.iter().map(|u| u.unit).collect();
        ids.insert(self.target);
        self.extra.as_object().is_some_and(|v| v.is_empty())
            && self.units.iter().all(|u| {
                let Some(hit) = u.landing(self.idle_seq) else {
                    return false;
                };
                let Ok(s) = Shot::deserialize(&hit.extra) else {
                    return false;
                };
                // Each shot creates a second 30582 inside the first one's
                // resolution. Only this second unit belongs to Aimed Shot.
                u.object == 30582
                    && s.parent_unit > 0
                    && ids.insert(s.parent_unit)
                    && ordered([
                        self.phase_seq,
                        s.text_seq,
                        s.parent_submit_seq,
                        s.parent_birth_seq,
                        s.parent_hit_seq,
                        s.parent_resolution_seq,
                        s.value_seq,
                        s.command_seq,
                        s.key_seq,
                        u.submit_seq,
                        u.submit_result_seq,
                        s.close_seq,
                        s.parent_end_seq,
                        hit.resolution_seq,
                    ])
                    && s.close_seq < u.birth_seq
                    && u.submit_seq - s.value_seq == 4
                    && u.submit_seq - s.command_seq == 3
                    && u.submit_seq - s.key_seq == 2
                    && s.close_seq - u.submit_seq == 3
            })
    }
}

#[test]
fn chasers_require_the_original_poke_sequence() {
    let catalog = crate::six_profession_catalog();
    let Some(main) = catalog.find(PIERCE) else {
        return;
    };
    let chaser = catalog.find(CHASER).unwrap();
    assert_eq!(chaser.demonstration_variant(main), 0);
    chaser.check_linked_primary(main).unwrap();
    let mut swapped = main.clone();
    swapped.manifest["live"].as_array_mut().unwrap().swap(0, 2);
    assert!(chaser.check_linked_primary(&swapped).is_err());
    let mut incomplete = main.clone();
    incomplete.manifest["live"][0]["stages"][2]["attacks"]
        .as_array_mut()
        .unwrap()
        .pop();
    assert!(chaser.check_linked_primary(&incomplete).is_err());
}

#[test]
fn aimed_shot_replays_only_the_ten_shot_radar_preset() {
    let catalog = crate::six_profession_catalog();
    let Some(main) = catalog.find(RADAR) else {
        // A legacy-only catalog can be built without extension batches.
        return;
    };
    let aim = catalog.find(AIM).unwrap();
    assert_eq!(aim.demonstration_variant(main), 2);
    aim.check_linked_primary(main).unwrap();

    let mut radar = main.clone();
    radar.cases["scenarios"][0]["options"]["x"] = 1.into();
    aim.check_linked_primary(&radar).unwrap();
    radar.cases["scenarios"][2]["options"]["x"] = 1.into();
    assert!(aim.check_linked_primary(&radar).is_err());

    let mut radar = main.clone();
    radar.manifest["live"].as_array_mut().unwrap().swap(0, 2);
    assert!(aim.check_linked_primary(&radar).is_err());
    let mut radar = main.clone();
    radar.cases["scenarios"][2]["options"]["variant"] = 0.into();
    assert!(aim.check_linked_primary(&radar).is_err());
    let mut linked = aim.clone();
    linked.cases["scenarios"][0]["options"]["variant"] = 2.into();
    assert!(linked.check_linked_primary(main).is_err());

    // The historical single-preset registration still uses variant zero.
    radar.manifest["live"] = radar.manifest["live"][2].take();
    radar.cases["scenarios"] = Value::Array(vec![radar.cases["scenarios"][2].take()]);
    let controls = radar
        .registration
        .as_mut()
        .unwrap()
        .controls
        .as_mut()
        .unwrap();
    controls.tags.truncate(1);
    controls.notes.truncate(1);
    assert_eq!(aim.demonstration_variant(&radar), 0);
    aim.check_linked_primary(&radar).unwrap();
}
