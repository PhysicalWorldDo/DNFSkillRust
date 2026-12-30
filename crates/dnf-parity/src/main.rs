mod packs;
mod trials;

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use dnf_assets::library::{PackDirs, ResourceLibrary};
use dnf_render::{render_motion_frame, render_motion_frame_with_avatar, write_png};
use dnf_script::{ScriptKind, ScriptSet};
use dnf_skills::{
    RuntimeStats, SkillCatalog, SkillKey, SkillKind, SkillRecord, SkillRuntime,
    six_profession_catalog, six_profession_roster,
};
use sha2::{Digest, Sha256};

#[derive(Debug, Parser)]
#[command(
    name = "dnf-parity",
    about = "Resource and replay checks for the Rust skill lab"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Open all copied image NPKs, validate headers, and report entries.
    Packs {
        /// Override the saved NPK directories with ImagePacks2 and SoundPacks under this root.
        #[arg(long)]
        root: Option<PathBuf>,
        /// List or inspect IMG paths containing this text (case-insensitive).
        #[arg(long)]
        filter: Option<String>,
        /// Parse IMG headers and count frame formats. Without --filter, inspect all IMGs.
        #[arg(long)]
        img: bool,
        /// Also decode every frame. Implies --img. No matching IMGs or any errors fail validation.
        #[arg(long)]
        decode: bool,
    },
    /// Inspect embedded scripts, or an explicitly selected legacy directory.
    Scripts {
        #[arg(long)]
        root: Option<PathBuf>,
    },
    /// Open the runtime resource library and build its image lookup.
    Library {
        /// Override the saved NPK directories with ImagePacks2 and SoundPacks under this root.
        #[arg(long)]
        root: Option<PathBuf>,
    },
    /// Compose one motion frame with the CPU preview and write a PNG.
    RenderFrame {
        /// Override the saved NPK directories with ImagePacks2 and SoundPacks under this root.
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long)]
        motion: String,
        #[arg(long, default_value_t = 0)]
        frame: u32,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value_t = 900)]
        width: u32,
        #[arg(long, default_value_t = 650)]
        height: u32,
        #[arg(long)]
        anchor_x: Option<f32>,
        #[arg(long)]
        anchor_y: Option<f32>,
        #[arg(long, default_value_t = 1)]
        facing: i32,
        /// Optional .character.dnfscript id used to expand the body pattern.
        #[arg(long)]
        character: Option<String>,
    },
    /// Decode one IMG frame from the copied NPKs to a PNG for inspection.
    DumpImg {
        /// Override the saved NPK directories with ImagePacks2 and SoundPacks under this root.
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long)]
        path: String,
        #[arg(long, default_value_t = 0)]
        frame: usize,
        #[arg(long)]
        output: PathBuf,
    },
    /// Compose the current 115us training-room background to PNG.
    RoomBackground {
        /// Override the saved NPK directories with ImagePacks2 and SoundPacks under this root.
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long, default_value = "poongjin.training.center")]
        room: String,
        #[arg(long)]
        output: PathBuf,
    },
    /// Read one original sound-pack entry and report its bytes/hash.
    Sound {
        /// Override the saved NPK directories with ImagePacks2 and SoundPacks under this root.
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long)]
        file: String,
    },
    /// List or search the complete embedded skill catalog.
    Skills {
        #[arg(long)]
        job: Option<u32>,
        #[arg(long)]
        branch: Option<u32>,
        /// `active` or `passive`.
        #[arg(long)]
        kind: Option<String>,
        /// Match name, English name, path, key, or profession slug.
        #[arg(long)]
        search: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Show one embedded catalog entry by `--key job:branch:id` or separate fields.
    Skill {
        /// Stable key, e.g. `0:3:103` (job:branch:skill).
        #[arg(long)]
        key: Option<String>,
        #[arg(long)]
        job: Option<u32>,
        #[arg(long)]
        branch: Option<u32>,
        #[arg(long = "id", alias = "skill-id")]
        id: Option<u32>,
        #[arg(long)]
        json: bool,
    },
    /// Validate the embedded catalog, roster projection, and runtime accounting.
    VerifySkills {
        #[arg(long)]
        json: bool,
    },
    /// Replay all trial variants through the same session as the native window.
    VerifyTrials {
        /// Override the embedded bindings with a legacy professions/scripts directory.
        #[arg(long)]
        root: Option<PathBuf>,
        /// Read the ordered JSONL produced by tools/reference.mjs on standard input.
        #[arg(long)]
        compare_stdin: bool,
    },
    /// Run the Rust Blood Sword trial and print its events as JSONL.
    Trace {
        /// Use a historical resource root containing a scene scripts directory.
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long, default_value_t = 0)]
        variant: u8,
        #[arg(long, default_value_t = 100.0)]
        target_x: f32,
        #[arg(long, default_value_t = 1)]
        facing: i32,
        #[arg(long, default_value_t = 10_000.0)]
        hp: f32,
        #[arg(long, default_value_t = 7000.0)]
        until_ms: f64,
        #[arg(long)]
        still: bool,
        #[arg(long)]
        summary: bool,
    },
    /// Compare a Rust trial run with an old skill-lab practice.json take.
    ComparePractice {
        /// Use a historical resource root containing a scene scripts directory.
        #[arg(long)]
        root: Option<PathBuf>,
        #[arg(long)]
        practice: PathBuf,
        #[arg(long, default_value_t = 0)]
        variant: u8,
        #[arg(long, default_value_t = 7000.0)]
        until_ms: f64,
    },
}

fn pack_dirs(root: Option<&std::path::Path>) -> Result<PackDirs> {
    Ok(match root {
        Some(root) => PackDirs::defaults(root),
        None => dnf_assets::pack_settings::configured()?,
    })
}

fn library_at(root: Option<&std::path::Path>) -> Result<ResourceLibrary> {
    Ok(ResourceLibrary::open_embedded(&pack_dirs(root)?)?)
}

fn scene_scripts(legacy: Option<&std::path::Path>) -> Result<ScriptSet> {
    Ok(match legacy {
        Some(root) => ScriptSet::load_dir(&root.join("scripts"))?,
        None => ScriptSet::embedded_scene()?,
    })
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command.unwrap_or(Command::Packs {
        root: None,
        filter: None,
        img: false,
        decode: false,
    }) {
        Command::Packs {
            root,
            filter,
            img,
            decode,
        } => packs::inspect(
            &pack_dirs(root.as_deref())?.images,
            filter.as_deref(),
            img,
            decode,
        )?,
        Command::Scripts { root } => inspect_scripts(root.as_deref())?,
        Command::Library { root } => inspect_library(root.as_deref())?,
        Command::RenderFrame {
            root,
            motion,
            frame,
            output,
            width,
            height,
            anchor_x,
            anchor_y,
            facing,
            character,
        } => {
            let library = library_at(root.as_deref())?;
            let scripts = ScriptSet::embedded_scene()?;
            let motion_script = scripts
                .motion(&motion)
                .with_context(|| format!("motion not found: {motion}"))?;
            let anchor = [
                anchor_x.unwrap_or(width as f32 / 2.0),
                anchor_y.unwrap_or(height as f32 / 2.0),
            ];
            let canvas = if let Some(character_id) = character {
                let character = scripts
                    .character(&character_id)
                    .with_context(|| format!("character not found: {character_id}"))?;
                render_motion_frame_with_avatar(
                    &library,
                    motion_script,
                    frame,
                    width,
                    height,
                    anchor,
                    facing,
                    [16, 16, 20, 255],
                    Some(character),
                )?
            } else {
                render_motion_frame(
                    &library,
                    motion_script,
                    frame,
                    width,
                    height,
                    anchor,
                    facing,
                    [16, 16, 20, 255],
                )?
            };
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent)?;
            }
            write_png(&output, &canvas)?;
            println!(
                "rendered {} frame {} at {}x{} -> {}",
                motion_script.id,
                frame,
                width,
                height,
                output.display()
            );
        }
        Command::DumpImg {
            root,
            path,
            frame,
            output,
        } => {
            let library = library_at(root.as_deref())?;
            let img = library.open_img(&path)?;
            let canvas = img.render_frame(frame, 0)?;
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let rgba = dnf_render::RgbaCanvas {
                width: canvas.width,
                height: canvas.height,
                rgba: canvas.rgba,
            };
            write_png(&output, &rgba)?;
            println!(
                "dumped {} frame {} at {}x{} -> {}",
                path,
                frame,
                canvas.width,
                canvas.height,
                output.display()
            );
        }
        Command::RoomBackground { root, room, output } => {
            let library = library_at(root.as_deref())?;
            let scripts = ScriptSet::embedded_scene()?;
            let room = scripts
                .room(&room)
                .with_context(|| format!("room not found: {room}"))?;
            let canvas = dnf_render::room_background(&library, room)?;
            if let Some(parent) = output.parent() {
                std::fs::create_dir_all(parent)?;
            }
            write_png(&output, &canvas)?;
            println!(
                "training-room background {}x{} -> {}",
                canvas.width,
                canvas.height,
                output.display()
            );
        }
        Command::Sound { root, file } => {
            let library = library_at(root.as_deref())?;
            let (bytes, path) = library
                .find_audio(&file)
                .with_context(|| format!("sound not found: {file}"))?;
            println!(
                "{} bytes={} sha256={:x} magic={:?}",
                path.file_name().unwrap_or_default().to_string_lossy(),
                bytes.len(),
                Sha256::digest(bytes),
                &bytes[..bytes.len().min(4)]
            );
            let probe = dnf_audio::probe_ogg(bytes)?;
            println!("vorbis_decode=ok {probe:?}");
        }
        Command::Skills {
            job,
            branch,
            kind,
            search,
            json,
        } => show_skills(job, branch, kind.as_deref(), search.as_deref(), json)?,
        Command::Skill {
            key,
            job,
            branch,
            id,
            json,
        } => show_skill(key.as_deref(), job, branch, id, json)?,
        Command::VerifySkills { json } => verify_skills(json)?,
        Command::VerifyTrials {
            root,
            compare_stdin,
        } => trials::verify(root.as_deref(), compare_stdin)?,
        Command::Trace {
            root,
            variant,
            target_x,
            facing,
            hp,
            until_ms,
            still,
            summary,
        } => {
            let scripts = scene_scripts(root.as_deref())?;
            let mut trial = dnf_skills::BloodSwordTrial::from_scripts_with_variant_hp(
                &scripts, target_x, facing, variant, hp,
            )?;
            trial.set_still(still);
            trial.run_until(dnf_core::Tick((until_ms * 2.0).round() as u64));
            for event in trial.events() {
                println!("{}", serde_json::to_string(&trace_event_json(event))?);
            }
            if summary {
                println!(
                    "{}",
                    serde_json::json!({
                        "kind": "StateSummary",
                        "variant": trial.variant(),
                        "time_ms": trial.elapsed_ms(),
                        "actor_x": trial.actor_x(),
                        "object_origin_x": trial.object_origin_x(),
                        "actor_hp": trial.actor_hp(),
                        "cooldown_ready_at_ms": dnf_sim::ticks_to_ms(trial.cooldown_ready_at()),
                        "cooldown_remaining_ms": trial.cooldown_remaining_ms(),
                        "ended": trial.is_ended(),
                    })
                );
            }
        }
        Command::ComparePractice {
            root,
            practice,
            variant,
            until_ms,
        } => {
            compare_practice(root.as_deref(), &practice, variant, until_ms)?;
        }
    }
    Ok(())
}

fn filtered_skills<'a>(
    catalog: &'a SkillCatalog,
    job: Option<u32>,
    branch: Option<u32>,
    kind: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<&'a SkillRecord>> {
    let wanted_kind = match kind.map(str::to_ascii_lowercase).as_deref() {
        None | Some("all") => None,
        Some("active") => Some(SkillKind::Active),
        Some("passive") => Some(SkillKind::Passive),
        Some(other) => anyhow::bail!("--kind must be active or passive, got {other:?}"),
    };
    let needle = search.map(str::to_lowercase);
    let mut result = Vec::new();
    for profession in &catalog.professions {
        if job.is_some_and(|value| value != profession.job)
            || branch.is_some_and(|value| value != profession.branch)
        {
            continue;
        }
        for skill in &profession.skills {
            if wanted_kind.is_some_and(|value| value != skill.kind) {
                continue;
            }
            if let Some(needle) = &needle {
                let haystacks = [
                    skill.name.to_lowercase(),
                    skill.original.to_lowercase(),
                    skill.path.to_lowercase(),
                    skill.key().to_string(),
                    profession.name.to_lowercase(),
                    profession.slug.to_lowercase(),
                ];
                if !haystacks.iter().any(|text| text.contains(needle)) {
                    continue;
                }
            }
            result.push(skill);
        }
    }
    Ok(result)
}

fn skill_summary_json(skill: &SkillRecord) -> serde_json::Value {
    let implementation = skill.implementation();
    serde_json::json!({
        "job": skill.job,
        "branch": skill.branch,
        "skill": skill.skill,
        "key": skill.key().to_string(),
        "name": skill.name,
        "original": skill.original,
        "kind": skill.kind.as_str(),
        "kind_source": skill.kind_source,
        "action": skill.action,
        "level": skill.level,
        "learned_level": skill.learned_level(),
        "maximum": skill.maximum,
        "path": skill.path,
        "legacy_status": skill.legacy_status,
        "cases_schema": skill.cases_schema,
        "scenario_count": skill.scenario_count(),
        "source_dir": skill.source_dir,
        "source": skill.source(),
        "legacy": skill.is_legacy(),
        "runtime": implementation.availability.as_str(),
        "runtime_label": implementation.availability.label_zh(),
    })
}

fn show_skills(
    job: Option<u32>,
    branch: Option<u32>,
    kind: Option<&str>,
    search: Option<&str>,
    json: bool,
) -> Result<()> {
    let catalog = six_profession_catalog();
    let selected = filtered_skills(catalog, job, branch, kind, search)?;
    let stats = catalog.stats();
    let runtime = RuntimeStats::count(selected.iter().copied());
    if json {
        let professions: Vec<serde_json::Value> = catalog
            .professions
            .iter()
            .filter_map(|profession| {
                let skills: Vec<_> = selected
                    .iter()
                    .copied()
                    .filter(|skill| {
                        skill.job == profession.job && skill.branch == profession.branch
                    })
                    .map(|skill| skill_summary_json(skill))
                    .collect();
                if skills.is_empty() {
                    return None;
                }
                Some(serde_json::json!({
                    "job": profession.job,
                    "branch": profession.branch,
                    "slug": profession.slug,
                    "name": profession.name,
                    "count": skills.len(),
                    "skills": skills,
                }))
            })
            .collect();
        let count_kind =
            |kind: SkillKind| selected.iter().filter(|skill| skill.kind == kind).count();
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "schema": catalog.schema,
                "catalog_total": stats.skills,
                "total": selected.len(),
                "active": count_kind(SkillKind::Active),
                "passive": count_kind(SkillKind::Passive),
                "playable_slice": runtime.playable_slice,
                "control_prototypes": runtime.control_prototypes,
                "catalog_only": runtime.catalog_only,
                "professions": professions,
            }))?
        );
        return Ok(());
    }

    println!(
        "目录记录（含连招预设） {}/{} 项 · 主动 {} / 被动 {} · 可进入试炼 {} / 控制原型 {} / 仅目录 {}",
        selected.len(),
        stats.skills,
        selected
            .iter()
            .filter(|s| s.kind == SkillKind::Active)
            .count(),
        selected
            .iter()
            .filter(|s| s.kind == SkillKind::Passive)
            .count(),
        runtime.playable_slice,
        runtime.control_prototypes,
        runtime.catalog_only
    );
    for profession in &catalog.professions {
        let rows: Vec<_> = selected
            .iter()
            .copied()
            .filter(|skill| skill.job == profession.job && skill.branch == profession.branch)
            .collect();
        if rows.is_empty() {
            continue;
        }
        println!(
            "\n[{}] job={} branch={} slug={} · {} 项",
            profession.name,
            profession.job,
            profession.branch,
            profession.slug,
            rows.len()
        );
        for skill in rows {
            println!(
                "  {:<9} {:<14} / {:<30} {:<7} Lv{:>2}/{:<2}  {}",
                skill.key().to_string(),
                skill.name,
                skill.original,
                skill.kind.as_str(),
                skill
                    .learned_level()
                    .map_or_else(|| "?".to_owned(), |n| n.to_string()),
                skill.maximum,
                skill.runtime_availability().as_str()
            );
        }
    }
    Ok(())
}

fn show_skill(
    key: Option<&str>,
    job: Option<u32>,
    branch: Option<u32>,
    id: Option<u32>,
    json: bool,
) -> Result<()> {
    let catalog = six_profession_catalog();
    let parsed = match (key, job, branch, id) {
        (Some(key), None, None, None) => key
            .parse::<SkillKey>()
            .map_err(|error| anyhow::anyhow!("{error}"))?,
        (None, Some(job), Some(branch), Some(id)) => SkillKey::new(job, branch, id),
        _ => {
            anyhow::bail!("use either `--key job:branch:id` or all of `--job`, `--branch`, `--id`")
        }
    };
    let skill = catalog
        .find(parsed)
        .with_context(|| format!("skill {parsed} is not in the catalog"))?;
    let profession = catalog
        .profession(skill.job, skill.branch)
        .context("profession missing for catalog skill")?;
    let implementation = skill.implementation();
    if json {
        let mut value = serde_json::to_value(skill)?;
        let object = value
            .as_object_mut()
            .context("serialized skill record is not an object")?;
        object.insert("key".to_owned(), serde_json::json!(skill.key().to_string()));
        object.insert(
            "learned_level".into(),
            serde_json::json!(skill.learned_level()),
        );
        object.insert("source".into(), serde_json::json!(skill.source()));
        object.insert(
            "runtime".to_owned(),
            serde_json::json!({
                "availability": implementation.availability.as_str(),
                "label": implementation.availability.label_zh(),
                "detail": implementation.detail,
                "playable": implementation.availability == dnf_skills::RuntimeAvailability::PlayableSlice,
            }),
        );
        println!("{}", serde_json::to_string_pretty(&value)?);
        return Ok(());
    }
    println!("{}  {} / {}", skill.key(), skill.name, skill.original);
    println!(
        "职业: {}  (job={} branch={} slug={})",
        profession.name, profession.job, profession.branch, profession.slug
    );
    println!(
        "类型: {}（{}） · 等级 {}/{} · 动作槽 {}",
        skill.kind.label_zh(),
        skill.kind_source.label_zh(),
        skill
            .learned_level()
            .map_or_else(|| "未确认".to_owned(), |n| n.to_string()),
        skill.maximum,
        skill
            .action
            .map(|value| value.to_string())
            .unwrap_or_else(|| "无".to_owned())
    );
    println!(
        "冷却: {} ms · 消耗: {} · 窗口: {}",
        skill
            .cooldown
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" → "),
        skill
            .cost
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(" → "),
        skill
            .window_ms
            .map(|value| format!("{value} ms"))
            .unwrap_or_else(|| "未记录".to_owned())
    );
    println!("对象: {:?}", skill.objects);
    println!(
        "来源 {} · {} · {}",
        skill.path,
        skill.source(),
        skill.cases_schema.label_zh()
    );
    if skill.cases_schema == dnf_skills::CaseSchema::Scenarios {
        println!(
            "演示场景 {} 条，{}",
            skill.scenario_count(),
            skill.scenario_names().join("、")
        );
    } else if skill.is_legacy() {
        println!("旧 cases: 结构不同的旧格式，完整内容已保存在目录条目中");
    }
    if let Some(hashes) = &skill.hashes {
        println!("旧验收状态 {}", skill.legacy_status);
        println!("manifest 摘要 {}", hashes.manifest_sha256);
    }
    println!(
        "Rust 运行状态: {} [{}]",
        implementation.availability.label_zh(),
        implementation.availability.as_str()
    );
    println!("  {}", implementation.detail);
    Ok(())
}

// Preserve the legacy export and roster checks, including their full keys.
// The chain editor is a preset entry and is counted separately in reports.
fn is_preset(skill: &SkillRecord) -> bool {
    skill
        .path
        .eq_ignore_ascii_case("skill/common/skillpresettype1.skl")
}

fn verify_skills(json: bool) -> Result<()> {
    let catalog = six_profession_catalog();
    let stats = catalog
        .validate()
        .map_err(|error| anyhow::anyhow!("catalog validation failed: {error}"))?;
    let presets = catalog.skills().filter(|s| is_preset(s)).count();
    let skill_keys = stats.skills - presets;
    let actual = RuntimeStats::count(catalog.skills().filter(|s| !is_preset(s)));
    let runtime = RuntimeStats::count(catalog.skills());
    let roster = six_profession_roster();
    anyhow::ensure!(
        roster.len() == catalog.professions.len(),
        "roster profession count differs"
    );
    for (profession, catalog_profession) in roster.iter().zip(&catalog.professions) {
        anyhow::ensure!(
            profession.job == catalog_profession.job
                && profession.branch == catalog_profession.branch
                && profession.slug == catalog_profession.slug
                && profession.skills.len() == catalog_profession.skills.len(),
            "roster/profession mismatch for {}",
            catalog_profession.slug
        );
        for (entry, skill) in profession.skills.iter().zip(&catalog_profession.skills) {
            anyhow::ensure!(
                entry.id == skill.skill
                    && entry.name == skill.name
                    && entry.path == skill.path
                    && entry.kind.as_deref() == Some(skill.kind.as_str()),
                "roster/catalog mismatch for {}",
                skill.key()
            );
        }
    }
    let legacy = dnf_skills::catalog::legacy_catalog().stats();
    let legacy_cases = catalog
        .skills()
        .filter(|s| s.is_legacy() && s.scenario_count() == 0)
        .count();
    let extra_trials = catalog
        .skills()
        .filter(|s| !s.is_legacy() && dnf_skills::registry::registered(s.key()).is_some())
        .count();
    for s in catalog.skills().filter(|s| !s.is_legacy()) {
        let runnable = dnf_skills::registry::registered(s.key()).is_some();
        anyhow::ensure!(
            s.job != 10 && s.hashes.is_none(),
            "invalid source for {}",
            s.key()
        );
        anyhow::ensure!(
            runnable == (s.scenario_count() > 0) && s.controls().tags.len() == s.scenario_count(),
            "registration and trial input mismatch for {}",
            s.key()
        );
    }
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({
                "ok": true,
                "professions": stats.professions,
                "skills": stats.skills,
                "skill_keys": skill_keys,
                "trial_skill_keys": actual.playable_slice,
                "catalog_only_skill_keys": actual.catalog_only,
                "chain_presets": presets,
                "active": stats.active,
                "passive": stats.passive,
                "scenarios": stats.scenarios,
                "legacy_case_files": legacy_cases,
                "legacy_skills": legacy.skills,
                "legacy_scenarios": legacy.scenarios,
                "additional_skills": stats.skills - legacy.skills,
                "additional_trials": extra_trials,
                "playable_slice": runtime.playable_slice,
                "control_prototypes": runtime.control_prototypes,
                "catalog_only": runtime.catalog_only,
            }))?
        );
    } else {
        println!(
            "Skill keys excluding chain presets: {} trial / {} catalog-only",
            actual.playable_slice, actual.catalog_only
        );
        println!(
            "SKILLS CATALOG OK: {} professions / {} entries ({skill_keys} skill keys, {presets} chain presets) / {} active, {} passive / {} uniform scenarios + {} legacy case files / 6 source hashes per legacy skill / {} trial entries + {} control prototypes + {} catalog-only / {extra_trials} additional trials",
            stats.professions,
            stats.skills,
            stats.active,
            stats.passive,
            stats.scenarios,
            legacy_cases,
            runtime.playable_slice,
            runtime.control_prototypes,
            runtime.catalog_only
        );
    }
    Ok(())
}

fn compare_practice(
    root: Option<&std::path::Path>,
    practice: &std::path::Path,
    variant: u8,
    until_ms: f64,
) -> Result<()> {
    let text = std::fs::read_to_string(practice)
        .with_context(|| format!("read practice {}", practice.display()))?;
    let value: serde_json::Value = serde_json::from_str(&text)?;
    let takes = value["takes"]
        .as_array()
        .context("practice.json missing takes array")?;
    let take = takes
        .iter()
        .find(|take| take["variant"].as_u64() == Some(u64::from(variant)))
        .with_context(|| format!("practice take for variant {variant} not found"))?;
    let old_events = take["events"]
        .as_array()
        .context("practice take missing events array")?;
    let scripts = scene_scripts(root)?;
    let mut trial = dnf_skills::BloodSwordTrial::from_scripts_with_variant_hp(
        &scripts, 100.0, 1, variant, 10_000.0,
    )?;
    trial.run_until(dnf_core::Tick((until_ms * 2.0).round() as u64));

    let old_rows = |kind: &str| -> Vec<(f64, String)> {
        old_events
            .iter()
            .filter(|event| event["kind"] == kind)
            .filter_map(|event| {
                Some((
                    event["time"].as_f64()?,
                    event["key"].as_str().unwrap_or("").to_string(),
                ))
            })
            .collect()
    };
    let old_writes = old_rows("write");
    let old_voices = old_rows("voice");
    let old_ends: Vec<f64> = old_events
        .iter()
        .filter(|event| event["kind"] == "end")
        .filter_map(|event| event["time"].as_f64())
        .collect();
    let new_writes: Vec<(f64, String)> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            dnf_sim::SimEventKind::Write { key, .. } => {
                Some((dnf_sim::ticks_to_ms(event.tick), key.clone()))
            }
            _ => None,
        })
        .collect();
    let new_voices: Vec<(f64, String)> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            dnf_sim::SimEventKind::Sound { key, .. } => {
                Some((dnf_sim::ticks_to_ms(event.tick), key.clone()))
            }
            _ => None,
        })
        .collect();
    let new_ends: Vec<f64> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            dnf_sim::SimEventKind::CastEnd => Some(dnf_sim::ticks_to_ms(event.tick)),
            _ => None,
        })
        .collect();
    let short = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();
    let old_motions: Vec<(f64, String)> = old_events
        .iter()
        .filter(|event| event["kind"] == "motion")
        .filter_map(|event| Some((event["time"].as_f64()?, short(event["path"].as_str()?))))
        .collect();
    let new_motions: Vec<(f64, String)> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            dnf_sim::SimEventKind::Phase { path, .. } => {
                Some((dnf_sim::ticks_to_ms(event.tick), short(path)))
            }
            _ => None,
        })
        .collect();
    let old_fx: Vec<(f64, String)> = old_events
        .iter()
        .filter(|event| event["kind"] == "fxCreate")
        .filter_map(|event| Some((event["time"].as_f64()?, short(event["path"].as_str()?))))
        .collect();
    let new_fx: Vec<(f64, String)> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            dnf_sim::SimEventKind::EffectSpawn { path, .. } => {
                Some((dnf_sim::ticks_to_ms(event.tick), short(path)))
            }
            _ => None,
        })
        .collect();
    let old_first: Vec<f64> = old_events
        .iter()
        .filter(|event| event["kind"] == "firstUpdate")
        .filter_map(|event| event["time"].as_f64())
        .collect();
    let new_first: Vec<f64> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            dnf_sim::SimEventKind::ObjectFirstUpdate { .. } => {
                Some(dnf_sim::ticks_to_ms(event.tick))
            }
            _ => None,
        })
        .collect();
    let old_register: Vec<f64> = old_events
        .iter()
        .filter(|event| event["kind"] == "register")
        .filter_map(|event| event["time"].as_f64())
        .collect();
    let new_spawn: Vec<f64> = trial
        .events()
        .iter()
        .filter_map(|event| match &event.kind {
            dnf_sim::SimEventKind::ObjectSpawn { .. } => Some(dnf_sim::ticks_to_ms(event.tick)),
            _ => None,
        })
        .collect();

    let mut ok = true;
    if old_writes.len() != new_writes.len()
        || old_writes
            .iter()
            .zip(&new_writes)
            .any(|(a, b)| (a.0 - b.0).abs() > 1e-6 || a.1 != b.1)
    {
        ok = false;
        println!("writes differ:\n  old={old_writes:?}\n  new={new_writes:?}");
    }
    if old_voices.len() != new_voices.len()
        || old_voices
            .iter()
            .zip(&new_voices)
            .any(|(a, b)| (a.0 - b.0).abs() > 1e-6 || a.1 != b.1)
    {
        ok = false;
        println!("voices differ:\n  old={old_voices:?}\n  new={new_voices:?}");
    }
    if old_ends.len() != new_ends.len()
        || old_ends
            .iter()
            .zip(&new_ends)
            .any(|(a, b)| (a - b).abs() > 1e-6)
    {
        ok = false;
        println!("CastEnd differs: old={old_ends:?} new={new_ends:?}");
    }
    for (label, old, new) in [
        ("motion", &old_motions, &new_motions),
        ("fx", &old_fx, &new_fx),
    ] {
        if old.len() != new.len()
            || old
                .iter()
                .zip(new.iter())
                .any(|(a, b)| (a.0 - b.0).abs() > 1e-6 || a.1 != b.1)
        {
            ok = false;
            println!("{label} differs:\n  old={old:?}\n  new={new:?}");
        }
    }
    if old_first.len() != new_first.len()
        || old_first
            .iter()
            .zip(&new_first)
            .any(|(a, b)| (a - b).abs() > 1e-6)
    {
        ok = false;
        println!("firstUpdate differs: old={old_first:?} new={new_first:?}");
    }
    if old_register.len() != new_spawn.len()
        || old_register
            .iter()
            .zip(&new_spawn)
            .any(|(a, b)| (a - b).abs() > 1e-6)
    {
        ok = false;
        println!("ObjectSpawn/register differs: old={old_register:?} new={new_spawn:?}");
    }
    if !ok {
        anyhow::bail!("practice comparison FAILED for variant {variant}");
    }
    println!(
        "PASS variant={variant} writes={} voices={} motions={} fx={} spawn={} firstUpdate={} cast_end={}",
        new_writes.len(),
        new_voices.len(),
        new_motions.len(),
        new_fx.len(),
        new_spawn.len(),
        new_first.len(),
        new_ends.first().copied().unwrap_or(-1.0)
    );
    Ok(())
}

fn trace_event_json(event: &dnf_sim::SimEvent) -> serde_json::Value {
    use dnf_sim::SimEventKind as K;
    use serde_json::json;
    let time_ms = dnf_sim::ticks_to_ms(event.tick);
    match &event.kind {
        K::CastBegin { skill } => json!({"time_ms": time_ms, "kind": "CastBegin", "skill": skill}),
        K::Phase { entity, path } => {
            json!({"time_ms": time_ms, "kind": "Phase", "entity": format!("{entity:?}"), "path": path})
        }
        K::Sound { entity, key } => {
            json!({"time_ms": time_ms, "kind": "Sound", "entity": format!("{entity:?}"), "key": key})
        }
        K::Hit {
            source,
            target,
            key,
        } => json!({"time_ms": time_ms, "kind": "Hit",
            "source": format!("{source:?}"), "target": format!("{target:?}"), "key": key}),
        K::Write {
            source,
            target,
            key,
            amount,
        } => json!({"time_ms": time_ms, "kind": "Write",
            "source": format!("{source:?}"), "target": format!("{target:?}"), "key": key, "amount": amount}),
        K::ObjectSpawn { entity, object } => json!({"time_ms": time_ms, "kind": "ObjectSpawn",
            "entity": format!("{entity:?}"), "object": object}),
        K::ObjectFirstUpdate { entity, object } => json!({"time_ms": time_ms,
            "kind": "ObjectFirstUpdate", "entity": format!("{entity:?}"), "object": object}),
        K::EffectSpawn { entity, path } => json!({"time_ms": time_ms, "kind": "EffectSpawn",
            "entity": format!("{entity:?}"), "path": path}),
        K::CastEnd => json!({"time_ms": time_ms, "kind": "CastEnd"}),
    }
}

fn inspect_library(root: Option<&std::path::Path>) -> Result<()> {
    let library = library_at(root)?;
    println!(
        "library image_npks={} sound_npks={} indexed_images={}",
        library.image_archive_count(),
        library.sound_archive_count(),
        library.image_count()
    );
    let img = library.open_img("Character/Swordman/Effect/BloodSword/BloodB.img")?;
    let frame = img.render_frame(0, 0)?;
    println!(
        "sample BloodB.img frame=0 canvas={}x{} rgba_bytes={}",
        frame.width,
        frame.height,
        frame.rgba.len()
    );
    Ok(())
}

fn inspect_scripts(root: Option<&std::path::Path>) -> Result<()> {
    let set = if let Some(root) = root {
        ScriptSet::load_dir(root).with_context(|| format!("load {}", root.display()))?
    } else {
        let jobs = ScriptSet::embedded_professions()?;
        println!(
            "professions bindings={} motions={} layers={} attacks={} objects={} sounds={}",
            jobs.skills.len(),
            jobs.count(ScriptKind::Motion),
            jobs.count(ScriptKind::Layer),
            jobs.attacks.len(),
            jobs.objects.len(),
            jobs.sounds.len(),
        );
        ScriptSet::embedded_scene()?
    };
    let frames: usize = set.motions.values().map(|m| m.frames.len()).sum();
    let layers: usize = set.motions.values().map(|m| m.layers.len()).sum();
    let attack_properties: usize = set.attacks.values().map(|a| a.properties.len()).sum();
    println!(
        "scripts motions={} frames={frames} layers={layers} attacks={} attack_properties={attack_properties}",
        set.motions.len(),
        set.attacks.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scripts_and_trials_default_to_the_embedded_sets() {
        for command in ["scripts", "verify-trials", "trace"] {
            let cli = Cli::try_parse_from(["dnf-parity", command]).unwrap();
            assert!(matches!(
                cli.command,
                Some(Command::Scripts { root: None })
                    | Some(Command::VerifyTrials { root: None, .. })
                    | Some(Command::Trace { root: None, .. })
            ));
        }
        let cli = Cli::try_parse_from(["dnf-parity", "verify-trials", "--root", "legacy"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::VerifyTrials { root: Some(path), .. }) if path == std::path::Path::new("legacy")
        ));
    }

    #[test]
    fn explicit_npk_root_overrides_saved_directories() {
        let root = std::path::Path::new("local-npks");
        assert_eq!(pack_dirs(Some(root)).unwrap(), PackDirs::defaults(root));
    }

    #[test]
    fn preset_compatibility_records_are_not_extra_skill_keys() {
        let catalog = six_profession_catalog();
        assert_eq!(catalog.skills().filter(|s| is_preset(s)).count(), 67);
        // 26 job actives, Backstep, seven job passives and two shared passives.
        let infighter = catalog.profession(14, 5).unwrap();
        assert_eq!(infighter.skills.len(), 26 + 1 + 7 + 2);
        assert!(infighter.skills.iter().all(|s| !is_preset(s)));
        assert_eq!(
            catalog.skills().filter(|s| !is_preset(s)).count(),
            3468 + infighter.skills.len()
        );
    }
}
