//! A second input can consume only the recorded lead in this room. The
//! ordinary skill plan retains all resource, cooldown and media checks.
use super::schema::Cast;
use dnf_catalog::{SkillCatalog, SkillRecord};
use dnf_sim::{
    rule::{Plan, Request},
    world::World,
};
use serde::Deserialize;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Method {
    Follow,
    Consecutive,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Requires {
    method: Method,
    lead: u32,
    action: i32,
    level: u32,
    at: f64,
    motion: Option<String>,
    check_seq: u64,
    entry_seq: u64,
    #[serde(skip)]
    variant: u32,
    #[serde(skip)]
    ring: bool,
}

impl Cast {
    pub(super) fn validate_prerequisite(
        &mut self,
        skill: &SkillRecord,
        catalog: &SkillCatalog,
    ) -> Result<(), &'static str> {
        // An alternate recording cannot remove or exchange the lead.
        if let Some(empty) = self.empty.as_deref() {
            let identity = |r: &Requires| (r.lead, r.method);
            if self.requires.as_ref().map(identity) != empty.requires.as_ref().map(identity) {
                return Err("invalidPrerequisite");
            }
        }
        let Some(req) = &mut self.requires else {
            return Ok(());
        };
        if req.method == Method::Follow && Some(req.action) == skill.action {
            return Err("invalidPrerequisite");
        }
        let lead = catalog
            .find(skill.key().profession().skill(req.lead))
            .filter(|lead| lead.skill != skill.skill)
            .ok_or("invalidPrerequisite")?;
        // Decode just this lead's selected shape. Never re-enter the shared
        // route cache while it is being built, or follow a chain recursively.
        let source = Self::decode_routes(lead, lead.controls().selected, catalog)?;
        if source.requires.is_some() || source.empty.as_ref().is_some_and(|r| r.requires.is_some())
        {
            return Err("invalidPrerequisite");
        }
        if source.ring.is_some() {
            if self.empty.is_some()
                || self.delegated.is_some()
                || self.stages.is_empty()
                || self.air
                || !req.matches_ring_pair(skill)
            {
                return Err("invalidPrerequisite");
            }
            req.ring = true;
        }
        req.bind(lead, &source, self.delegated.is_some())?;
        if let Some(empty) = self.empty.as_deref_mut()
            && let Some(req) = &mut empty.requires
        {
            req.bind(
                lead,
                source.empty.as_deref().unwrap_or(&source),
                empty.delegated.is_some(),
            )?;
        }
        Ok(())
    }
}

impl Requires {
    // The ring has no actor motion to match. Bind the two consecutive
    // requests to this route's recorded check and entry instead.
    fn matches_ring_pair(&self, skill: &SkillRecord) -> bool {
        if !matches!(
            (
                skill.job,
                skill.branch,
                skill.skill,
                skill.action,
                skill.level
            ),
            (3, 2, 85, Some(184), 21) | (3, 2, 393, Some(169), 11)
        ) || self.method != Method::Consecutive
            || self.lead != 310
        {
            return false;
        }
        let Some(pairs) = skill.manifest["observation"]["pairs"].as_array() else {
            return false;
        };
        pairs.iter().any(|pair| {
            let seq = [
                "first_notify_seq",
                "first_position_seq",
                "last_position_seq",
                "first_cutoff_seq",
                "queued_seq",
                "check_seq",
                "notify_seq",
                "entry_seq",
                "idle_seq",
            ]
            .map(|name| pair[name].as_u64().unwrap_or(0));
            pair["first_kind"] == "ring"
                && pair["first"] == "3:2:310"
                && pair["op"] == "consecutive"
                && pair["request"]
                    .as_u64()
                    .is_some_and(|r| r > 1 && pair["first_request"] == r - 1)
                && pair["follow_ms"].as_f64() == Some(self.at)
                && pair["check_seq"] == self.check_seq
                && pair["entry_seq"] == self.entry_seq
                && seq[0] > 0
                && seq.is_sorted_by(|a, b| a < b)
        })
    }

    fn bind(
        &mut self,
        lead: &SkillRecord,
        source: &Cast,
        autonomous: bool,
    ) -> Result<(), &'static str> {
        if source.delegated.is_some()
            || lead.action != Some(self.action)
            || lead.learned_level() != Some(self.level)
            || !self.at.is_finite()
            || self.at <= 0.
            || self.check_seq == 0
            || self.entry_seq <= self.check_seq
        {
            return Err("invalidPrerequisite");
        }
        match (&self.method, &self.motion) {
            (Method::Follow, Some(motion))
                if !autonomous && source.stages.iter().any(|stage| stage.motion == *motion) => {}
            (Method::Consecutive, None) => {}
            _ => return Err("invalidPrerequisite"),
        }
        self.variant = lead.controls().selected;
        Ok(())
    }

    pub(super) fn check(&self, w: &World, next: Request) -> Result<(), &'static str> {
        let expected = next.key.profession().skill(self.lead);
        let matches = |r: Request| {
            r.key == expected
                && r.level == self.level
                && r.variant == self.variant
                && !r.linked
                && !r.finish
        };
        match self.method {
            Method::Follow => {
                let t = w
                    .active()
                    .filter(|t| matches(t.request()))
                    .ok_or("missingLead")?;
                if self.motion.as_deref() != Some(t.stage.motion.as_str()) {
                    return Err("leadMotion");
                }
            }
            Method::Consecutive => {
                let Some((prior, start, Some(end))) = w.last_cast() else {
                    return Err("missingLead");
                };
                let completion = if self.ring { "autonomous" } else { "complete" };
                if end != completion || w.active().is_some() || !matches(prior) {
                    return Err("missingLead");
                }
                if w.time() - start > self.at + w.base_step() {
                    return Err("leadExpired");
                }
                if self.ring {
                    // Autonomous End is immediate. All fifteen landing objects
                    // must belong to one cast, even after the HUD drains events.
                    let objects = w
                        .objects()
                        .iter()
                        .map(|o| &o.track)
                        .filter(|t| t.start >= start && matches(t.request()));
                    // Include preparation objects when identifying the latest
                    // cast, but never count one of them as a landing.
                    let Some(cast) = objects.clone().map(|t| t.origin.cast).max() else {
                        return Err("missingLead");
                    };
                    if objects
                        .filter(|t| t.origin.cast == cast && t.stage.summon)
                        .count()
                        != 15
                    {
                        return Err("missingLead");
                    }
                }
            }
        }
        Ok(())
    }

    pub(super) fn apply(&self, plan: &mut Plan) {
        if self.method == Method::Follow {
            plan.interrupt = true;
            plan.cancel_reason = "follow";
            plan.keep_facing = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dnf_catalog::{SkillKey, six_profession_catalog};
    use serde_json::json;

    #[test]
    fn ring_requires_the_supported_actor_route_and_adjacent_requests() {
        let catalog = six_profession_catalog();
        let Some(lead) = catalog.find(SkillKey::new(3, 2, 310)) else {
            return;
        };
        if !lead.manifest["live"]["ring"].is_object() {
            return;
        }
        for id in [85, 393] {
            let mut s = catalog.find(SkillKey::new(3, 2, id)).unwrap().clone();
            s.registration.as_mut().unwrap().controls = Some(lead.controls().clone());
            s.manifest = json!({
                "live":{"key":s.key().to_string(), "level":s.level, "action":s.action,
                    "stages":[{"motion":"test.ani","ms":10}],
                    "requires":{"method":"consecutive","lead":310,"action":113,"level":1,
                        "at":3584,"check_seq":7,"entry_seq":9}},
                "observation":{"pairs":[{"op":"consecutive","first":"3:2:310","first_kind":"ring",
                    "first_request":2,"request":3,"first_notify_seq":1,"first_position_seq":2,
                    "last_position_seq":3,"first_cutoff_seq":4,"queued_seq":6,"check_seq":7,
                    "notify_seq":8,"entry_seq":9,"idle_seq":10,"follow_ms":3584}]}
            });
            let decode = |s: &SkillRecord| Cast::decode_in(s, 0, catalog);
            assert!(decode(&s).unwrap().requires.unwrap().ring);
            for (field, value) in [
                ("request", json!(4)),
                ("first_kind", json!("actor")),
                ("last_position_seq", json!(4)),
                ("check_seq", json!(6)),
                ("entry_seq", json!(8)),
                ("follow_ms", json!(3585)),
            ] {
                let mut bad = s.clone();
                bad.manifest["observation"]["pairs"][0][field] = value;
                assert!(decode(&bad).is_err(), "{field}");
            }
            for (field, value) in [
                ("method", json!("follow")),
                ("motion", json!("test.ani")),
                ("action", json!(114)),
                ("level", json!(2)),
            ] {
                let mut bad = s.clone();
                bad.manifest["live"]["requires"][field] = value;
                assert!(decode(&bad).is_err(), "{field}");
            }
            s.skill = 315;
            s.manifest["live"]["key"] = json!("3:2:315");
            assert!(decode(&s).is_err());
        }
    }
}
