//! Typed parameters from a single observed cast route. All times are in ms
//! relative to the containing stage or object, rates in client percentages.
use super::dragon::{self, Dragon};
use super::prerequisite::Requires;
use super::ring::Ring;
use super::roar::{self, Roar};
use super::rx::RxVisual;
use super::status::Status;
use super::summon::SummonVisual;
use super::travel::{Axis, valid_path};
use crate::profile::{legacy, profile};
use dnf_catalog::{SkillCatalog, SkillKey, SkillKind, SkillRecord, six_profession_catalog};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::LazyLock};

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct Cast {
    key: Option<String>,
    action: Option<i32>,
    level: Option<u32>,
    pub mp: Option<u32>,
    pub cubes: u32,
    pub hp: u32,
    pub cooldown: Option<f64>,
    pub air: bool,
    pub idle_turn: bool,
    pub(super) stages: Vec<Phase>,
    pub(super) delegated: Option<Delegated>,
    pub(super) rx_visuals: Vec<RxVisual>,
    pub(super) ring: Option<Ring>,
    pub(super) roar: Option<Roar>,
    pub(super) dragon: Option<Dragon>,
    pub(super) slide_exit: Option<super::slide::ExitFlash>,
    pub(super) status: Option<Status>,
    pub(super) requires: Option<Requires>,
    // Decoded separately so a malformed or nested alternate cannot be
    // silently ignored or recursively deserialized.
    #[serde(skip)]
    pub(super) empty: Option<Box<Cast>>,
    #[serde(skip)]
    pub(super) aggressive: Option<Box<Cast>>,
    #[serde(skip)]
    pub(super) measured_aggressive: bool,
}

#[derive(Deserialize)]
pub(super) struct Delegated {
    #[serde(flatten)]
    pub controller: Controller,
    pub(super) notify_seq: u64,
    pub objects: Vec<Object>,
    pub(super) chaser: Option<super::chaser::Chaser>,
    pub(super) hs1: Option<super::hs1::Hs1>,
    #[serde(default)]
    pub(super) summon_visuals: Vec<SummonVisual>,
    #[serde(default)]
    pub(super) rx_visuals: Vec<RxVisual>,
}

#[derive(Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(super) enum Controller {
    Passive {
        passive: u32,
        // Read only from the same profession's preset, never from the route.
        #[serde(skip)]
        level: u32,
    },
    Active {
        active: u32,
        controller_seq: u64,
    },
}

#[derive(Deserialize, Default, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Gate {
    #[default]
    Always,
    Hit,
    Miss,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Phase {
    pub motion: String,
    pub rate: Option<f64>,
    pub ms: Option<f64>,
    pub frame: usize,
    pub scale: Option<f64>,
    pub turn: bool,
    pub travel: Vec<(f64, [f64; 3])>,
    pub axis: Option<Axis>,
    pub dx: f64,
    pub dy: f64,
    pub z: Option<f64>,
    pub arc: f64,
    pub hold: Option<[f64; 2]>,
    pub when: Gate,
    pub hit_handoff: bool,
    pub attacks: Vec<Attack>,
    pub fx: Vec<Layer>,
    pub objects: Vec<Object>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Attack {
    pub at: f64,
    /// A unique actor ANI marker. The active region comes from its frame boxes.
    pub at_marker: Option<String>,
    pub end: Option<f64>,
    pub slot: String,
    pub object_slot: Option<usize>,
    #[serde(rename = "box")]
    pub area: Option<[f64; 6]>,
    pub windows: Vec<(f64, Vec<[f64; 6]>)>,
    pub pulses: Option<u32>,
    pub interval: Option<f64>,
    pub pause: f64,
    pub stagger: Option<f64>,
    pub single: bool,
    pub grab: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct Layer {
    #[serde(skip)]
    pub repeat_clip: bool,
    pub at: f64,
    /// A unique [OFFSET] on the owning actor ANI. Child effects use
    /// their registered object's local clock instead.
    pub at_marker: Option<String>,
    pub motion: String,
    pub rate: Option<f64>,
    pub ms: Option<f64>,
    pub pos: [f64; 3],
    pub depth: Option<i32>,
    pub scale: Option<f64>,
    pub reverse: bool,
    pub follow: bool,
    pub on_hit: bool,
    pub target: bool,
    pub hit_index: Option<usize>,
    pub angle: Option<f64>,
    pub replaces_draw: Option<super::spiral::DrawRule>,
}

#[derive(Deserialize)]
pub(super) struct Object {
    pub id: u32,
    /// ACT override for an initial hold in the object's base ANI.
    pub first_delay: Option<f64>,
    #[serde(default)]
    pub velocity: [f64; 3],
    #[serde(default)]
    pub path: Vec<(f64, [f64; 3])>,
    pub motion_end: Option<f64>,
    #[serde(default)]
    pub hit_end: bool,
    #[serde(default)]
    pub exclude_hit: bool,
    #[serde(default)]
    pub fx: Vec<Layer>,
    #[serde(default)]
    pub attacks: Vec<Attack>,
    #[serde(flatten)]
    pub layer: Layer,
}

fn positive(n: Option<f64>) -> bool {
    n.is_none_or(|v| v > 0. && v.is_finite())
}

fn valid_attacks(attacks: &[Attack]) -> bool {
    attacks.windows(2).all(|a| a[0].at <= a[1].at)
        && attacks.iter().all(|a| {
            a.at >= 0.
                && a.at_marker.as_ref().is_none_or(|name| {
                    !name.trim().is_empty()
                        && a.at == 0.
                        && a.end.is_none()
                        && a.area.is_none()
                        && a.windows.is_empty()
                        && a.pulses.is_none()
                        && a.interval.is_none()
                })
                && a.end.is_none_or(|end| end > a.at)
                && a.pause >= 0.
                && a.pulses != Some(0)
                && (a.pulses.unwrap_or(1) == 1 || a.interval.is_some_and(|v| v > 0.))
                && (a.area.is_none() || a.windows.is_empty())
                && a.windows.iter().all(|(at, _)| *at >= 0.)
                && a.windows.windows(2).all(|w| w[0].0 <= w[1].0)
        })
}

impl Layer {
    fn valid(&self) -> bool {
        self.at >= 0.
            && self.at_marker.as_ref().is_none_or(|name| {
                !name.trim().is_empty() && self.at == 0. && !self.on_hit && self.hit_index.is_none()
            })
            && (!self.target || self.on_hit)
            && positive(self.ms)
            && positive(self.rate)
            && positive(self.scale)
    }
    fn valid_fx(&self) -> bool {
        self.valid() && !self.motion.trim().is_empty()
    }
}

impl Object {
    fn valid(&self) -> bool {
        self.layer.valid()
            && self.first_delay.is_none_or(|ms| ms.is_finite() && ms >= 0.)
            && self.layer.hit_index.is_none()
            && self.layer.angle.is_none()
            && self.layer.replaces_draw.is_none()
            && self
                .fx
                .iter()
                .all(|fx| fx.hit_index.is_none() && fx.angle.is_none() && fx.at_marker.is_none())
            && self.valid_path()
            && self.motion_end.is_none_or(|at| at >= 0.)
            && (!self.exclude_hit || self.layer.on_hit)
            && (!self.layer.motion.trim().is_empty() || self.layer.ms.is_some())
            && valid_attacks(&self.attacks)
            && self.attacks.iter().all(|a| a.at_marker.is_none())
            && self.fx.iter().all(Layer::valid_fx)
    }

    fn valid_delegated(&self) -> bool {
        let Some(life) = self.layer.ms else {
            return false;
        };
        self.valid()
            && self.id != 0
            && self.layer.at_marker.is_none()
            && self.fx.iter().all(|fx| fx.replaces_draw.is_none())
            && !self.layer.on_hit
            && self.layer.rate.is_some()
            && self.layer.motion.ends_with(".ani")
            && self.motion_end.is_none_or(|end| end <= life)
    }

    pub(super) fn valid_path(&self) -> bool {
        valid_path(&self.path, self.layer.ms)
    }
}

impl Cast {
    pub(super) fn decode(s: &SkillRecord, variant: u32) -> Result<Self, &'static str> {
        Self::decode_in(s, variant, six_profession_catalog())
    }

    pub(super) fn decode_in(
        s: &SkillRecord,
        variant: u32,
        catalog: &SkillCatalog,
    ) -> Result<Self, &'static str> {
        let mut cast = Self::decode_routes(s, variant, catalog)?;
        if (s.key().job, s.key().branch) == (1, 1) {
            super::nenmaster::normalize(s.skill, &mut cast)?;
        }
        if (s.key().job, s.key().branch) == (1, 3) {
            super::brawler::normalize(s.skill, &mut cast)?;
        }
        if (s.key().job, s.key().branch) == (1, 4) {
            super::grappler::normalize(s.skill, &mut cast)?;
        }
        if (s.key().job, s.key().branch) == (2, 1) {
            super::ranger::normalize(s.skill, &mut cast)?;
        }
        if (s.key().job, s.key().branch) == (2, 2) {
            super::launcher::normalize(s.skill, &mut cast)?;
        }
        if matches!((s.key().job,s.key().branch,s.skill),(3,1|2|4|5,18)){
            super::elementalist::pluto(&mut cast)?;
        }
        cast.validate_prerequisite(s, catalog)?;
        Ok(cast)
    }

    pub(super) fn decode_routes(
        s: &SkillRecord,
        variant: u32,
        catalog: &SkillCatalog,
    ) -> Result<Self, &'static str> {
        let p = s.key().profession();
        if legacy(p) || profile(p).is_none() || s.is_legacy() {
            return Err("profession");
        }
        if s.kind != SkillKind::Active {
            return Err("passive");
        }
        // An observation is never a cast, even when the source index has
        // a positive action slot or a prerequisite tries to use it as a lead.
        if s.has_linked_observation() || s.manifest["route"] == "no-cast-route" {
            return Err("unverified");
        }
        if s.level == 0 || s.level > s.maximum {
            return Err("level");
        }
        if !matches!(s.action, Some(1..)) {
            return Err("missingAction");
        }
        if variant as usize >= s.controls().tags.len() {
            return Err("variant");
        }
        let live = &s.manifest["live"];
        let row = if let Some(variants) = live.as_array() {
            variants.get(variant as usize).ok_or("variant")?
        } else if variant == s.controls().selected {
            live
        } else {
            return Err("variant");
        };
        if row.is_null() {
            return Err("unverified");
        }
        if let Some(other) = row.get("aggressive") {
            // This is an alternate set of phases for the same skill/VP.
            // It cannot change its cost, prerequisites or dispatch another skill.
            if (s.job, s.branch) != (14, 5)
                || !super::infighter::passive::aggressive(s.skill)
                || row.get("empty").is_some()
                || row.get("delegated").is_some()
                || row.get("requires").is_some()
                || other.as_object().is_none_or(|obj| {
                    obj.iter().any(|(k, v)| match k.as_str() {
                        "key" | "action" | "level" | "stages" => false,
                        "mp" | "hp" | "cubes" | "cooldown" => row.get(k) != Some(v),
                        _ => true,
                    })
                })
            {
                return Err("invalidRule");
            }
            let mut cast = Self::decode_row(s, row, catalog, true)?;
            let mut alt = Self::decode_row(s, other, catalog, true)?;
            alt.mp = cast.mp;
            alt.hp = cast.hp;
            alt.cubes = cast.cubes;
            alt.cooldown = cast.cooldown;
            alt.measured_aggressive = true;
            cast.aggressive = Some(Box::new(alt));
            return Ok(cast);
        }
        let Some(empty) = row.get("empty") else {
            return Self::decode_row(s, row, catalog, false);
        };
        if !empty.is_object() || empty.get("empty").is_some() {
            return Err("invalidRule");
        }
        let mut cast = Self::decode_row(s, row, catalog, true)?;
        cast.empty = Some(Box::new(Self::decode_row(s, empty, catalog, true)?));
        Ok(cast)
    }

    fn decode_row(
        s: &SkillRecord,
        row: &serde_json::Value,
        catalog: &SkillCatalog,
        paired: bool,
    ) -> Result<Self, &'static str> {
        let mut cast = Self::deserialize(row).map_err(|_| "invalidRule")?;
        if row.get("requires").is_some() && cast.requires.is_none() {
            return Err("invalidRule");
        }
        if (paired
            || cast.slide_exit.is_some()
            || cast.delegated.is_some()
            || cast.requires.is_some()
            || cast.ring.is_some()
            || cast.status.is_some()
            || !cast.rx_visuals.is_empty())
            && (cast.key.is_none() || cast.action.is_none() || cast.level.is_none())
        {
            return Err("identity");
        }
        if cast
            .key
            .as_ref()
            .is_some_and(|key| key != &s.key().to_string())
            || cast.action.is_some_and(|a| Some(a) != s.action)
            || cast.level.is_some_and(|l| l != s.level)
        {
            return Err("identity");
        }
        if cast.cooldown.is_some_and(|v| v < 0.) {
            return Err("invalidRule");
        }
        if row.get("slide_exit").is_some()
            && !cast
                .slide_exit
                .as_ref()
                .is_some_and(|fx| row == &s.manifest["live"] && fx.valid(&cast, s, catalog))
        {
            return Err("invalidSlideExit");
        }
        if !cast.valid_rx_route(s, row, paired) {
            return Err("invalidSummon");
        }
        // These residents were present before the input. Both need the
        // separately measured room branches and the original skill costs.
        let resident = || {
            paired
                && !cast.air
                && !cast.idle_turn
                && cast.hp == 0
                && cast.cubes == 0
                && cast.mp.is_none()
                && cast.cooldown.is_none()
                && row["stages"].as_array().is_some_and(Vec::is_empty)
                && ["requires", "delegated", "ring", "status", "rx_visuals"]
                    .iter()
                    .all(|key| row.get(*key).is_none())
        };
        if s.key() == dragon::KEY || row.get("dragon").is_some() {
            let dragon = cast.dragon.as_ref().ok_or("invalidDragon")?;
            if !resident()
                || row.get("roar").is_some()
                || !dragon.valid(s, catalog, row.get("empty").is_none())
            {
                return Err("invalidDragon");
            }
            return Ok(cast);
        }
        if s.key() == roar::KEY || row.get("roar").is_some() {
            let roar = cast.roar.as_ref().ok_or("invalidRoar")?;
            if !resident() || !roar.valid(s, catalog, row.get("empty").is_none()) {
                return Err("invalidRoar");
            }
            return Ok(cast);
        }
        if Status::supports(s.key()) || row.get("status").is_some() {
            let status = cast.status.as_ref().ok_or("invalidStatus")?;
            if paired
                || cast.air
                || cast.idle_turn
                || cast.hp != 0
                || !row["stages"].as_array().is_some_and(Vec::is_empty)
                || ["requires", "delegated", "ring", "rx_visuals"]
                    .iter()
                    .any(|key| row.get(*key).is_some())
                || !status.valid(s, catalog)
            {
                return Err("invalidStatus");
            }
            return Ok(cast);
        }
        if s.key() == SkillKey::new(3, 2, 310) || row.get("ring").is_some() {
            let ring = cast.ring.as_ref().ok_or("invalidRing")?;
            if paired
                || cast.air
                || cast.idle_turn
                || cast.requires.is_some()
                || row.get("delegated").is_some()
                || !row["stages"].as_array().is_some_and(Vec::is_empty)
                || !ring.valid(s, catalog)
            {
                return Err("invalidRing");
            }
            return Ok(cast);
        }
        if super::chaser::supports(s.key()) || row["delegated"].get("chaser").is_some() {
            let device = cast.delegated.as_ref().ok_or("invalidChaser")?;
            if paired
                || cast.air
                || cast.hp != 0
                || cast.requires.is_some()
                || !device.valid_chaser(s, catalog)
            {
                return Err("invalidChaser");
            }
        }
        let hs1_key = s.key() == super::hs1::KEY;
        if hs1_key != row["delegated"].get("hs1").is_some()
            || (hs1_key
                && (cast.delegated.is_none()
                    || cast.air
                    || cast.requires.is_some()
                    || cast.idle_turn
                    || cast.slide_exit.is_some()))
        {
            return Err("invalidHs1");
        }
        if let Some(d) = &mut cast.delegated {
            if !row["stages"].as_array().is_some_and(Vec::is_empty)
                || cast.idle_turn
                || d.notify_seq == 0
                || d.objects.is_empty()
                || !d.objects.iter().all(Object::valid_delegated)
                || !d.objects.iter().any(|o| o.motion_end != Some(0.))
                || !row["delegated"]["objects"]
                    .as_array()
                    .is_some_and(|objects| objects.iter().all(|o| o["at"].is_number()))
            {
                return Err("invalidRule");
            }
            match &mut d.controller {
                Controller::Passive { passive, level } => {
                    let record = catalog
                        .find(s.key().profession().skill(*passive))
                        .filter(|a| {
                            a.kind == SkillKind::Passive && !a.is_legacy() && a.skill != s.skill
                        })
                        .ok_or("passive")?;
                    *level = record
                        .learned_level()
                        .filter(|level| (1..=record.maximum).contains(level))
                        .ok_or("preset")?;
                }
                Controller::Active {
                    active,
                    controller_seq,
                } => {
                    if *active != s.skill || *controller_seq == 0 {
                        return Err("invalidRule");
                    }
                }
            }
            if hs1_key
                && !d.hs1.as_ref().is_some_and(|track| {
                    track.valid(s, d, catalog, paired && row.get("empty").is_none())
                })
            {
                return Err("invalidHs1");
            }
            if !d.valid_visuals(s, paired || cast.air || cast.requires.is_some()) {
                return Err("invalidSummon");
            }
            return Ok(cast);
        }
        if cast.stages.is_empty() || cast.stages.iter().any(|a| a.motion.trim().is_empty()) {
            return Err("missingMotion");
        }
        if cast.stages[0].when != Gate::Always {
            return Err("invalidRule");
        }
        for (index, a) in cast.stages.iter().enumerate() {
            if !super::spiral::valid(s.key(), a) {
                return Err("invalidDrawRule");
            }
            if !super::spear::valid(s.key(), a, cast.stages.len()) {
                return Err("invalidHitLayer");
            }
            // The final position sample of these attempts belongs to the
            // next, contact-dependent stage. A body hit must own the jump.
            if a.hit_handoff
                && (index != 0
                    || a.attacks.is_empty()
                    || !a.objects.is_empty()
                    || a.travel.len() < 3
                    || !cast
                        .stages
                        .get(index + 1)
                        .is_some_and(|next| next.when == Gate::Hit))
            {
                return Err("invalidRule");
            }
            if !positive(a.rate)
                || !positive(a.scale)
                || !positive(a.ms)
                || !a.valid_travel()
                || a.hold.is_some_and(|[at, ms]| at < 0. || ms <= 0.)
                || !valid_attacks(&a.attacks)
                || !a.fx.iter().all(Layer::valid_fx)
                || !a.objects.iter().all(Object::valid)
            {
                return Err("invalidRule");
            }
        }
        Ok(cast)
    }
}

// The immutable catalog is shared by all sessions. Never cache world state,
// media resolution, target identity or a chosen branch here.
type Routes = BTreeMap<(SkillKey, u32), Result<Cast, &'static str>>;
pub(super) fn rule(s: &SkillRecord, variant: u32) -> Result<&'static Cast, &'static str> {
    static ROUTES: LazyLock<Routes> = LazyLock::new(|| {
        let mut routes = Routes::new();
        for s in six_profession_catalog().skills().filter(|s| !s.is_legacy()) {
            for v in 0..s.controls().tags.len().max(1) as u32 {
                routes.insert((s.key(), v), Cast::decode(s, v));
            }
        }
        routes
    });
    ROUTES
        .get(&(s.key(), variant))
        .ok_or("variant")?
        .as_ref()
        .map_err(|e| *e)
}

/// An observation refers to exactly one verified active in this preset.
/// The catalog validates the original slot, digest and copied scenario.
pub(super) fn observed_primary<'a>(
    s: &SkillRecord,
    catalog: &'a SkillCatalog,
) -> Option<&'a SkillRecord> {
    let linked = s.has_linked_observation();
    let evidence = if linked {
        &s.manifest["live_linked"]
    } else if s.kind == SkillKind::Passive && s.manifest.get("live_linked").is_none() {
        &s.manifest["live_passive"]
    } else {
        return None;
    };
    let id = u32::try_from(evidence["primary"].as_u64()?).ok()?;
    let c = s.controls();
    if s.is_legacy()
        || s.level == 0
        || s.level > s.maximum
        || s.learned_level() != Some(s.level)
        || evidence["skill"] != s.skill
        || evidence["level"] != s.level
        || evidence["kind"].as_str()?.trim().is_empty()
        || evidence["seq"].as_u64()? == 0
        || c.selected != 0
        || c.primary != Some(id)
        || (!linked
            && (c.tags.len() != 1 || c.demo.as_deref() != Some(&[id]) || s.scenario_count() != 1))
    {
        return None;
    }
    let key = s.key().profession().skill(id);
    let active = catalog.find(key)?;
    if active.key() != key
        || active.kind != SkillKind::Active
        || active.is_legacy()
        || active.is_linked_active()
        || id == s.skill
    {
        return None;
    }
    if linked {
        s.check_linked_primary(active).ok()?;
    }
    Some(active)
}
