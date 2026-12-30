//! The imported six classes have weapon-indexed costumes and a shared skill
//! slot for ground poses. The 115us additions have branch-indexed costumes
//! and CHR bindings on the selected skill.
use super::*;
use dnf_runtime::Media;
use dnf_skills::catalog::legacy_catalog;

pub(super) fn imported(key: SkillKey) -> bool {
    legacy_catalog().profession(key.job, key.branch).is_some()
}

pub(in crate::app) fn costume<'a>(
    scripts: &'a ScriptSet,
    key: SkillKey,
    weapon: &str,
) -> Option<&'a CharacterScript> {
    if imported(key) {
        return scripts
            .character(&format!("training.{weapon}"))
            .filter(|c| c.job == key.job)
            .or_else(|| {
                scripts.character(if key.job == 1 {
                    "training.glove"
                } else {
                    "training.katana"
                })
            });
    }
    // A stale weapon override in a scenario must never select another
    // branch's costume, including glove for the new female fighter branches.
    let id = format!("training.job{}.{}", key.job, key.branch);
    let training = scripts.character(&id).filter(|c| c.job == key.job)?;
    // Neither the base Dark Knight nor the fifth female Gunner has a
    // matching 7142 costume row. Never substitute an adjacent branch.
    if matches!((key.job, key.branch), (9, 0) | (5, 5)) {
        return Some(training);
    }
    let preset = format!("trial7142.job{}.{}", key.job, key.branch);
    scripts
        .character(&preset)
        .filter(|c| {
            c.job == key.job
                && c.id == preset
                && c.outfit.as_deref() == Some("trial7142")
                && c.weapon == training.weapon
                && c.body_pattern == training.body_pattern
                && !c.layers.is_empty()
        })
        .or(Some(training))
}

pub(in crate::app) fn ground(
    media: &Media,
    key: SkillKey,
    gait: Gait,
    rest: bool,
    thirst: bool,
) -> Option<&MotionScript> {
    let legacy = imported(key);
    let action = match gait {
        Gait::Walk => "move",
        Gait::Run if (key.job, key.branch) == (1, 2) => "character/fighter/animation/dash.ani",
        Gait::Run => "dash",
        Gait::Idle if (key.job, key.branch) == (0, 3) && thirst => {
            "character/swordman/animation/staysacrifice.ani"
        }
        Gait::Idle if rest => "rest",
        Gait::Idle => "idle",
    };
    if legacy {
        let key = key.profession().skill(5);
        return media
            .resolve(key, action)
            .or_else(|| media.resolve(key, "idle"));
    }

    // Media::resolve also searches skill effects by filename. A summon may
    // have its own move.ani or dash.ani, so require an explicit body binding.
    // The 7142 idle bindings also preserve preset-specific waiting poses.
    let poses = &media.scripts.skills.get(&key)?.motions;
    let path = poses.get(action).or_else(|| match action {
        "rest" => poses.get("idle"),
        _ => None,
    })?;
    media.scripts.motion(path)
}
