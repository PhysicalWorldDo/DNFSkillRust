//! A linked active participated in a measured cast. Only its primary had an
//! input. Validate the evidence, then compare the actual replay inputs.
use crate::{ProfessionCatalog, SkillKey, SkillKind, SkillRecord};
use serde::Deserialize;
use serde_json::Value;

mod controller;
#[cfg(test)]
mod tests;

const RING: SkillKey = SkillKey::new(3, 2, 310);
const MIRAGE: SkillKey = SkillKey::new(13, 2, 9);
const BACKSTEP: SkillKey = SkillKey::new(13, 2, 169);
// Full targeted form, in notification order (not landing order).
const RING_SOURCES: [u32; 15] = [311, 47, 46, 79, 78, 77, 76, 45, 44, 80, 23, 24, 21, 22, 25];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Linked<'a> {
    skill: u32,
    level: u32,
    primary: u32,
    kind: &'a str,
    seq: u64,
    actor_seq: u64,
    sha256: &'a str,
}

impl ProfessionCatalog {
    pub(crate) fn check_linked_active(&self, s: &SkillRecord) -> Result<(), &'static str> {
        let m = &s.manifest;
        if m["observation"].get("controller_links").is_some() {
            // Check the reverse edge too. Removing a child must not leave
            // a primary with an orphaned controller observation.
            let child = controller::child(s.key())
                .and_then(|key| self.find(key.id))
                .ok_or("missing controller link target")?;
            return child.check_linked_primary(s);
        }
        if m["live"].get("ring").is_some()
            || m["observation"].get("ring").is_some()
            || (s.key() == RING && m.get("live").is_some())
        {
            return self.check_ring(s);
        }
        if m.get("live_linked").is_some() {
            let primary = s
                .controls()
                .primary
                .and_then(|id| self.find(id))
                .ok_or("missing live_linked primary")?;
            return s.check_linked_primary(primary);
        }
        if s.key() == MIRAGE && (m["live"].is_array() || m.get("followups").is_some()) {
            independent(s).ok_or("invalid standing or combat Mirage evidence")?;
            let rules = m["live"].as_array().ok_or("missing Mirage rules")?;
            for rule in rules.iter().skip(1) {
                let req = Requirement::deserialize(&rule["requires"])
                    .map_err(|_| "invalid Mirage prerequisite")?;
                let lead = self.find(req.lead).ok_or("missing Mirage prerequisite")?;
                let live = independent(lead).ok_or("Mirage lead requires its own cast")?;
                if lead.key() != MIRAGE.profession().skill(req.lead)
                    || lead.manifest["route"] != "controller"
                    || !lead.manifest["observation"]["sha256"]
                        .as_str()
                        .is_some_and(digest)
                    || lead.level != req.level
                    || lead.action != Some(req.action)
                    || !live["stages"].as_array().is_some_and(|stages| {
                        stages.iter().any(|stage| stage["motion"] == req.motion)
                    })
                {
                    return Err("Mirage prerequisite does not match the recorded lead");
                }
            }
        }
        if m["route"] != "no-cast-route" {
            return Ok(());
        }
        s.check_no_cast()?;
        if !s.controls().tags.is_empty() || !s.cases.is_null() {
            return Err("no-cast-route demonstration requires live_linked evidence");
        }
        Ok(())
    }
}

impl SkillRecord {
    fn check_no_cast(&self) -> Result<(), &'static str> {
        if ["live", "live_passive", "observation", "followups"]
            .iter()
            .any(|field| self.manifest.get(field).is_some())
        {
            return Err("no-cast-route cannot claim a separate cast or passive");
        }
        Ok(())
    }

    /// Check a linked active against the selected independent primary, including
    /// the observation and copied replay. The catalog validates the complete
    /// profession separately (including all sources of a full summon).
    pub fn check_linked_primary(&self, primary: &SkillRecord) -> Result<(), &'static str> {
        self.check_no_cast()?;
        let m = &self.manifest;
        let proof =
            Linked::deserialize(&m["live_linked"]).map_err(|_| "invalid live_linked fields")?;
        if !self.has_linked_observation()
            || !controller::route_matches(self, &proof)
            || m["preset"] != "learned"
            || proof.skill != self.skill
            || proof.level == 0
            || self.learned_level() != Some(proof.level)
            || m.get("index_action") != Some(&Value::from(self.action))
            || proof.seq == 0
            || proof.actor_seq == 0
            || m["actor_seq"] != proof.actor_seq
        {
            return Err("live_linked identity, slot, preset or sequence mismatch");
        }
        let id = proof.primary;
        let c = self.controls();
        // A ring option changes only the selected member. Every local
        // variant must replay the same primary, with no second input.
        let ring_options = primary.key() == RING
            && matches!((self.key().job, self.key().branch, self.skill), (3, 2, 46 | 47 | 311))
            && proof.kind == "summon"
            && c.tags == ["普通", "VP1", "VP2"];
        let count = if ring_options { 3 } else { 1 };
        if id == self.skill
            || c.primary != Some(id)
            || !c
                .demo
                .as_ref()
                .is_some_and(|ids| ids.len() == count && ids.iter().all(|&i| i == id))
            || c.selected != 0
            || c.tags.len() != count
            || c.related.is_some()
            || self.scenario_count() != count
        {
            return Err("live_linked requires one demonstration per option through its primary");
        }
        let variant = self.demonstration_variant(primary);
        let live = independent_at(primary, variant)
            .ok_or("live_linked primary must be an independent observed active")?;
        if primary.key() != self.key().profession().skill(id)
            || !proof.matches_cast(self, primary, live)
        {
            return Err("live_linked primary must be an independent observed active");
        }
        if !digest(proof.sha256) || primary.manifest["observation"]["sha256"] != proof.sha256 {
            return Err("live_linked does not identify the primary observation");
        }
        let actual = &self.cases["scenarios"][0];
        let mut expected = primary.cases["scenarios"][variant as usize].clone();
        if expected["options"]["level"] != primary.level {
            return Err("missing or mismatched primary scenario level");
        }
        // Local variants are independent of the primary's selected variant.
        if variant != 0 {
            expected["options"]["variant"] = 0.into();
        }
        expected["options"]["level"] = self.level.into();
        expected["type"] = actual["type"].clone();
        // Mirage's linked copy predates its longer combat variants.
        let same_window = if ring_options {
            expected["until"] = 5850.into();
            self.window_ms == Some(5850)
        } else if primary.key() == MIRAGE && primary.manifest["live"].is_array() {
            self.window_ms.is_some_and(|ms| actual["until"] == ms)
        } else {
            self.window_ms == primary.window_ms
        };
        if actual != &expected || c.speed != primary.controls().speed || !same_window {
            return Err("live_linked must replay the observed primary scenario unchanged");
        }
        for v in 1..count {
            expected["options"]["variant"] = v.into();
            if self.cases["scenarios"][v] != expected {
                return Err("linked VP changes primary replay inputs");
            }
        }
        Ok(())
    }
}

impl ProfessionCatalog {
    /// Validate the primary even when some internal skills demonstrate a
    /// different cast (e.g. 315). Media and event playback belong to the rules.
    fn check_ring(&self, s: &SkillRecord) -> Result<(), &'static str> {
        let live = &s.manifest["live"];
        let obs = &s.manifest["observation"];
        let ring = &live["ring"];
        let receipt = &obs["ring"];
        if s.key() != RING
            || independent(s).is_none()
            || s.level != 1
            || s.action != Some(113)
            || s.manifest["route"] != "controller"
            || !live["stages"].as_array().is_some_and(Vec::is_empty)
            || live.get("delegated").is_some()
            || live.get("empty").is_some()
            || obs.get("empty").is_some()
            || !obs["sha256"].as_str().is_some_and(digest)
            || receipt.get("body_action") != Some(&Value::Null)
            || s.scenario_count() != 1
            || s.cases["scenarios"][0]["options"]["targets"]
                .as_array()
                .is_none_or(Vec::is_empty)
        {
            return Err("expected the full targeted 3:2:310 cast without an actor action");
        }
        let mut notify = receipt["notify_seq"]
            .as_u64()
            .ok_or("missing ring notification")?;
        let circles = ring["circles"].as_array().ok_or("missing ring sources")?;
        let registrations = receipt["registrations"]
            .as_array()
            .ok_or("missing ring registrations")?;
        if notify == 0
            || ring["notify_seq"] != notify
            || circles.len() != RING_SOURCES.len()
            || registrations.len() != circles.len()
        {
            return Err("incomplete ring observation");
        }
        for (i, source) in RING_SOURCES.into_iter().enumerate() {
            let entry = self.find(source).ok_or("missing internal summon skill")?;
            let circle = &circles[i];
            let seq = circle["notify_seq"]
                .as_u64()
                .ok_or("missing summon notification")?;
            if entry.kind != SkillKind::Active
                || entry.is_legacy()
                || entry.manifest["route"] != "no-cast-route"
                || entry
                    .learned_level()
                    .is_none_or(|level| level == 0 || circle["level"] != level)
                || circle["source"] != source
                || circle["id"] != 48024
                || seq <= notify
                || registrations[i].as_u64().is_none_or(|r| r <= seq)
                || registrations[..i].contains(&registrations[i])
                || circle["summon"]["registration"] != registrations[i]
            {
                return Err("ring source, level, notification or registration mismatch");
            }
            notify = seq;
        }
        Ok(())
    }
}

impl Linked<'_> {
    fn matches_cast(&self, linked: &SkillRecord, primary: &SkillRecord, live: &Value) -> bool {
        if linked.manifest["route"] == "controller" {
            return controller::matches(self, linked, primary, live);
        }
        let motion = live["stages"][0]["motion"]
            .as_str()
            .is_some_and(|path| !path.trim().is_empty());
        // Only the standing Mirage input was observed checking and notifying
        // this slotless active. The controller slot stays 35 throughout.
        if primary.key() == MIRAGE || linked.key() == BACKSTEP || self.kind == "backstep" {
            return linked.key() == BACKSTEP
                && self.kind == "backstep"
                && self.level == 1
                && linked.action.is_none()
                && standing_notification(primary, live) == Some(self.seq);
        }
        if primary.key() == RING {
            return self.kind == "summon"
                && live["ring"]["circles"].as_array().is_some_and(|rows| {
                    rows.iter().any(|c| {
                        c["source"] == self.skill
                            && c["level"] == self.level
                            && c["notify_seq"] == self.seq
                    })
                });
        }
        matches!(
            self.kind,
            "summon" | "device" | "option" | "attack" | "modifier"
        ) && (motion
            || live["delegated"]["objects"]
                .as_array()
                .is_some_and(|rows| !rows.is_empty()))
    }
}

fn digest(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn independent(s: &SkillRecord) -> Option<&Value> {
    independent_at(s, 0)
}

fn independent_at(s: &SkillRecord, variant: u32) -> Option<&Value> {
    let m = &s.manifest;
    if s.is_legacy() {
        return None;
    }
    let live = match (variant, m["live"].as_array()) {
        (2, Some(rules)) => controller::radar_vp2(s, rules)?,
        (0, Some(rules)) => {
            controller::pierce_normal(s, rules).or_else(|| mirage_standing(s, rules))?
        }
        (0, None) if m.get("followups").is_none()
            && (s.key() != MIRAGE || (s.scenario_count() == 1 && s.controls().tags.len() == 1)) =>
        {
            &m["live"]
        }
        _ => return None,
    };
    let obs = &m["observation"];
    (s.kind == SkillKind::Active
        && !s.is_linked_active()
        && m.get("live_passive").is_none()
        && m["preset"] == "learned"
        && s.learned_level().is_some_and(|level| level > 0)
        && matches!(s.action, Some(1..))
        && matches!(
            (m["route"].as_str(), obs["op"].as_str()),
            (Some("controller"), Some("cast")) | (Some("actor" | "named"), Some("actor"))
        )
        && obs.get("pairs").is_none()
        && live.get("requires").is_none()
        && live["empty"].get("requires").is_none()
        && live["key"] == s.key().to_string()
        && live["action"] == Value::from(s.action)
        && live["level"] == s.level
        && s.controls().selected == 0
        && !s.controls().tags.is_empty()
        && s.controls().primary.is_none()
        && s.controls().demo.is_none())
    .then_some(live)
}

const STAY: &str = "character/demoniclancer/animation/stay.ani";
const BACKSWAY: &str = "character/demoniclancer/animation/backsway.ani";
const COMBAT: &str = "character/demoniclancer/animation/backswaymirage.ani";

fn standing_notification(s: &SkillRecord, live: &Value) -> Option<u64> {
    let redirect = &s.manifest["observation"]["redirect"];
    let notify = redirect["notify_seq"].as_u64()?;
    let stages = live["stages"].as_array()?;
    (s.key() == MIRAGE
        && s.level == 1
        && s.action == Some(35)
        && s.manifest["route"] == "controller"
        && live.get("delegated").is_none()
        && live.get("empty").is_none()
        && stages.len() == 2
        && stages[0]["motion"] == STAY
        && stages[1]["motion"] == BACKSWAY
        && redirect["condition"] == "idle_backstep"
        && redirect["source_action"] == 35
        && redirect["action"] == 27
        && redirect["controller_skill"] == 9
        && redirect["checked_skill"] == 169
        && notify > 0
        && notify < redirect["seq"].as_u64()?)
    .then_some(notify)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Requirement<'a> {
    method: &'a str,
    lead: u32,
    level: u32,
    action: i32,
    motion: &'a str,
    at: f64,
    check_seq: u64,
    entry_seq: u64,
}

#[derive(Deserialize)]
struct Followup<'a> {
    op: &'a str,
    first: &'a str,
    request: u64,
    first_request: u64,
    queued_seq: u64,
    check_seq: u64,
    notify_seq: u64,
    entry_seq: u64,
    playback_seq: u64,
    body_sample_seq: u64,
    idle_seq: u64,
    follow_ms: f64,
    enter_ms: f64,
    idle_ms: f64,
    condition: &'a str,
    motion_slot: u32,
    body_animation: &'a str,
    dx: i32,
    sha256: &'a str,
}

impl Requirement<'_> {
    fn matches(&self, receipt: &Followup<'_>, rule: &Value) -> bool {
        let expected = match self.lead {
            12 => (
                46,
                38,
                "character/demoniclancer/animation/sturm_loop_body.ani",
            ),
            14 => (
                43,
                40,
                "character/demoniclancer/animation/chainlance_finish.ani",
            ),
            _ => return false,
        };
        self.method == "follow"
            && (self.level, self.action, self.motion) == expected
            && rule["key"] == MIRAGE.to_string()
            && rule["level"] == 1
            && rule["action"] == 35
            && rule.get("empty").is_none()
            && rule.get("delegated").is_none()
            && rule["stages"].as_array().is_some_and(|stages| {
                stages.len() == 2
                    && stages[0]["motion"] == self.motion
                    && stages[1]["motion"] == COMBAT
                    && stages[1]["dx"] == receipt.dx
            })
            && receipt.op == "follow"
            && receipt.first == MIRAGE.profession().skill(self.lead).to_string()
            && digest(receipt.sha256)
            && receipt.request > 0
            && receipt.first_request == receipt.request
            && receipt.check_seq == self.check_seq
            && receipt.entry_seq == self.entry_seq
            && receipt.queued_seq > 0
            && receipt.queued_seq < self.check_seq
            && self.check_seq < receipt.notify_seq
            && receipt.notify_seq < self.entry_seq
            && self.entry_seq < receipt.playback_seq
            && receipt.playback_seq < receipt.body_sample_seq
            && receipt.body_sample_seq < receipt.idle_seq
            && receipt.follow_ms == self.at
            && 0. < self.at
            && self.at <= receipt.enter_ms
            && receipt.enter_ms < receipt.idle_ms
            && receipt.condition == "combat_mirage"
            && receipt.motion_slot == 72
            && receipt.body_animation == "Animation/BackSwayMirage.ani"
            && receipt.dx == -140
    }
}

/// A mixed list has one independent input at index zero. Each other entry
/// belongs to its own follow-up receipt and may never supply the linked demo.
fn mirage_standing<'a>(s: &SkillRecord, rules: &'a [Value]) -> Option<&'a Value> {
    let (standing, combat) = rules.split_first()?;
    let followups = s.manifest.get("followups")?.as_array()?;
    let scenes = s.cases["scenarios"].as_array()?;
    let obs = &s.manifest["observation"];
    standing_notification(s, standing)?;
    if !obs["sha256"].as_str().is_some_and(digest)
        || !(1..=2).contains(&combat.len())
        || combat.len() != followups.len()
        || rules.len() != scenes.len()
        || rules.len() != s.controls().tags.len()
        || standing["stages"][1]["dx"] != -161
        || scenes[0]["options"]["variant"] != 0
        || scenes[0]["options"]["level"] != 1
        || scenes[0]["inputs"] != serde_json::json!([[0, "A", true], [39, "A", false]])
    {
        return None;
    }
    let mut previous = 0;
    for (i, (rule, source)) in combat.iter().zip(followups).enumerate() {
        let req = Requirement::deserialize(&rule["requires"]).ok()?;
        let receipt = Followup::deserialize(source).ok()?;
        let scene = &scenes[i + 1];
        if req.lead <= previous
            || !req.matches(&receipt, rule)
            || obs["sha256"] == receipt.sha256
            || followups[..i]
                .iter()
                .any(|prior| prior["sha256"] == receipt.sha256)
            || scene["options"]["variant"] != i + 1
            || scene["options"]["level"] != 1
            || !combat_inputs(scene, req.at)
        {
            return None;
        }
        previous = req.lead;
    }
    Some(standing)
}

// followup.first_update rounds the recorded queue time up to a simulation
// tick. Compare with that tick, not the potentially earlier entry event.
fn combat_inputs(scene: &Value, at: f64) -> bool {
    let submitted = match scene["options"].get("stepMs") {
        None => at,
        Some(step) => {
            let Some(step) = step.as_f64().filter(|&v| v > 0.) else {
                return false;
            };
            at.max((at / step - 1e-10).ceil() * step)
        }
    };
    let times = [0., 39_f64.min(submitted / 2.), submitted, submitted + 39.];
    let keys = ["lead", "lead", "follow", "follow"];
    scene["inputs"].as_array().is_some_and(|inputs| {
        inputs.len() == 4
            && inputs.iter().enumerate().all(|(n, input)| {
                input[0]
                    .as_f64()
                    .is_some_and(|t| (t - times[n]).abs() <= 1e-6)
                    && input[1] == keys[n]
                    && input[2] == (n % 2 == 0)
            })
    })
}
