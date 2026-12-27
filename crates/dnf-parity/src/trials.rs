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
    let expected = |events: &[(f64, u32)]| {
        let mut seen = events.iter().filter(|(t, _)| *t < before);
        seen.clone().count() == circles.len() && seen.all(|(_, id)| *id == 48024)
    };
    ensure!(
        circles.len() == 15
            && placed == units
            && expected(&report.objects)
            && expected(&report.removals)
            && report.contacts.iter().all(|e| e.0 >= before)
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
    let mut ring_lead = false;
    if let Some(lead) = paired {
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
            !expected.is_empty() && expected.len() == objects.len() && expected == actual,
            "{label} expected device objects {expected:?}, got {actual:?}"
        );
    }
    let phases = live["stages"]
        .as_array()
        .with_context(|| format!("{label} no actor phases"))?;
    let mut motions = report.motions.as_slice();
    if paired.is_some() {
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
        ("skill keys", skill_keys, 2307),
        ("chain presets", presets, 6),
        ("variants", variants, 2652),
        ("empty-room checks", empty_rooms, 27),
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
                live.get(v as usize).context("Missing live variant")?
            } else {
                live
            };
            verify_live(&format!("{key}/{v}"), primary, live, &report)?;
            if key.id == primary
                && let Some(empty) = live.get("empty")
            {
                let data = &active.manifest["observation"]["empty"];
                let options = &data["options"];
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
    check_migration_baseline(skill_keys, presets, seen.len(), empty_rooms, missing)?;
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
fn trial_baseline_rejects_drift_in_each_count() {
    let baseline = [2307, 6, 2652, 27, 265];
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
    assert!(check([2308, 5, 2652, 27, 265]).is_err());
}

#[test]
fn ring_consecutive_trials_require_all_landings_and_the_last_cast() -> Result<()> {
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
            assert!(!trial.press_skill(key, v));
            assert_eq!(trial.report().refused.last().unwrap().1, "leadExpired");
            let other = SkillKey::new(3, 2, 315);
            if registered(other).is_some() {
                trial.reset();
                trial.play_to(1600.);
                assert!(trial.press_skill(other, 0));
                trial.input("A", false);
                trial.advance(1500.);
                assert_eq!(trial.world().last_cast().unwrap().0.key, other);
                assert!(!trial.press_skill(key, v));
                assert_eq!(trial.report().refused.last().unwrap().1, "missingLead");
            }
        }
    }
    if data.is_none() {
        eprintln!("SKIP no ring prerequisites in this catalog batch");
    }
    Ok(())
}
