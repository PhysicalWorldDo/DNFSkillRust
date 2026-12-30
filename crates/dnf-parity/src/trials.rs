//! Local replay verification. The reference stream never enters game resources.
use anyhow::{Context, Result, ensure};
use dnf_runtime::{Media, Scenario, Session};
use dnf_skills::{SkillKey, registry::registered, six_profession_catalog};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    io::{self, BufRead},
    path::Path,
    sync::Arc,
};

fn matches_trace(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a
            .as_f64()
            .zip(b.as_f64())
            .is_some_and(|(a, b)| (a - b).abs() < 1e-6),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| matches_trace(a, b))
        }
        _ => a == b,
    }
}

fn update_blood_sword_reference(expected: &mut Value, key: SkillKey, variant: u32) {
    if key.job != 0 || key.branch != 3 || !matches!((key.id, variant), (103, 0) | (321 | 331, _)) {
        return;
    }
    let Some(effects) = expected["effects"].as_array_mut() else {
        return;
    };
    // Two detached draws of the ordinary sword explosion were observed
    // in the isolated client. The legacy replay emitted only the 100% draw.
    let mut index = 0;
    while index < effects.len() {
        if effects[index][1]
            .as_str()
            .is_some_and(|path| path.ends_with("/bloodsword_swordexplosion01.ani"))
        {
            effects.insert(index, effects[index].clone());
            index += 1;
        }
        index += 1;
    }
}

fn verify_ring(label: &str, ring: &Value, report: &dnf_runtime::Report, before: f64) -> Result<()> {
    let circles = ring["circles"].as_array().context("Missing ring circles")?;
    let mut units = Vec::new();
    let mut layers = vec![
        ring["effect"]["motion"]
            .as_str()
            .context("Missing ring effect")?,
    ];
    for circle in circles {
        let unit = circle["summon"]["template"]
            .as_u64()
            .context("Missing summon template")?;
        units.push(u32::try_from(unit)?);
        for layer in circle["layers"].as_array().context("Missing ring layers")? {
            layers.push(layer["motion"].as_str().context("Missing circle motion")?);
        }
    }
    // Several units can be placed in one simulation step. Do not impose a
    // new order inside that step. Multiplicity and identity still matter.
    units.sort_unstable();
    let mut placed: Vec<_> = report
        .summons
        .iter()
        .filter(|(t, _)| *t < before)
        .map(|(_, id)| *id)
        .collect();
    placed.sort_unstable();
    let landed = |unit: u32, at: f64| {
        report
            .summons
            .iter()
            .any(|&(born, id)| id == unit && born < at)
    };
    let expected = |events: &[(f64, u32)], children: &[(f64, u32, u32)]| {
        let mut seen = children.iter().filter(|(t, _, _)| *t < before);
        let mut preparations = 0;
        for &(at, object) in events.iter().filter(|(t, _)| *t < before) {
            if object == 48024 {
                preparations += 1;
            } else if !seen
                .next()
                .is_some_and(|&(t, unit, child)| t == at && child == object && landed(unit, t))
            {
                return false;
            }
        }
        preparations == circles.len() && seen.next().is_none()
    };
    // A preparation never strikes. Only a landed unit may account for a
    // contact between the autonomous input and the next actor cast.
    let mut attributed = report.summon_contacts.iter().filter(|e| e.0 < before);
    let only_minions = report
        .contacts
        .iter()
        .filter(|e| e.0 < before)
        .all(|(at, target)| {
            attributed.next().is_some_and(|(t, template, victim)| {
                t == at && target == victim && landed(*template, *t)
            })
        })
        && attributed.next().is_none();
    ensure!(
        circles.len() == 15
            && placed == units
            && expected(&report.objects, &report.summon_objects)
            && expected(&report.removals, &report.summon_removals)
            && only_minions
            && report.hits.iter().all(|e| e.0 >= before),
        "{label} mismatched ring preparation, placement, retirement or contact"
    );
    layers.sort_unstable();
    for events in [&report.effects, &report.releases] {
        let mut seen: Vec<_> = events
            .iter()
            .filter(|(t, _)| *t < before)
            .map(|(_, path)| path.as_str())
            .collect();
        seen.sort_unstable();
        ensure!(seen == layers, "{label} ring effect lifetime differs");
    }
    Ok(())
}

fn verify_status(
    label: &str,
    live: &Value,
    status: &Value,
    report: &dnf_runtime::Report,
) -> Result<()> {
    ensure!(
        (live["key"] == report.key
            || (report.key == "16:1:40"
                && matches!(live["key"].as_str(), Some("16:1:41" | "16:1:42"))
                && status["visual_skill"] == 40
                && status["visual_level"] == 34))
            && live.get("requires").is_none()
            && live.get("delegated").is_none()
            && live.get("ring").is_none()
            && report.motions.is_empty()
            && report.objects.is_empty()
            && report.removals.is_empty()
            && report.summons.is_empty()
            && report.contacts.is_empty()
            && report.hits.is_empty(),
        "{label} unexpected motion, object or hit during a preset transition"
    );
    match (report.key.as_str(), status["kind"].as_str()) {
        ("1:1:40" | "7:1:40", Some("retire")) => {
            let count = if report.key == "1:1:40" { 2 } else { 5 };
            ensure!(
                status["objects"]
                    .as_array()
                    .is_some_and(|o| o.len() == count)
                    && report.effects.is_empty()
                    && report.releases.is_empty(),
                "{label} unexpected effect or orb count"
            );
        }
        ("16:1:40" | "16:1:41" | "16:1:42", Some("visual")) => {
            let fx = &status["effect"];
            let lifetime = fx["ms"].as_f64().context("Missing effect lifetime")?;
            let step = status["step_ms"].as_f64().context("Missing status clock")?;
            ensure!(
                matches!((report.effects.as_slice(), report.releases.as_slice()),
                    ([(start, path)], [(end, released)]) if path == released
                        && fx["motion"].as_str() == Some(path.as_str())
                        && *end > *start && (*end - *start - lifetime).abs() <= 2.0 * step),
                "{label} activation effect missing or outside its measured lifetime"
            );
        }
        _ => anyhow::bail!("{label} unknown preset transition"),
    }
    Ok(())
}

fn verify_roar(
    label: &str,
    live: &Value,
    roar: &Value,
    report: &dnf_runtime::Report,
) -> Result<()> {
    let empty = report.targets.is_empty();
    let fx = roar["fx"].as_array().context("Missing resident effects")?;
    ensure!(
        report.key == "3:5:346"
            && live["key"] == report.key
            && live["action"] == 160
            && live["level"] == 23
            && ["requires", "ring", "status", "delegated"]
                .iter()
                .all(|k| live.get(*k).is_none())
            && roar["empty"] == empty
            && roar["object"] == 26710
            && roar["owner"] == 369
            && roar["level"] == 34
            && roar["body"].as_array().is_some_and(|a| a.len() == 4)
            && fx.len() == if empty { 29 } else { 25 }
            && report.objects.is_empty()
            && report.removals.is_empty()
            && report.summons.is_empty()
            && report.contacts.is_empty()
            && report.hits.is_empty(),
        "{label} incorrect resident, room, actor or unverified spatial attack"
    );
    let mut paths: Vec<_> = fx.iter().filter_map(|f| f["motion"].as_str()).collect();
    paths.sort_unstable();
    for events in [&report.effects, &report.releases] {
        let mut actual: Vec<_> = events.iter().map(|(_, p)| p.as_str()).collect();
        actual.sort_unstable();
        ensure!(
            paths.len() == fx.len() && actual == paths,
            "{label} missing or unexpected roar effect or release"
        );
    }
    Ok(())
}

fn verify_live(
    label: &str,
    primary: u32,
    live: &Value,
    report: &dnf_runtime::Report,
) -> Result<()> {
    let delegated = live["delegated"]["objects"].as_array();
    let ring = live.get("ring");
    if let Some(rule) = ring {
        ensure!(
            primary == 310
                && delegated.is_none()
                && live["key"] == "3:2:310"
                && live.get("requires").is_none(),
            "{label} unexpected ring controller"
        );
        verify_ring(label, rule, report, f64::INFINITY)?;
    }
    let status = live.get("status");
    if let Some(rule) = status {
        verify_status(label, live, rule, report)?;
    }
    let roar = live.get("roar");
    if let Some(rule) = roar {
        ensure!(primary == 346, "{label} unexpected resident input");
        verify_roar(label, live, rule, report)?;
    }
    let dragon = live.get("dragon");
    if let Some(rule) = dragon {
        ensure!(
            primary == 129
                && report.key == "12:4:129"
                && live["key"] == report.key
                && live["action"] == 124
                && live["level"] == 52
                && rule["owner"] == 131
                && rule["level"] == 20
                && rule["object"] == 26360
                && rule["empty"] == report.targets.is_empty()
                && rule["body"]
                    .as_array()
                    .is_some_and(|phases| phases.len() == 3)
                && live.get("requires").is_none()
                && roar.is_none()
                && ring.is_none()
                && status.is_none()
                && delegated.is_none()
                && report.objects.is_empty()
                && report.removals.is_empty()
                && report.summons.is_empty()
                && report.effects.is_empty()
                && report.releases.is_empty()
                && report.contacts.is_empty()
                && report.hits.is_empty(),
            "{label} incorrect resident dragon or unverified flame, object or hit"
        );
    }
    let autonomous = delegated.is_some()
        || ring.is_some()
        || status.is_some()
        || roar.is_some()
        || dragon.is_some();
    let completion = if autonomous { "autonomous" } else { "complete" };
    let paired = live.get("requires");
    if report.key == "3:2:314" && live["key"] == report.key {
        ensure!(
            report.begin.iter().map(|o| o.1).eq([96, 314])
                && report.end.iter().map(|o| (o.1, o.2.as_str())).eq([(96,"complete"),(314,"complete")])
                && matches!(report.summons.as_slice(), [(t, 914)] if *t < report.begin[1].0)
                && report.refused.is_empty(),
            "{label} expected a command to the existing Lamos"
        );
        let at = report.begin[1].0;
        let contacts = report.summon_contacts.iter()
            .filter(|o| o.1 == 914 && (at..at + 5000.).contains(&o.0)).count();
        ensure!(contacts == 14 && report.effects.iter().any(|o|o.1.ends_with("/mealcasteffect_08.ani")),
            "{label} expected eclipse bites, pulses and landing");
        return Ok(());
    }
    if report.key == "3:2:312" && live["key"] == report.key {
        let ring = registered(SkillKey::new(3, 2, 310)).context("Missing ring lead")?;
        let idle = report.variant == 2;
        ensure!(
            report.begin.iter().map(|o| o.1).eq([310, 312])
                && report.end.iter().map(|o| (o.1, o.2.as_str())).eq([
                    (310, "autonomous"),
                    (312, if idle { "autonomous" } else { "complete" })
                ])
                && report.motions.len() == if idle { 0 } else { 2 }
                && report.refused.is_empty(),
            "{label} expected a Kuruta command after the ring"
        );
        let at = report.begin[1].0;
        verify_ring(label, &ring.manifest["live"]["ring"], report, at)?;
        let strikes = report.summon_contacts.iter()
            .filter(|o| o.1 == 917 && (at..at + 2800.).contains(&o.0)).count();
        ensure!(
            strikes == if report.variant == 1 { 2 } else { 6 },
            "{label} wrong number of Kuruta resolutions"
        );
        return Ok(());
    }
    if report.key == "2:5:400" && live["key"] == report.key {
        ensure!(
            report.begin.iter().map(|o| o.1).eq([374, 367, 400])
                && report.end.iter().map(|o| (o.1, o.2.as_str())).eq([
                    (374, "complete"),
                    (400, "autonomous"),
                    (367, "complete")
                ])
                && report.objects.iter().filter(|o| o.1 == 109064779).count() == 1
                && report.contacts.len() == 15
                && report.refused.is_empty(),
            "{label} expected a single discharge during Triple Gunshot"
        );
        return Ok(());
    }
    if report.key == "2:5:379" && live["key"] == report.key {
        let shots = report.objects.iter().filter(|o| o.1 == 490018450);
        ensure!(
            live["requires"]["lead"] == 378
                && report.begin.iter().map(|o| o.1).eq([378, 379, 379])
                && report.end.iter().all(|o| o.2 == "complete")
                && report.end.len() == 3
                && report.motions.len() == 3
                && report.motions[0]
                    .1
                    .ends_with("/atsowalkerstartbody_body.ani")
                && report.motions[1..]
                    .iter()
                    .all(|o| o.1.ends_with("/stay.ani"))
                && shots.clone().filter(|o| o.0 < report.begin[1].0).count() == 3
                && shots
                    .clone()
                    .all(|o| o.0 < report.begin[1].0 || o.0 >= report.begin[2].0)
                && shots.count() == 10
                && report.contacts.len() == 40
                && report.refused.is_empty(),
            "{label} expected three volleys, a pause, and seven more volleys"
        );
        return Ok(());
    }
    let reactive = report.key == "2:4:118" && live["key"] == report.key && report.variant == 0;
    let maxwell = report.key == "2:4:403" && report.variant == 2 && live["key"] == report.key;
    let ammunition = maxwell
        || (matches!(report.key.as_str(), "2:4:1" | "2:4:2" | "2:4:52")
            && live["key"] == report.key);
    let air_walk = live["key"] == "1:1:17" && report.key == "1:1:17";
    let tiger_chain = live["key"] == "1:1:84" && report.key == "1:1:84";
    let breach = report.key == "2:5:369" && live["key"] == report.key && report.variant != 1;
    let mut ring_lead = false;
    if reactive {
        let count = |id| report.objects.iter().filter(|o| o.1 == id).count();
        ensure!(
            report.begin.iter().map(|o| o.1).eq([118, 0, 0, 0, 0, 0, 0])
                && report.end.len() == 7
                && report.end.iter().all(|o| o.2 == completion)
                && count(25701) == 1
                && count(22007) == 12
                && count(25702) == 6
                && count(30582) == 6
                && count(30576) == 6
                && report.objects.len() == report.removals.len() + 1,
            "{label} incomplete G-38 volley"
        );
    } else if ammunition {
        ensure!(
            matches!(report.begin.as_slice(), [(_, id), (b,0), (c,0)] if *id==primary && b<c)
                && matches!(report.end.as_slice(), [(_,id,a), (_,0,b), (_,0,c)] if *id==primary && [a,b,c].iter().all(|s|s.as_str()==completion))
                && report.objects.iter().filter(|o| o.1 == 22007).count() == 4
                && report.objects.iter().filter(|o| o.1 == 30582).count()
                    == if maxwell { 2 } else { 0 }
                && (!maxwell || (report.objects.len() == 6 && report.contacts.len() == 8))
                && report.objects.iter().filter(|o| o.1 == 109083396).count()
                    == if primary == 1 { 12 } else { 0 }
                && report.objects.len() == report.removals.len(),
            "{label} expected reload followed by two musket volleys"
        );
    } else if breach {
        ensure!(
            matches!(report.begin.as_slice(),[(a,0),(b,369)] if a < b)
                && matches!(report.end.as_slice(),[(t,0,reason),(_,369,last)] if *t==report.begin[1].0 && reason=="chain" && last==completion)
                && report.contacts.len() == 4
                && report
                    .objects
                    .iter()
                    .map(|o| o.1)
                    .eq([22004, 109080079, 109080072]),
            "{label} expected pistol hits, Breaching Down impact and cannon"
        );
    } else if tiger_chain {
        ensure!(
            matches!(report.begin.as_slice(), [(a, 0), (b, 84)] if a < b)
                && matches!(report.end.as_slice(), [(t, 0, reason), (_, 84, last)]
                    if *t == report.begin[1].0 && reason == "chain" && last == completion)
                && matches!(report.motions.first(), Some((_, path, rate))
                    if path == "character/fighter/animation/nenmonsterwhitetigerattackdash_body.ani"
                    && (*rate-2.144).abs()<1e-6),
            "{label} expected a running Tiger attack into Tiger Chain Strike"
        );
    } else if air_walk {
        ensure!(
            matches!(report.begin.as_slice(), [(a, 0), (b, 17)] if a < b)
                && matches!(report.end.as_slice(), [(t, 0, reason), (_, 17, last)]
                    if *t == report.begin[1].0 && reason == "chain" && last == completion)
                && matches!(report.motions.first(), Some((_, path, rate))
                    if path == "character/fighter/animation/jump.ani" && *rate == 1.),
            "{label} expected a jump into Air Walk, got {:?} / {:?}",
            report.begin,
            report.end
        );
    } else if let Some(lead) = paired {
        let id = lead["lead"].as_u64().context("Missing precursor")?;
        let key = report
            .key
            .parse::<SkillKey>()
            .context("Invalid trial key")?;
        ring_lead = (key.job, key.branch, id) == (3, 2, 310);
        let reason = match lead["method"].as_str() {
            Some("consecutive") if ring_lead => {
                ensure!(
                    matches!(primary, 85 | 393)
                        && key.id == primary
                        && live["key"] == report.key
                        && lead["level"] == 1
                        && lead["action"] == 113
                        && lead.get("motion").is_none()
                        && !autonomous,
                    "{label} invalid ring follow-up"
                );
                "autonomous"
            }
            _ if ring_lead => anyhow::bail!("{label} invalid ring prerequisite"),
            Some("follow") => "follow",
            Some("consecutive") => "complete",
            _ => anyhow::bail!("{label} invalid pair"),
        };
        ensure!(
            matches!(report.begin.as_slice(), [(a, x), (b, y)] if *a < *b && u64::from(*x) == id && *y == primary)
                && matches!(report.end.as_slice(), [(_, x, first), (_, y, last)]
                    if u64::from(*x) == id && first == reason && *y == primary && last == completion),
            "{label} incomplete pair {id} → {primary}: {:?}, {:?}, {:?}",
            report.begin,
            report.end,
            report.refused,
        );
    } else {
        ensure!(
            matches!(report.begin.as_slice(), [(_, id)] if *id == primary)
                && matches!(report.end.as_slice(), [(_, id, reason)] if *id == primary && reason == completion),
            "{label} incomplete or unexpected cast of {primary}: {:?}, {:?}, {:?}",
            report.begin,
            report.end,
            report.refused,
        );
    }
    if let Some(objects) = delegated {
        let mut expected: Vec<_> = objects.iter().filter_map(|o| o["id"].as_u64()).collect();
        let mut actual: Vec<_> = report
            .objects
            .iter()
            .map(|(_, id)| u64::from(*id))
            .collect();
        expected.sort_unstable();
        actual.sort_unstable();
        ensure!(
            !expected.is_empty() && expected.len() == objects.len(),
            "{label} missing device identifier"
        );
        if live["key"] == "2:3:120" {
            ensure!(
                expected == [22214; 5]
                    && objects.len() == 5
                    && report.summons.iter().map(|o| o.1).eq(60117..=60121),
                "{label} incomplete TX-45 deployment"
            );
            // VP1 retains H1 as a support unit. Its validated child template
            // must exist, but only the other four members may explode.
            if report.variant == 1 && !report.targets.is_empty() {
                expected.pop();
            }
        }
        ensure!(
            expected == actual,
            "{label} expected device objects {expected:?}, got {actual:?}"
        );
    }
    let phases = live["stages"]
        .as_array()
        .with_context(|| format!("{label} no actor phases"))?;
    let phases = match (report.key.as_str(), report.variant) {
        ("14:5:288", 0) => {
            // Weaving uses A as its template. A fresh stationary session
            // always starts with B, then alternates on subsequent inputs.
            ensure!(
                live["key"] == report.key
                    && primary == 288
                    && !autonomous
                    && phases.len() == 1
                    && phases[0]["motion"] == "character/priest/atanimation/atweavinga_body.ani"
                    && phases[0]["rate"] == 100
                    && matches!(report.motions.as_slice(), [(_, path, rate)]
                        if path == "character/priest/atanimation/atweavingb_body.ani"
                            && (*rate - 1.).abs() < 1e-6)
                    && report.contacts.is_empty()
                    && report.refused.is_empty(),
                "{label} expected the first stationary Weaving dodge"
            );
            return Ok(());
        }
        ("14:5:305", 0..=2) | ("14:5:312", 0..=1) => {
            // The fixed bag takes the hit route. The last stage is the
            // alternative miss recovery, never a fourth consecutive pose.
            let cannon = report.key == "14:5:305";
            let route = [None, (!cannon).then_some("hit"), Some("hit"), Some("miss")];
            ensure!(
                live["key"] == report.key
                    && !report.targets.is_empty()
                    && report.contacts.len() == if cannon { 2 } else { 3 }
                    && phases.iter().map(|p| p["when"].as_str()).eq(route),
                "{label} expected the fixed-target hit route"
            );
            &phases[..3]
        }
        _ => phases.as_slice(),
    };
    let mut motions = report.motions.as_slice();
    if ammunition || reactive {
        let setup = if maxwell { 2 } else { 1 };
        ensure!(
            motions.len() == setup + (if reactive { 12 } else { 4 })
                && motions[setup..]
                    .chunks_exact(2)
                    .all(|pair| pair[0].1 == "character/gunner/animation/attack1.ani"
                        && pair[1].1 == "character/gunner/animation/attack1shootup.ani"),
            "{label} incomplete musket pair"
        );
        motions = &motions[..setup];
    } else if breach {
        ensure!(
            motions.len() >= 2
                && motions[0].1.ends_with("/attack1.ani")
                && motions[1].1.ends_with("/attack1shootup.ani"),
            "{label} expected pistol lead"
        );
        motions = &motions[2..];
    } else if air_walk || tiger_chain {
        motions = &motions[1..];
    } else if paired.is_some() {
        let at = report.begin[1].0;
        let split = motions.partition_point(|(t, _, _)| *t < at);
        if ring_lead {
            ensure!(
                split == 0 && report.end[0].0 == report.begin[0].0,
                "{label} ring must leave the actor idle"
            );
            let source = registered(SkillKey::new(3, 2, 310)).context("Missing ring lead")?;
            let rule = &source.manifest["live"]["ring"];
            // The second cast owns its own contacts, objects and effects.
            verify_ring(label, rule, report, at)?;
        } else {
            ensure!(split > 0, "{label} lead has no motion");
        }
        motions = &motions[split..];
    }
    if live["key"] == "3:2:30" {
        // The older 569.6% preset ends the order roughly 60 ms too early.
        ensure!(
            primary == 30
                && !autonomous
                && phases.len() == 1
                && phases[0]["motion"] == "character/mage/animation/buff.ani"
                && matches!(motions, [(_, path, rate)]
                    if path == "character/mage/animation/buff.ani" && (*rate - 4.582).abs() < 1e-6)
                && (report.end.last().unwrap().0 - report.begin.last().unwrap().0 - 305.).abs()
                    <= 19.5
                && report.refused.is_empty(),
            "{label} incorrect summoner follow motion or recovery"
        );
        return Ok(());
    }
    if live["key"] == "2:1:9" && report.key == "2:1:9" {
        // Wild Shot continuously changes poses inside a single attack.
        let fast = report.variant == 1;
        let first = if fast { 6.39 } else { 1.789 };
        let rest = if fast { 6.39 } else { 1.704 };
        ensure!(
            !autonomous
                && phases.len() == 1
                && phases[0]["motion"] == "character/gunner/animation/randomshoot_1.ani"
                && phases[0]["rate"]
                    .as_f64()
                    .is_some_and(|r| (r / 100. - first).abs() < 1e-6)
                && motions.len() >= 8
                && motions
                    .windows(2)
                    .all(|w| w[0].0 < w[1].0 && w[0].1 != w[1].1)
                && motions.iter().enumerate().all(|(i, (_, path, rate))| {
                    matches!(
                        path.as_str(),
                        "character/gunner/animation/randomshoot_1.ani"
                            | "character/gunner/animation/randomshoot_2.ani"
                            | "character/gunner/animation/randomshoot_3.ani"
                            | "character/gunner/animation/randomshoot_4.ani"
                    ) && (*rate - if i == 0 { first } else { rest }).abs() < 1e-6
                })
                && report.contacts.len() == 30
                && report.refused.is_empty(),
            "{label} invalid Wild Shot poses or barrage: {motions:?} / {} contacts",
            report.contacts.len()
        );
        return Ok(());
    }
    ensure!(
        phases.is_empty() == autonomous
            && phases.len() == motions.len()
            && phases.iter().zip(motions).all(|(phase, (_, path, rate))| {
                phase["motion"].as_str() == Some(path.as_str())
                    && (phase["rate"].as_f64().unwrap_or(100.) / 100. - *rate).abs() < 1e-6
            }),
        "{label} observed phase sequence differs: {} expected, got {:?}",
        phases.len(),
        report.motions,
    );
    ensure!(
        report.refused.is_empty(),
        "{label} unexpected refusal {:?}",
        report.refused
    );
    Ok(())
}

// Keep these migration counts independent of the catalog and optional legacy data.
fn check_migration_baseline(
    skill_keys: usize,
    presets: usize,
    variants: usize,
    empty_rooms: usize,
    missing_voices: usize,
) -> Result<()> {
    for (metric, actual, expected) in [
        ("skill keys", skill_keys, 2318 + 26),
        ("chain presets", presets, 6),
        ("variants", variants, 2828 + 42),
        ("empty-room checks", empty_rooms, 29),
        ("missing voice events", missing_voices, 265),
    ] {
        ensure!(
            actual == expected,
            "trial migration baseline changed for {metric}: expected {expected}, got {actual}"
        );
    }
    Ok(())
}

pub fn verify(root: Option<&Path>, compare: bool) -> Result<()> {
    let media = Arc::new(match root {
        Some(path) => Media::load(path)?,
        None => Media::embedded()?,
    });
    let catalog = six_profession_catalog();
    let expected: BTreeSet<_> = catalog
        .skills()
        .filter(|s| registered(s.key()).is_some())
        .map(|s| s.key())
        .collect();
    let mut reference = io::stdin().lock().lines();
    let mut skills = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut missing = 0;
    let mut aukuso_deposit = 0;
    let mut dark_moon_voices = 0;
    let mut twinkle_voices = BTreeSet::new();
    let mut live_variants = 0;
    let mut empty_rooms = 0;
    for row in Scenario::all() {
        let scene = row?;
        let key = scene.key;
        let v = scene.variant();
        let skill = registered(key).with_context(|| format!("unregistered scenario {key}/{v}"))?;
        ensure!(seen.insert((key, v)), "duplicate {key}/{v}");
        skills.insert(key);
        let mut session = Session::new(media.clone(), scene)?;
        session.replay();
        let report = session.report();
        for (_, kind, name) in &report.missing {
            ensure!(kind == "voice", "{key}/{v} missing {kind} {name}");
            if name == "R_POSTICUSLUNA_AUXO_DEPOSIT" {
                ensure!(
                    report
                        .summon_objects
                        .iter()
                        .any(|&(_, unit, object)| unit == 109012315 && object == 109072410),
                    "{key}/{v} unowned Aukuso sound"
                );
                aukuso_deposit += 1;
            }
            if key == SkillKey::new(3, 2, 85)
                && matches!(name.as_str(), "R_WZ_BLACK_LUNATIC" | "BLACK_LUNATIC_START")
            {
                ensure!(v != 1, "meteor option emitted a Louise voice");
                dark_moon_voices += 1;
            }
            if key == SkillKey::new(3, 3, 117)
                && matches!(name.as_str(), "R_WZ_CIRCLED_01" | "R_WZ_CIRCLED_02")
            {
                ensure!(twinkle_voices.insert(v), "duplicate Twinkle Smash cue for {v}");
            }
            missing += 1;
        }
        for (_, reason) in &report.refused {
            ensure!(
                !matches!(
                    reason.as_str(),
                    "unimplemented"
                        | "passive"
                        | "missingLink"
                        | "missingMotion"
                        | "emptyPlan"
                        | "unknown"
                ),
                "{key}/{v} {reason}"
            );
        }
        if !skill.is_legacy() {
            let primary = skill.controls().primary.unwrap_or(key.id);
            let active = registered(SkillKey::new(key.job, key.branch, primary))
                .with_context(|| format!("{key}/{v} no registered primary {primary}"))?;
            let live = &active.manifest["live"];
            let live = if live.is_array() {
                let route = if key.id == primary {
                    v
                } else {
                    skill.demonstration_variant(active)
                };
                live.get(route as usize).context("Missing live variant")?
            } else {
                live
            };
            verify_live(&format!("{key}/{v}"), primary, live, &report)?;
            if key.id == primary
                && let Some(empty) = live.get("empty")
            {
                let data = &active.manifest["observation"]["empty"];
                let options = live.get("empty_options").unwrap_or(&data["options"]);
                ensure!(
                    options["targets"].as_array().is_some_and(Vec::is_empty)
                        && options["level"].as_u64() == Some(u64::from(active.level))
                        && options["variant"].as_u64() == Some(u64::from(v)),
                    "{key}/{v} invalid empty-room preset"
                );
                let mut alternative = Scenario::new(key, v)?;
                alternative.options = options.clone();
                alternative.until = data["window_ms"]
                    .as_f64()
                    .context("Missing empty-room capture duration")?;
                let mut trial = Session::new(media.clone(), alternative)?;
                trial.replay();
                let second = trial.report();
                ensure!(
                    second.targets.is_empty()
                        && second.contacts.is_empty()
                        && second.hits.is_empty(),
                    "{key}/{v} unexpected target in empty room"
                );
                for (_, kind, name) in &second.missing {
                    ensure!(kind == "voice", "{key}/{v}/empty missing {kind} {name}");
                    missing += 1;
                }
                verify_live(&format!("{key}/{v}/empty"), primary, empty, &second)?;
                empty_rooms += 1;
            }
            live_variants += 1;
        } else if compare {
            let line = reference
                .next()
                .with_context(|| format!("missing reference {key}/{v}"))??;
            let mut expected: Value = serde_json::from_str(line.trim_start_matches('\u{feff}'))?;
            update_blood_sword_reference(&mut expected, key, v);
            let actual = serde_json::to_value(&report)?;
            for field in [
                "key", "variant", "actor", "targets", "begin", "end", "motions", "objects", "hits",
                "buffs", "states", "costs", "refused", "voices", "effects",
            ] {
                ensure!(
                    matches_trace(&expected[field], &actual[field]),
                    "{key}/{v} differs in {field}"
                );
            }
        }
    }
    ensure!(
        !compare || reference.next().is_none(),
        "extra reference records"
    );
    ensure!(
        skills == expected,
        "registered skills with no input scenario: {:?}",
        expected.difference(&skills).collect::<Vec<_>>()
    );
    let legacy_count = skills.len()
        - skills
            .iter()
            .filter(|&&k| !registered(k).unwrap().is_legacy())
            .count();
    ensure!(
        legacy_count == dnf_skills::SKILL_COUNT && seen.len() - live_variants == 658,
        "legacy corpus changed"
    );
    let presets = skills
        .iter()
        .filter(|&&key| crate::is_preset(registered(key).unwrap()))
        .count();
    let skill_keys = skills.len() - presets;
    ensure!(
        twinkle_voices == BTreeSet::from([0, 1, 2]),
        "Twinkle Smash voice variants changed: {twinkle_voices:?}"
    );
    ensure!(
        dark_moon_voices == 4,
        "Dark Moon cue count changed: {dark_moon_voices}"
    );
    ensure!(
        aukuso_deposit == 25,
        "Aukuso deposit cue count changed: {aukuso_deposit}"
    );
    check_migration_baseline(
        skill_keys,
        presets,
        seen.len(),
        empty_rooms,
        // One Twinkle Smash cue is already in the imported single-preset baseline.
        missing - aukuso_deposit - dark_moon_voices - (twinkle_voices.len() - 1),
    )?;
    println!("Replayed {skill_keys} skill keys and {presets} chain presets");
    println!(
        "TRIALS OK / {} trial entries / {} variants ({live_variants} additional) / {empty_rooms} empty-room checks / {} catalog-only / {} missing voice events / legacy comparison {}",
        skills.len(),
        seen.len(),
        catalog.stats().skills - skills.len(),
        missing,
        if compare { "passed" } else { "skipped" }
    );
    Ok(())
}

#[test]
fn infighter_trials_require_the_selected_motion_sequence() -> Result<()> {
    let media = Arc::new(Media::embedded()?);
    let mut failures = Vec::new();
    let mut count = 0;
    for scene in Scenario::all() {
        let scene = scene?;
        let key = scene.key;
        if (key.job, key.branch) != (14, 5) {
            continue;
        }
        let variant = scene.variant();
        let label = format!("{key}/{variant}");
        let live = &registered(key).unwrap().manifest["live"][variant as usize];
        let mut session = Session::new(media.clone(), scene)?;
        session.replay();
        let mut report = session.report();
        let check = |r: &dnf_runtime::Report| verify_live(&label, key.id, live, r);
        if let Err(error) = check(&report) {
            failures.push(format!("{error}"));
            continue;
        }
        let last = report.motions.len() - 1;
        let speed = report.motions[last].2;
        report.motions[last].2 += 0.1;
        assert!(check(&report).is_err(), "{label} accepted wrong speed");
        report.motions[last].2 = speed;
        if matches!((key.id, variant), (305, _) | (312, 0 | 1)) {
            let contacts = std::mem::take(&mut report.contacts);
            assert!(check(&report).is_err(), "{label} accepted a miss");
            report.contacts = contacts;
        }
        report.motions[last].1 = match key.id {
            288 => live["stages"][0]["motion"].as_str().unwrap().to_owned(),
            _ => String::new(),
        };
        assert!(check(&report).is_err(), "{label} accepted wrong motion");
        report.motions.pop();
        assert!(check(&report).is_err(), "{label} accepted missing phase");
        count += 1;
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert_eq!(count, 42);
    Ok(())
}

#[test]
fn trial_baseline_rejects_drift_in_each_count() {
    let baseline = [2344, 6, 2870, 29, 265];
    let check = |[keys, presets, variants, rooms, voices]: [usize; 5]| {
        check_migration_baseline(keys, presets, variants, rooms, voices)
    };
    check(baseline).unwrap();
    for index in 0..baseline.len() {
        let mut changed = baseline;
        changed[index] -= 1;
        assert!(check(changed).is_err());
        changed[index] += 2;
        assert!(check(changed).is_err());
    }
    // The overall entry count would still pass if a preset became a skill.
    assert!(check([2345, 5, 2870, 29, 265]).is_err());
}

#[test]
fn ring_consecutive_trials_require_all_landings_and_check_each_follow_up() -> Result<()> {
    let mut data = None;
    for id in [85, 393] {
        let key = SkillKey::new(3, 2, id);
        let Some(record) = six_profession_catalog().find(key) else {
            continue;
        };
        let Some(routes) = record.manifest["live"].as_array() else {
            continue;
        };
        for (variant, live) in routes
            .iter()
            .enumerate()
            .filter(|(_, l)| l["requires"]["lead"] == 310)
        {
            let v = variant as u32;
            let media = data.get_or_insert_with(|| Arc::new(Media::embedded().unwrap()));
            let scene = Scenario::new(key, v)?;
            let tap = scene
                .inputs
                .iter()
                .find(|r| r.key == "follow" && r.down)
                .unwrap()
                .time;
            let mut trial = Session::new(media.clone(), scene)?;
            assert!(!trial.press_skill(key, v));
            trial.reset();
            trial.play_to(100.);
            let (prior, _, outcome) = trial.world().last_cast().unwrap();
            assert_eq!(prior.key, SkillKey::new(3, 2, 310));
            assert_eq!(outcome, Some("autonomous"));
            assert!(!trial.press_skill(key, v));
            trial.play_to(tap - 1.);
            assert_eq!(trial.report().summons.len(), 15);
            trial.drain_events();
            trial.play_to(tap);
            assert_eq!(trial.world().last_cast().unwrap().0.key, key);
            trial.replay();
            let mut report = trial.report();
            verify_live("ring pair", id, live, &report)?;
            let mut unowned = report.clone();
            unowned.contacts.insert(0, (10., "1".to_owned()));
            assert!(verify_live("contact before summoning", id, live, &unowned).is_err());
            let mut stray = report.clone();
            stray.objects.insert(0, (10., 30582));
            assert!(verify_live("stray object", id, live, &stray).is_err());
            stray.summon_objects.insert(0, (10., 109012315, 30582));
            assert!(verify_live("object before placement", id, live, &stray).is_err());
            let observed = live["requires"]["at"].as_f64().unwrap();
            let actual = report.begin[1].0 - report.begin[0].0;
            assert!((observed..=observed + trial.world().base_step()).contains(&actual));
            eprintln!(
                "{key} at {tap} ms, {:?}, {:?}, {} placements",
                report.begin,
                report.end,
                report.summons.len()
            );
            let mut wrong = live.clone();
            wrong["requires"]["method"] = "follow".into();
            assert!(verify_live("wrong method", id, &wrong, &report).is_err());
            report.motions.insert(0, (1., "unexpected.ani".into(), 1.));
            assert!(verify_live("unexpected lead motion", id, live, &report).is_err());
            report.motions.remove(0);
            report.end[0].2 = "complete".into();
            assert!(verify_live("wrong terminal", id, live, &report).is_err());
            report.end[0].2 = "autonomous".into();
            report.summons[0].0 = report.begin[1].0;
            assert!(verify_live("late landing", id, live, &report).is_err());
            trial.reset();
            trial.play_to(100.);
            trial.advance(tap + 100.);
            assert!(trial.press_skill(key, v));
            // The ring now starts the four elemental contract timers.
            // Use a legal intervening command on the existing summons.
            let other = SkillKey::new(3, 2, 30);
            if registered(other).is_some() {
                trial.reset();
                trial.play_to(1600.);
                assert!(trial.press_skill(other, 0));
                trial.input("A", false);
                trial.advance(1500.);
                assert_eq!(trial.world().last_cast().unwrap().0.key, other);
                assert!(trial.press_skill(key, v));
            }
        }
    }
    if data.is_none() {
        eprintln!("SKIP no ring prerequisites in this catalog batch");
    }
    Ok(())
}
