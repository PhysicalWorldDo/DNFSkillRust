//! A silent device-side check of the real practice consumer. The reference
//! takes exactly the same resolved voice events through the same mixer. This
//! isolates scheduling, reset and mute mistakes without claiming CN parity.
use super::*;
use dnf_audio::{ActiveCues, Cue};
use serde_json::json;
use std::{fs::File, io::Write, path::Path};

mod cannon;
mod grab;
mod handoff;
mod keys;
mod late;
mod markers;
mod release;
mod side;
mod storm;
mod whirl;

const RATE: usize = 48_000;
const FRAMES_PER_MS: usize = RATE / 1000;

fn fixture() -> Option<Practice> {
    let root = resource_root();
    let dirs = PackDirs::defaults(&root);
    if !have_test_packs(&root) || !dirs.sounds.join("sounds_char_priest_f_cn115.npk").is_file() {
        assert!(
            std::env::var_os("DNF_LAB_AUDIO_AUDIT_DIR").is_none(),
            "missing CN packs"
        );
        return None;
    }
    Some(Practice::load(&root, SkillKey::new(14, 5, 309), 1).unwrap())
}

fn offline() -> (AudioEngine, impl Iterator<Item = [f32; 2]>) {
    AudioEngine::offline_stereo((RATE as u32).try_into().unwrap())
}

#[test]
fn infighter_mute_and_restart_clear_long_effects() {
    let Some(mut game) = fixture() else { return };
    let resources = game.resources.clone();
    for mute in [false, true] {
        let (engine, mut mix) = offline();
        game.muted = false;
        game.restart(true).unwrap();
        game.session.play_to(80.);
        game.consume(Some(&resources), Some(&engine));
        assert!(
            mix.by_ref()
                .take(RATE / 10)
                .flatten()
                .any(|sample| sample.abs() > 0.001)
        );
        if mute {
            game.muted = true;
            game.session.play_to(game.session.scene().until);
            game.consume(Some(&resources), Some(&engine));
        } else {
            game.restart(false).unwrap();
        }
        // Rodio applies stop requests every 5 ms.
        assert!(
            mix.skip(RATE / 100)
                .take(RATE / 5)
                .all(|frame| frame == [0.; 2])
        );
    }
}

#[test]
fn infighter_audio_matches_the_resolved_cues_in_the_cn_vp_and_awakening_demos() {
    run(Trial::Demo);
}

#[test]
fn infighter_audio_omits_contact_sounds_on_an_empty_stage() {
    run(Trial::Empty);
}

#[test]
fn infighter_audio_keeps_the_release_and_followup_on_one_clock() {
    run(Trial::After315);
}

#[test]
fn infighter_audio_separates_released_misses_from_released_contacts() {
    run(Trial::EmptyAfter315);
}

const EARLY: &[u32] = &[286, 287, 288, 290, 291, 292, 293, 294, 295];
const LATE: &[u32] = &[297, 298, 299, 300, 301, 307, 313];

#[test]
fn infighter_late_audio_keeps_direct_ani_lines_and_contact_only_branches() {
    for trial in [Trial::Demo, Trial::Empty] {
        run_skills(trial, LATE);
    }
}

#[test]
fn infighter_late_audio_mixes_the_released_program_after_accel_drive() {
    for trial in [Trial::After315, Trial::EmptyAfter315] {
        run_skills(trial, LATE);
    }
}

#[test]
fn infighter_early_audio_keeps_ani_sounds_on_contact_and_miss() {
    for trial in [Trial::Demo, Trial::Empty] {
        run_skills(trial, EARLY);
    }
}

#[test]
fn infighter_early_audio_overlaps_the_end_of_accel_drive() {
    for trial in [Trial::After315, Trial::EmptyAfter315] {
        run_skills(trial, EARLY);
    }
}

#[test]
fn infighter_early_audio_mixes_both_grab_programs_with_the_mechanical_goblin() {
    let Some(mut game) = fixture() else { return };
    let out = std::env::var_os("DNF_LAB_AUDIO_AUDIT_DIR").map(std::path::PathBuf::from);
    for (seed, trial) in [(0, Trial::GoblinA), (20_261_220, Trial::GoblinB)] {
        game.enter(SkillKey::new(14, 5, 291), 0, true).unwrap();
        let mut scene = game.session.scene().clone();
        scene.options["seed"] = seed.into();
        scene.options["targets"] = json!([{"id":"goblin","body":"mechanicalGoblin","dx":100}]);
        game.session = dnf_runtime::Session::new(game.session.media().clone(), scene).unwrap();
        verify(&mut game, 291, 0, trial, out.as_deref());
    }
}

#[test]
fn infighter_early_audio_replays_a_new_side_knuckle_press_during_the_drag() {
    let Some(mut game) = fixture() else { return };
    let out = std::env::var_os("DNF_LAB_AUDIO_AUDIT_DIR").map(std::path::PathBuf::from);
    // K207 and K208 hitLate. Schedule only the second key.
    for (at, up, trial) in [
        (217.5952, 279.4138, Trial::Extra),
        (205.6827, 268.2808, Trial::EmptyExtra),
    ] {
        if trial.empty() {
            game.target_type = 4;
        }
        game.enter(SkillKey::new(14, 5, 295), 0, true).unwrap();
        let mut scene = game.session.scene().clone();
        scene.inputs.extend([
            dnf_runtime::Input::new(at, "A", true),
            dnf_runtime::Input::new(up, "A", false),
        ]);
        game.session = dnf_runtime::Session::new(game.session.media().clone(), scene).unwrap();
        verify(&mut game, 295, 0, trial, out.as_deref());
    }
}

#[test]
fn infighter_audio_keeps_the_outgoing_finish_under_the_next_cast() {
    let Some(mut game) = fixture() else { return };
    let out = std::env::var_os("DNF_LAB_AUDIO_AUDIT_DIR").map(std::path::PathBuf::from);
    game.enter(SkillKey::new(14, 5, 315), 0, true).unwrap();
    verify(&mut game, 302, 0, Trial::Handoff315, out.as_deref());
}

#[test]
fn infighter_audio_releases_once_on_empty_vp1_and_uses_cast_only_for_the_next_red_punch() {
    let Some(mut game) = fixture() else { return };
    let out = std::env::var_os("DNF_LAB_AUDIO_AUDIT_DIR").map(std::path::PathBuf::from);
    game.target_type = 4;
    for (trial, last) in [(Trial::K13, 311), (Trial::K16, 309)] {
        game.enter(SkillKey::new(14, 5, 309), 1, false).unwrap();
        verify(&mut game, last, 1, trial, out.as_deref());
    }
}

#[test]
fn infighter_audio_distinguishes_passive_release_from_spending_and_awakening() {
    let Some(mut game) = fixture() else { return };
    let out = std::env::var_os("DNF_LAB_AUDIO_AUDIT_DIR").map(std::path::PathBuf::from);
    for trial in [Trial::Charged, Trial::EmptyCharged] {
        game.target_type = if trial.empty() { 4 } else { 0 };
        for (id, vp) in [(311, 1), (315, 0), (316, 0)] {
            if id == 311 && trial.empty() {
                continue;
            }
            game.enter(SkillKey::new(14, 5, id), vp, false).unwrap();
            verify(&mut game, id, vp, trial, out.as_deref());
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Trial {
    Demo,
    GoblinA,
    GoblinB,
    Extra,
    EmptyExtra,
    Empty,
    After315,
    EmptyAfter315,
    Handoff315,
    K13,
    K16,
    Charged,
    EmptyCharged,
}

impl Trial {
    fn empty(self) -> bool {
        matches!(
            self,
            Self::Empty
                | Self::EmptyAfter315
                | Self::K13
                | Self::K16
                | Self::EmptyCharged
                | Self::EmptyExtra
        )
    }

    fn after315(self) -> bool {
        matches!(self, Self::After315 | Self::EmptyAfter315)
    }

    fn after_idle(self) -> bool {
        matches!(self, Self::Charged | Self::EmptyCharged)
    }
}

fn run(trial: Trial) {
    run_skills(trial, &[302, 303, 304, 305, 308, 309, 311, 312, 315, 316]);
}

fn run_skills(trial: Trial, ids: &[u32]) {
    let Some(mut game) = fixture() else { return };
    let out = std::env::var_os("DNF_LAB_AUDIO_AUDIT_DIR").map(std::path::PathBuf::from);
    if trial.empty() {
        game.target_type = 4;
    }
    for &id in ids {
        if trial.after315() && id >= 315 {
            continue;
        }
        let dual = matches!(id, 302..=305 | 308 | 309 | 311 | 312);
        for variant in 0..if dual { 3 } else { 1 } {
            let (first, v) = if trial.after315() {
                (315, 0)
            } else {
                (id, variant)
            };
            game.enter(SkillKey::new(14, 5, first), v, true).unwrap();
            verify(&mut game, id, variant, trial, out.as_deref());
        }
    }
}

fn verify(game: &mut Practice, id: u32, vp: u32, trial: Trial, out: Option<&Path>) {
    let resources = game.resources.clone();
    let (engine, mut mix) = offline();
    let (control, mut reference) = offline();
    let mut expected = ActiveCues::default();
    let mut starts = Vec::new();
    let mut voices = Vec::new();
    let mut requests = Vec::new();
    let mut stops = Vec::new();
    let mut unresolved = Vec::new();
    let mut contacts = Vec::new();
    let mut rejected = Vec::new();
    let mut markers = markers::Markers::default();
    let mut frames = Vec::new();
    let no_target = trial.empty() && matches!((id, vp), (294, 0) | (305, 1) | (307, 0) | (311, 2));
    let until = match trial {
        Trial::Charged if id == 311 => 58_000.,
        Trial::Charged | Trial::EmptyCharged => 47_000.,
        Trial::After315 | Trial::EmptyAfter315 if id == 313 => 9300.,
        Trial::After315 | Trial::EmptyAfter315 => 7100.,
        Trial::Handoff315 => 4300.,
        Trial::K13 => 59_000.,
        Trial::K16 => 14_000.,
        _ => game.session.scene().until,
    };
    for ms in 0..=until.ceil() as usize {
        if trial.after_idle() {
            release::after_idle(game, id, vp, ms);
        } else if matches!(trial, Trial::K13 | Trial::K16) {
            release::advance(game, trial, ms);
        } else {
            game.session.play_to((ms as f64).min(until));
        }
        if trial.after315() && ms == 4100 {
            assert!(game.session.world().flag("infighterAggressive"));
            assert!(game.session.world().active().is_none());
            let started = game.session.press_skill(SkillKey::new(14, 5, id), vp);
            assert_eq!(started, !no_target, "{id}/{vp}");
        }
        if trial == Trial::Handoff315 {
            handoff::input(game, ms);
        }
        for event in game.session.events() {
            markers.observe(game, event);
            match &event.kind {
                EventKind::Begin { .. } => starts.push((event.time, event.skill.id)),
                EventKind::Accept { .. } => contacts.push(json!(event)),
                EventKind::RejectCast { .. } => rejected.push(json!(event)),
                EventKind::Missing {
                    kind_name: "voice",
                    name,
                } => panic!("missing {name} in {id}/{vp}"),
                EventKind::UnresolvedVoice { .. } => unresolved.push(json!(event)),
                EventKind::VoiceStop { actual } => {
                    let stopped = expected.stop(event.cast, actual);
                    assert_eq!(stopped, 1, "{event:?}");
                    stops.push(
                        json!({"event": event,"stopped":stopped,"output_frame":frames.len()}),
                    );
                }
                EventKind::Voice {
                    actual,
                    file,
                    pan,
                    gain,
                    duplicate_limit,
                    ..
                } => {
                    let (bytes, _) = resources
                        .find_audio(file)
                        .unwrap_or_else(|| panic!("{file}"));
                    let cue = Cue {
                        key: actual,
                        pan: *pan,
                        gain: *gain,
                        duplicate_limit: *duplicate_limit,
                    };
                    let accepted = expected
                        .play_for_cast(&control, event.cast, cue, bytes)
                        .unwrap();
                    if accepted {
                        voices.push((event.time, actual.clone()));
                    }
                    requests.push(
                        json!({"event": event,"started": accepted,"output_frame": frames.len()}),
                    );
                }
                _ => {}
            }
        }
        game.consume(Some(&resources), Some(&engine));
        frames.extend(mix.by_ref().take(FRAMES_PER_MS));
        assert!(
            frames[ms * FRAMES_PER_MS..]
                .iter()
                .copied()
                .eq(reference.by_ref().take(FRAMES_PER_MS)),
            "mix differs for {id}/{vp} at {ms} ms"
        );
    }
    // Include tails up to a second beyond the longest CN effect. Verify
    // completion in both streams instead of truncating at the last hit.
    let cursor = frames.len();
    frames.extend(mix.take(6 * RATE));
    assert!(
        frames[cursor..]
            .iter()
            .copied()
            .eq(reference.take(6 * RATE))
    );
    // The long input histories already include recovery. Keep the WAV below
    // the 60 s capture limit only after verifying its complete extra tail.
    if trial == Trial::K13 || (trial.after_idle() && id == 311) {
        assert!(frames[cursor..].iter().all(|s| *s == [0.; 2]));
        frames.truncate(cursor);
    }
    assert!(frames.ends_with(&[[0.; 2]; 480]));
    // K197-bodyS stays disabled with passive 314. The AIR192 automatic
    // dispatch skips that shortcut gate and cannot serve as a key press.
    // MISS44 and the K45/K46 empty-stage R presses never entered 311 VP2.
    // A rejected attempt must not start an opening voice or a contact cue.
    if no_target {
        if trial.after315() {
            assert!(matches!(starts.as_slice(), [(_, 315)]));
            assert!(requests.iter().all(|r| r["event"]["skill"]["id"] == 315));
        } else {
            assert!(starts.is_empty() && requests.is_empty() && voices.is_empty());
        }
        assert!(!rejected.is_empty());
        assert!(
            rejected
                .iter()
                .all(|r| r["skill"]["id"] == id && r["reason"] == "noTarget"),
            "{rejected:?}"
        );
    } else {
        assert!(
            !voices.is_empty() && starts.iter().any(|(_, skill)| *skill == id),
            "{id}/{vp}"
        );
    }
    if trial.empty() {
        assert!(contacts.is_empty(), "unexpected contact for {id}/{vp}");
        if !trial.after315() && matches!((id, vp), (309 | 311, 1)) {
            release::check(&requests, &starts, trial);
        }
    }
    if id == 291 {
        grab::check(&requests, &markers.rows, trial);
    }
    if id == 295 {
        side::check(&requests, &markers.rows, trial);
    }
    if LATE.contains(&id) && !no_target {
        late::check(id, &requests, &markers.rows, trial);
    }
    if id == 305 && !no_target {
        cannon::check(&requests, vp, trial);
    }
    if trial.after_idle() {
        release::check_after_idle(game, &requests, &starts, &contacts, id, trial);
    }
    if trial == Trial::Handoff315 {
        handoff::check(&requests, &starts);
    }
    if trial.after315() {
        let casts = requests
            .iter()
            .filter(|r| r["event"]["key"] == "R_INFIGHTER_F_TENSION_CAST")
            .count();
        // Passive 314 exempts 297 from both opening layers.
        let eligible = !no_target && matches!(id, 300 | 305 | 309 | 311 | 312 | 313);
        assert_eq!(casts, usize::from(eligible), "{id}/{vp}");
    }
    assert_eq!(stops.len(), usize::from(id == 302 && vp != 2), "{id}/{vp}");
    let pending_309 = (id, vp) == (309, 1) || trial == Trial::K13;
    assert_eq!(unresolved.len(), if pending_309 { 2 } else { 0 });
    for pending in &unresolved {
        assert!(markers.rows.iter().any(|row| {
            row["kind"] == "play sound"
                && row["tag"] == pending["key"]
                && row["cast"] == pending["cast"]
                && row["time"] == pending["time"]
        }));
    }
    for row in &markers.rows {
        // These ANI play-sound entries are concrete files or nonempty
        // groups. Optional voice slots are separate offset callbacks.
        if EARLY.contains(&id) && row["skill"] == id && row["kind"] == "play sound" {
            let count = requests
                .iter()
                .filter(|r| {
                    let e = &r["event"];
                    e["key"] == row["tag"] && e["cast"] == row["cast"] && e["time"] == row["time"]
                })
                .count();
            assert_eq!(count, 1, "unexpected cue count for {row}");
            continue;
        }
        if row["kind"] == "play sound" && row["tag"].as_str().unwrap().starts_with("INFIGHTER_F_") {
            assert!(
                requests.iter().any(|request| {
                    let e = &request["event"];
                    e["key"] == row["tag"] && e["cast"] == row["cast"] && e["time"] == row["time"]
                }),
                "missing direct cue {row}"
            );
        }
    }
    let mut peak = [0_f32; 2];
    let mut squares = [0_f64; 2];
    let mut clips = 0;
    for frame in &frames {
        for channel in 0..2 {
            let sample = frame[channel];
            assert!(sample.is_finite());
            peak[channel] = peak[channel].max(sample.abs());
            squares[channel] += f64::from(sample).powi(2);
            clips += usize::from(sample.abs() >= 1.);
        }
    }
    if no_target && !trial.after315() {
        assert_eq!(peak, [0., 0.]);
    } else {
        assert!(peak.iter().all(|&p| p > 0.001), "silent {id}/{vp}");
    }
    if let Some(dir) = out {
        let branch = match trial {
            Trial::Demo => "demo",
            Trial::GoblinA => "goblinA",
            Trial::GoblinB => "goblinB",
            Trial::Extra => "extra",
            Trial::EmptyExtra => "emptyExtra",
            Trial::Empty => "empty",
            Trial::After315 => "after315",
            Trial::EmptyAfter315 => "emptyAfter315",
            Trial::Handoff315 => "handoff315",
            Trial::K13 => "k13",
            Trial::K16 => "k16",
            Trial::Charged => "charged",
            Trial::EmptyCharged => "emptyCharged",
        };
        let stem = if trial == Trial::Demo {
            format!("rust-{id}-{vp}")
        } else {
            format!("rust-{branch}-{id}-{vp}")
        };
        let info = json!({
            "scope":"Rust offline stereo mix; no device or native client",
            "skill":id,"vp":vp,"rate":RATE,"frames":frames.len(),"peak":peak,
            "rms":squares.map(|sum| (sum/frames.len() as f64).sqrt()),"clips":clips,
            "branch":branch,"contacts":contacts,"rejected":rejected,"body_markers":markers.rows,
            "begin":starts,"voices":voices,"requests":requests,"unresolved":unresolved,
            "stops":stops
        });
        let report = File::create_new(dir.join(format!("{stem}.json"))).unwrap();
        serde_json::to_writer(report, &info).unwrap();
        save_stereo(dir.join(format!("{stem}.wav")).as_path(), &frames);
    }
}

// IEEE float preserves the unnormalised output, including any excursions
// beyond full scale. Default unit tests leave no files behind.
fn save_stereo(path: &Path, frames: &[[f32; 2]]) {
    let mut data = Vec::with_capacity(44 + 8 * frames.len());
    let bytes = u32::try_from(frames.len() * 8).unwrap();
    data.extend(b"RIFF");
    data.extend((bytes + 36).to_le_bytes());
    data.extend(b"WAVEfmt ");
    data.extend(16_u32.to_le_bytes());
    data.extend(3_u16.to_le_bytes());
    data.extend(2_u16.to_le_bytes());
    data.extend((RATE as u32).to_le_bytes());
    data.extend((8 * RATE as u32).to_le_bytes());
    data.extend(8_u16.to_le_bytes());
    data.extend(32_u16.to_le_bytes());
    data.extend(b"data");
    data.extend(bytes.to_le_bytes());
    for &sample in frames.iter().flatten() {
        data.extend(sample.to_le_bytes());
    }
    File::create_new(path).unwrap().write_all(&data).unwrap();
}
