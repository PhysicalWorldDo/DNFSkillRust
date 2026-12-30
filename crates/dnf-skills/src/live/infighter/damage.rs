//! CN AT Priest 14:5. ATK slots determine which part actually connected.
//! The owner's SKL group supplies the percentage and the multi-hit divisor.
//! A hit-summary callback alone never grants an extra damage event.
use super::{ATTACK, Command, Plan, Stage, Strike, Track, World, ardere, combination, passive};
use crate::common::{damage, group};
use crate::profile::{learned, record};
use dnf_catalog::six_profession_catalog;
use dnf_sim::{damage::DamageInput, rule::Request};
use serde_json::Value;

const OBJECT_ATTACK: &str = "passiveobject/character/priest/attackinfo/";

// The same damage key may use different passive objects after release.
// Match both the list ID and its own ATK. The parent can be idle or have
// changed skill by impact, so the current gauge cannot identify the object.
fn object_attack(skill: u32, vp: u32, id: u32) -> Option<(&'static str, &'static str)> {
    Some(match (skill, vp, id) {
        (286, 0, 109128448) => ("onetwoattack1.atk", "attack1"),
        (286, 0, 109128447) => ("onetwoattack2.atk", "attack2"),
        (305, 0 | 1, 109128437) => ("atgiganticcannon.atk", "attack"),
        (305, 2, 109128437) => ("atgiganticcannonvp2.atk", "attack"),
        (305, 0 | 1, 109135259) => ("atgiganticcannonaggressive.atk", "attack"),
        (305, 2, 109135259) => ("atgiganticcannonvp2aggressive.atk", "attack"),
        (312, 2, 109137636) => ("fatalimpactvp2.atk", "attack3"),
        (312, 2, 109137637) => ("fatalimpactvp2_agg.atk", "attack3"),
        (313, 0, ardere::NORMAL) => ("arderevehemensmultihit.atk", "attack1"),
        (313, 0, ardere::RELEASED) => ("arderevehemensaggressivemultihit.atk", "AggressiveAttack2"),
        (315, 0, 109128449) => ("acceldrive.atk", "attack"),
        (316, 0, 109137540) => ("pugnusvoluntatis_1.atk", "attack1"),
        (316, 0, 109137634) => ("pugnusvoluntatis_2.atk", "attack2"),
        (316, 0, 109137635) => ("pugnusvoluntatis_3.atk", "attack3"),
        _ => return None,
    })
}

fn bind_object(skill: u32, vp: u32, id: u32, strike: &mut Strike) {
    strike.key.clear();
    if let Some((slot, key)) = object_attack(skill, vp, id)
        && strike.slot.strip_prefix(OBJECT_ATTACK) == Some(slot)
    {
        strike.key.push_str(key);
        if skill == 286 {
            // ADD HIT SHARE OBJECT binds a wave to its own punch only.
            strike.shared_hit_group = Some(id);
            strike.pause = None;
            strike.sound = Some(String::new());
        }
        if skill == 305 {
            // The shockwave's own first hit holds frame 1 for its ATK
            // pause. It does not stop the actor or the Mass Pistol light.
            strike.pause = None;
        }
    }
}

fn intension(w: &World, r: Request) -> Option<&'static Value> {
    let index = w.actor().intensions.get(&r.key.id)?.checked_sub(1)?;
    record(r.key).manifest["intensions"].get(index as usize)
}

// Hollow Back VP2 and Storm Fist VP1 use the ordinary damage table. A
// missing key in an existing VP group, though, is a removed attack. Both
// the weight and the number of deferred writes use this same selection.
fn selected(w: &World, r: Request) -> Option<(&'static Value, Request)> {
    let skill = six_profession_catalog().find(r.key)?;
    let m = &skill.manifest;
    if !(1..=skill.maximum).contains(&r.level) || m["live"].get(r.variant as usize).is_none() {
        return None;
    }
    let group = group::select(w, skill, r.variant).or_else(|| group::select(w, skill, 0))?;
    let variant = group["selector"].as_u64()? as u32;
    Some((group, Request { variant, ..r }))
}

pub(crate) fn resolve(
    w: &World,
    r: Request,
    key: &str,
    object: Option<u32>,
) -> Option<DamageInput> {
    // Object-only strikes must come from the corresponding object, including
    // after the player has selected a different skill. Direct writes have no
    // contact track. Hurricane Roll schedules those under the wind's origin.
    if let Some(id) = object {
        let (_, expected) = object_attack(r.key.id, r.variant, id)?;
        if key != expected {
            return None;
        }
    } else if matches!((r.key.id, r.variant), (312, 2) | (305 | 315 | 316, _))
        || (r.key.id == 313 && matches!(key, "attack1" | "AggressiveAttack2"))
    {
        return None;
    }
    Some(damage::percent(part(w, r, key)?, false))
}

struct Coefficient {
    percent: f32,
    count: u32,
    breakthrough: f32,
}

fn coefficient(w: &World, r: Request, key: &str) -> Option<Coefficient> {
    let (group, selected) = selected(w, r)?;
    let m = &record(r.key).manifest;
    let (share, count) = if (r.key.id, r.linked, key) == (300, true, "massPistol") {
        // The automatic punch applies the full skill once. Its ordinary
        // opening and finish are replaced by one shockwave, with no extra
        // contribution from its alternative aggressive group.
        (combination::pistol_rate(r), 1)
    } else {
        let weight = group["weights"][key].as_f64()?;
        let (count, _) = group::multi(w, selected, key);
        (weight / f64::from(count), count)
    };
    Some(Coefficient {
        percent: damage::grown(m, r.level, false) * share as f32,
        count,
        breakthrough: match intension(w, r) {
            Some(row) => damage::factor(row[0].as_f64()?),
            None => 1.,
        },
    })
}

/// Skill-window attack percent per hit and hit count for a named damage
/// component. The 7142 tooltip rounds after growth, division, breakthrough
/// and the modifiers granted by other equipped VPs.
/// It excludes actor buffs, target mitigation and the separate linked strike.
pub fn panel_attack(w: &World, r: Request, key: &str) -> Option<(i64, u32)> {
    if (r.key.job, r.key.branch) != (14, 5)
        || r.key.profession() != w.selection().key.profession()
        || r.linked
    {
        return None;
    }
    let c = coefficient(w, r, key)?;
    let scaled = apply_equipped_vps(w, r, c.percent * c.breakthrough)?;
    Some((scaled.round() as i64, c.count))
}

fn part(w: &World, r: Request, key: &str) -> Option<f32> {
    let c = coefficient(w, r, key)?;
    // [use basic attack all] trains all three punches. As with Uppercut,
    // this happens in combat only, leaving the skill-window values intact.
    let trained = if record(r.key).manifest["useBasicAttackAll"] == true {
        c.percent * damage::training(w, key) / 1000.
    } else {
        c.percent
    };
    let scaled = trained * passive::modifiers(w).skill_factor as f32 * c.breakthrough;
    apply_equipped_vps(w, r, scaled)
}

fn apply_equipped_vps(w: &World, r: Request, mut scaled: f32) -> Option<f32> {
    // [skill data up] targets an equipped VP's related skill, whether
    // buffered or cast independently. Leave the added straight untouched.
    for (&id, &variant) in &w.actor().variants {
        if variant == 0 || id == r.key.id || learned(w, id) == 0 {
            continue;
        }
        let owner = record(r.key.profession().skill(id));
        if let Some(rows) = owner.manifest["linkedDamage"].as_array() {
            for row in rows {
                if row[0] == variant && row[1] == r.key.id {
                    scaled *= damage::factor(row[2].as_f64()?);
                }
            }
        }
    }
    Some(scaled)
}

pub(super) fn bind(w: &World, plan: &mut Plan) {
    if !plan.free
        && let Some(row) = intension(w, plan.request)
    {
        plan.cost.cooldown *= (1000. + row[1].as_f64().unwrap_or(0.)) / 1000.;
    }
    for stage in &mut plan.stages {
        bind_stage(w, plan.request, None, stage);
    }
}

pub(super) fn bind_stage(w: &World, r: Request, object: Option<u32>, stage: &mut Stage) {
    if r.key.id == 313
        && let Some(strike) = &mut stage.strike
    {
        bind_strike(w, r, object, strike);
    }
    for (_, cue) in &mut stage.cues {
        match cue {
            Command::Spawn(child) => bind_stage(w, r, Some(child.id), &mut child.stage),
            Command::Install(strike) => bind_strike(w, r, object, strike),
            _ => {}
        }
    }
}

fn bind_strike(w: &World, r: Request, object: Option<u32>, strike: &mut Strike) {
    if let Some(id) = object {
        bind_object(r.key.id, r.variant, id, strike);
        return;
    }
    let Some(name) = strike.slot.strip_prefix(ATTACK) else {
        return;
    };
    let key = match (r.key.id, r.variant, name) {
        (305, _, "giganticcannondash.atk") => {
            // The dash has [weapon damage apply] 0 and no hit wav. Its
            // successful contact opens the shockwave's own collision.
            strike.sound = Some(String::new());
            return;
        }
        (286, 0, "onetwoattack1.atk" | "onetwoattack2.atk") => {
            // AIR192 recovers in 420 ms. BAG191 and FAR196 add the
            // body's original 30 and 50 ms pauses to the same clock.
            strike.pause = None;
            if name == "onetwoattack1.atk" {
                strike.shared_hit_group = Some(109128448);
                "attack1"
            } else {
                strike.shared_hit_group = Some(109128447);
                "attack2"
            }
        }
        (292, 0, "atgorgeouscombinationattack1.atk")
        | (295, 0, "sideknuckleattack1.atk")
        | (300, 0, "masspistol.atk")
        | (301, 0, "blowshotattack1.atk")
        | (302, 0 | 1, "hurricanerollstartattack.atk")
        | (303, _, "hollowbackdash.atk")
        | (304, _, "heavenlycombinationattack1.atk")
        | (307, 0, "imperiumrageattack1.atk")
        | (309, 0, "violentcrushattack1.atk")
        | (311, 0 | 2, "brutalcombinationattack1.atk" | "brutalcombinationattack1aggressive.atk") => {
            "attack1"
        }
        (312, 0 | 1, "fatalimpactattack1.atk" | "fatalimpactattack1aggressive.atk") => "attack1",
        (309, 2, "violentcrushattack2.atk") if w.flag("infighterAggressive") => "aggressive",
        (300, 0, "masspistolaggressive.atk") => "aggressive",
        (300, 0, "masspistolknockback.atk") => {
            // This ATK has [weapon damage apply] 0 and no hit wav.
            strike.sound = Some(String::new());
            return;
        }
        (292, 0, "atgorgeouscombinationattack2.atk")
        | (295, 0, "sideknuckleattack2.atk")
        | (300, 0, "masspistolfinish.atk")
        | (301, 0, "blowshotattack2.atk")
        | (302, 0 | 1, "hurricanerollloopattack.atk")
        | (303, 0 | 2, "hollowbackfinish.atk" | "hollowbackfinishvp2.atk")
        | (304, _, "heavenlycombinationattack2.atk")
        | (307, 0, "imperiumrageattack2.atk")
        | (309, 0 | 2, "violentcrushattack2.atk")
        | (311, _, "brutalcombinationattack2.atk" | "brutalcombinationattack2aggressive.atk")
        | (312, 0 | 1, "fatalimpactattack2.atk" | "fatalimpactattack2aggressive.atk") => "attack2",
        (292, 0, "atgorgeouscombinationattack3.atk")
        | (295, 0, "sideknuckleattack3.atk")
        | (301, 0, "blowshotattack3.atk")
        | (302, 0 | 1, "hurricanerollendattack.atk")
        | (304, _, "heavenlycombinationattack3.atk" | "heavenlycombinationvp1_attack3.atk")
        | (307, 0, "imperiumrageattack3.atk")
        | (311, _, "brutalcombinationattack3.atk" | "brutalcombinationattack3aggressive.atk")
        | (312, 0 | 1, "fatalimpactattack3.atk" | "fatalimpactattack3aggressive.atk") => "attack3",
        (287, 0, "uppercut.atk")
        | (290, 0, "screwstraight.atk")
        | (293, 0, "duckingstep.atk")
        | (294, 0, "bodyblow.atk")
        | (297, 0, "atdivinecrush.atk" | "atdivinecrushaggressive.atk")
        | (298, 0, "faketwist.atk")
        | (308, 0 | 1, "stormfistattack.atk") => "attack",
        (307, 0, "imperiumrageattack4.atk") | (308, 0 | 1, "stormfistfinish.atk") => "finish",
        (308, 2, "stormfistattack.atk") => "vpAttack1",
        (313, 0, "arderevehemensfinish1.atk") => "attack2",
        (313, 0, "arderevehemensfinish2.atk") => "attack3",
        (313, 0, "arderevehemensfinish3.atk") => "attack4",
        (313, 0, "arderevehemensfinish4.atk") => "attack5",
        (313, 0, "arderevehemensaggressivestart.atk") => "AggressiveAttack1",
        (313, 0, "arderevehemensaggressivefinish1.atk") => "AggressiveAttack3",
        (313, 0, "arderevehemensaggressivefinish2.atk") => "AggressiveAttack4",
        (313, 0, "arderevehemensaggressivefinish3.atk") => "AggressiveAttack5",
        (313, 0, "arderevehemensaggressivefinish4.atk") => "AggressiveAttack6",
        _ => return,
    };
    strike.key = key.into();
}

const PUNCH: &str = "infighterOneTwoContact";

pub(super) fn one_two_wave(t: &Track, out: &mut Vec<Command>) {
    // AIR192 and FAR194/195 show only the line. BAG191 and FAR196 add
    // Wave02 at each create marker after its punch has actually landed.
    out.retain(|op| match op {
        Command::Spawn(child) if matches!(child.id, 109128448 | 109128447) => {
            t.value(PUNCH) == f64::from(child.id)
        }
        _ => true,
    });
}

pub(super) fn contact(w: &World, t: &Track, target: usize, out: &mut Vec<Command>) {
    let Some(strike) = t.strike() else { return };
    if t.skill() == 286
        && let Some(group) = strike.shared_hit_group
    {
        out.push(Command::Local(PUNCH, f64::from(group)));
        return;
    }
    let slot = strike.slot.strip_prefix(ATTACK);
    if t.request().linked
        && matches!(
            (t.skill(), slot),
            (294, Some("bodyblow.atk"))
                | (298, Some("faketwist.atk"))
                | (301, Some("blowshotattack3.atk"))
        )
    {
        // K251 hS100/hS515: critical Body Blow and noncritical straight
        // on the same target. hF515 pairs it with Blow Shot's last hit.
        // hG515 already shows both numbers at the first real jab, before
        // the three delayed hits. A feint or a miss cannot pay either.
        let owner = Request {
            key: t.request().key.profession().skill(304),
            level: learned(w, 304),
            variant: 2,
            linked: false,
            finish: false,
        };
        out.extend([
            Command::Owner(owner),
            Command::Schedule(
                w.now() + w.base_step(),
                vec![Command::Direct(target, "attack3".into())],
            ),
            Command::Owner(t.request()),
        ]);
    }
    let (key, paid) = match (t.skill(), t.variant(), slot) {
        // One target list covers both the punch (at rest) and its travelling
        // wind. Each object can start only one three-hit train per target.
        (302, 2, _) => {
            let punch = t.pose.x == t.from.x;
            let key = match (t.object, punch) {
                (Some(109137758), true) => "attack1",
                (Some(109137759), true) => "attack2",
                (Some(109137760), true) => "attack3",
                (Some(109137758), false) => "attack4",
                (Some(109137759), false) => "attack5",
                (Some(109137760), false) => "attack6",
                _ => return,
            };
            (key, false)
        }
        // Fake Twist's earlier feint can touch without starting a train.
        // The straight and the dash each pay the first hit on contact.
        (290, 0, Some("screwstraight.atk")) | (298, 0, Some("faketwist.atk")) => ("attack", true),
        (303, _, Some("hollowbackdash.atk")) => ("attack1", true),
        // The summary can report several contacts within one impact. The SKL
        // has one aggressive slam per target.
        (309, _, Some("violentcrushaggressive.atk" | "violentcrushaggressivevp1.atk")) => {
            ("aggressive", false)
        }
        _ => return,
    };
    if !paid && t.contacts(target) != 1 {
        return;
    }
    let Some((_, selected)) = selected(w, t.request()) else {
        return;
    };
    let (count, interval) = group::multi(w, selected, key);
    if !paid {
        out.push(Command::Direct(target, key.into()));
    }
    // Screw Straight and Fake Twist's straight both wait for the ATK
    // freeze once. Later repetitions use the unmodified SKL interval.
    let repeated = matches!(t.skill(), 290 | 298);
    let start = w.now() + if repeated { t.freeze } else { 0. };
    // BAG191x03 / BAG219x01: the straight's star lights up again on
    // the bag. This does not create another collision or hit stop.
    let effect = t
        .table
        .as_ref()
        .and_then(|a| a.hit_effect)
        .filter(|_| repeated);
    for n in 1..count {
        let next = if let Some(effect) = effect {
            let victim = w.targets()[target].pose;
            Command::RepeatImpact {
                target,
                key: key.into(),
                offset: dnf_sim::Pose {
                    x: t.impact[0] - victim.x,
                    y: t.impact[1] - victim.y,
                    z: t.impact[2] - victim.z,
                    dir: t.pose.dir,
                },
                effect,
            }
        } else {
            Command::Direct(target, key.into())
        };
        out.push(Command::Schedule(
            start + f64::from(n) * interval,
            vec![next],
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn object_sources_require_the_exact_skill_variant_id_and_atk() {
        let rows = [
            (305, 0, 109128437, "atgiganticcannon.atk", "attack"),
            (305, 1, 109128437, "atgiganticcannon.atk", "attack"),
            (305, 2, 109128437, "atgiganticcannonvp2.atk", "attack"),
            (
                305,
                0,
                109135259,
                "atgiganticcannonaggressive.atk",
                "attack",
            ),
            (
                305,
                1,
                109135259,
                "atgiganticcannonaggressive.atk",
                "attack",
            ),
            (
                305,
                2,
                109135259,
                "atgiganticcannonvp2aggressive.atk",
                "attack",
            ),
            (312, 2, 109137636, "fatalimpactvp2.atk", "attack3"),
            (312, 2, 109137637, "fatalimpactvp2_agg.atk", "attack3"),
            (313, 0, 109139853, "arderevehemensmultihit.atk", "attack1"),
            (
                313,
                0,
                109139854,
                "arderevehemensaggressivemultihit.atk",
                "AggressiveAttack2",
            ),
            (315, 0, 109128449, "acceldrive.atk", "attack"),
            (316, 0, 109137540, "pugnusvoluntatis_1.atk", "attack1"),
            (316, 0, 109137634, "pugnusvoluntatis_2.atk", "attack2"),
            (316, 0, 109137635, "pugnusvoluntatis_3.atk", "attack3"),
        ];
        for (skill, vp, id, slot, key) in rows {
            for (_, _, _, path, _) in rows {
                let mut strike = Strike::new(format!("{OBJECT_ATTACK}{path}"), "stale");
                bind_object(skill, vp, id, &mut strike);
                assert_eq!(strike.key, if path == slot { key } else { "" });
            }
            let mut wrong_prefix = Strike::new(format!("{ATTACK}{slot}"), "stale");
            bind_object(skill, vp, id, &mut wrong_prefix);
            assert!(wrong_prefix.key.is_empty());
            for (other, variant, wrong_id) in [(skill, vp, 0), (skill, 3, id), (304, vp, id)] {
                assert!(object_attack(other, variant, wrong_id).is_none());
            }
            if skill != 305 {
                assert!(object_attack(skill, vp + 1, id).is_none());
            }
        }
    }
}
