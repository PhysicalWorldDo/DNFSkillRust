//! Lossless recording of the room canvas supplied to the native viewport.

mod gpu;

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};
use dnf_runtime::{Scenario, Session};
use serde::Deserialize;

use super::{LabApp, PREVIEW_HEIGHT, PREVIEW_WIDTH, camera, scene::RecordedScene};

#[derive(Deserialize)]
struct Capture {
    scenario: Scenario,
    room_ms: f64,
    canvas: Option<[u32; 2]>,
    camera_pan: Option<[i32; 2]>,
    #[serde(default)]
    trial_camera: bool,
    #[serde(default)]
    continue_camera: bool,
    trial_center_x: Option<f64>,
    times_100ns: Vec<i64>,
    output: PathBuf,
    report: PathBuf,
    #[serde(default)]
    compact: bool,
    #[serde(default)]
    reuse_unchanged: bool,
}

// RGA3 stores runs of RGBA pixels in canvas order. Retain the timestamp even
// for a fully unchanged frame. The first frame is a complete, single run.
fn changed_runs(
    data: &[u8],
    previous: Option<&[u8]>,
    pitch: usize,
    runs: &mut Vec<(usize, usize)>,
) {
    runs.clear();
    let Some(old) = previous else {
        runs.push((0, data.len()));
        return;
    };
    for (row, (now, before)) in data.chunks(pitch).zip(old.chunks(pitch)).enumerate() {
        if now == before {
            continue;
        }
        for (block, (pixels, last)) in now.chunks(64).zip(before.chunks(64)).enumerate() {
            if pixels == last {
                continue;
            }
            let start = row * pitch + block * 64;
            if let Some((_, end)) = runs.last_mut()
                && *end == start
            {
                *end += pixels.len();
            } else {
                runs.push((start, start + pixels.len()));
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Requests {
    One(Box<Capture>),
    Batch(Vec<Capture>),
}

impl Capture {
    fn size(&self) -> [u32; 2] {
        self.canvas.unwrap_or([PREVIEW_WIDTH, PREVIEW_HEIGHT])
    }

    fn validate(&self) -> Result<()> {
        let [width, height] = self.size();
        ensure!(
            (320..=3840).contains(&width) && height == (width * 9 + 8) / 16,
            "房间录像需要16:9画布，宽度须在320至3840之间"
        );
        ensure!(
            !self.trial_camera || self.camera_pan.is_none(),
            "trial_camera 和 camera_pan 不能同时使用"
        );
        ensure!(
            !self.continue_camera || self.trial_camera,
            "continue_camera 仅适用于 trial_camera"
        );
        if let Some(center) = self.trial_center_x {
            ensure!(
                self.trial_camera && !self.continue_camera,
                "初始镜头中心只适用于新开的试玩镜头"
            );
            ensure!(
                center.is_finite() && center == dnf_sim::world::edge(center),
                "初始镜头中心超出房间范围"
            );
        }
        ensure!(
            self.room_ms.is_finite()
                && !self.times_100ns.is_empty()
                && self
                    .times_100ns
                    .iter()
                    .all(|t| t.abs_diff(0) <= 900_000_000)
                && self.times_100ns.windows(2).all(|pair| pair[0] < pair[1]),
            "帧时刻须严格递增并位于 ±90 秒内"
        );
        ensure!(
            self.output.is_absolute() && self.report.is_absolute(),
            "请指定绝对输出路径"
        );
        Ok(())
    }
}

impl LabApp {
    pub fn capture(config_path: &Path) -> Result<()> {
        let requests: Requests = serde_json::from_slice(&fs::read(config_path)?)?;
        let list = match requests {
            Requests::One(config) => vec![*config],
            Requests::Batch(list) => list,
        };
        ensure!(!list.is_empty(), "缺少录制任务");
        let mut destinations = std::collections::BTreeSet::new();
        for config in &list {
            config.validate()?;
            for path in [&config.output, &config.report] {
                ensure!(
                    destinations.insert(path) && !path.try_exists()?,
                    "输出文件已存在或重复 {}",
                    path.display()
                );
            }
        }

        let dirs = dnf_assets::pack_settings::configured()?;
        let mut trial = camera::Trial::default();
        let mut jobs = list.into_iter().peekable();
        while let Some(next) = jobs.peek() {
            let size = next.size();
            let mut app = Self::load_canvas(true, false, &dirs, size)?;
            let mut gpu = gpu::Readback::configured(size)?;
            while let Some(config) = jobs.next_if(|c| c.size() == size) {
                Self::record(&mut app, config, &mut trial, gpu.as_mut())?;
            }
            if let Some(gpu) = gpu {
                gpu.finish()?;
            }
        }
        Ok(())
    }

    fn record(
        app: &mut Self,
        config: Capture,
        trial: &mut camera::Trial,
        mut gpu: Option<&mut gpu::Readback>,
    ) -> Result<()> {
        // Only the camera center may continue across adjacent requests.
        // The world, clock, random stream and draw cache are always fresh.
        let follow = trial.begin(
            config.scenario.key,
            config.trial_camera,
            config.continue_camera,
        );
        if let Some(center) = config.trial_center_x {
            trial.start_at(center);
        }
        app.practice.session = Session::new(app.practice.session.media().clone(), config.scenario)?;
        app.practice.damage = Default::default();
        app.freeze_room_clock = true;
        app.room_time_offset_ms = config.room_ms;
        let fixed = config
            .camera_pan
            .map(|pan| camera::Pan::recorded(&app.room, pan))
            .transpose()?;

        let mut writer = BufWriter::with_capacity(
            1024 * 1024,
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&config.output)?,
        );
        writer.write_all(if config.compact { b"RGA3" } else { b"RGA2" })?;
        let [width, height] = app.room.canvas;
        writer.write_all(&width.to_le_bytes())?;
        writer.write_all(&height.to_le_bytes())?;
        let pitch = width as usize * 4;
        let mut previous: Option<std::sync::Arc<dnf_render::RgbaCanvas>> = None;
        let mut changed = Vec::with_capacity(height as usize);
        let mut runs = Vec::new();
        let mut cache = config.reuse_unchanged.then(RecordedScene::default);
        let mut warnings = BTreeMap::new();
        for &time in &config.times_100ns {
            let session = &mut app.practice.session;
            let camera = if follow {
                if time >= 0 {
                    trial.play_to(session, time as f64 / 10_000.);
                }
                Some(trial.session_pan(&app.room, session))
            } else {
                if time >= 0 {
                    session.play_to(time as f64 / 10_000.);
                }
                fixed
            };
            app.practice.damage.sync(session);
            if let Some(gpu) = gpu.as_deref_mut() {
                gpu.draw(app, camera, cache.as_mut(), time)?;
            } else {
                app.draw_recorded(camera, cache.as_mut());
            }
            if let Some(warning) = &app.scene_warning {
                *warnings.entry(warning.clone()).or_insert(0) += 1;
            }
            writer.write_all(&time.to_le_bytes())?;
            if previous
                .as_ref()
                .is_some_and(|last| std::sync::Arc::ptr_eq(last, &app.preview))
            {
                writer.write_all(&0_u32.to_le_bytes())?;
                continue;
            }
            let old = previous.as_ref().map(|last| last.rgba.as_slice());
            ensure!(
                app.preview.width == width && app.preview.height == height,
                "录制画布尺寸不一致"
            );
            let rgba = &app.preview.rgba;
            if config.compact {
                changed_runs(rgba, old, pitch, &mut runs);
                writer.write_all(&(runs.len() as u32).to_le_bytes())?;
                for &(start, end) in &runs {
                    writer.write_all(&((start / 4) as u32).to_le_bytes())?;
                    writer.write_all(&(((end - start) / 4) as u32).to_le_bytes())?;
                    writer.write_all(&rgba[start..end])?;
                }
            } else {
                changed.clear();
                for (index, pixels) in rgba.chunks_exact(pitch).enumerate() {
                    if old.is_none_or(|last| pixels != &last[index * pitch..(index + 1) * pitch]) {
                        changed.push(index as u32);
                    }
                }
                writer.write_all(&(changed.len() as u32).to_le_bytes())?;
                for &index in &changed {
                    writer.write_all(&index.to_le_bytes())?;
                    let offset = index as usize * pitch;
                    writer.write_all(&rgba[offset..offset + pitch])?;
                }
            }
            previous = Some(app.preview.clone());
        }
        writer.flush().context("写入房间帧")?;
        let report = serde_json::json!({
            "frames": config.times_100ns.len(),
            "canvas": [width, height],
            "renderWarnings": warnings,
            "session": app.practice.session.report(),
        });
        serde_json::to_writer_pretty(
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(config.report)?,
            &report,
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Capture, changed_runs};

    #[test]
    fn explicit_canvas_must_keep_the_room_projection_and_fit_the_readback() {
        let root = std::env::current_dir().unwrap();
        let parse = |size: [u32; 2]| {
            serde_json::from_value::<Capture>(serde_json::json!({
                "scenario": {"key":"14:5:309", "options":{}, "inputs":[], "until":1.},
                "room_ms":0., "times_100ns":[0], "canvas":size,
                "output":root.join("image.rga"), "report":root.join("report.json")
            }))
            .unwrap()
            .validate()
            .is_ok()
        };
        assert!(parse([1700, 956]));
        assert!(parse([2560, 1440]));
        assert!(!parse([0, 0]));
        assert!(!parse([2560, 956]));
        assert!(!parse([u32::MAX, u32::MAX]));
    }

    #[test]
    fn capture_accepts_the_65_second_hellbenter_timeout_and_tail() {
        let root = std::env::current_dir().unwrap();
        let mut config: Capture = serde_json::from_value(serde_json::json!({
            "scenario": {"key":"0:3:85", "options":{}, "inputs":[], "until": 71000.},
            "room_ms":0., "times_100ns":[653500000,700000000],
            "output":root.join("image.rga"), "report":root.join("report.json")
        }))
        .unwrap();
        config.validate().unwrap();
        config.times_100ns.push(900_000_001);
        assert!(config.validate().is_err());
    }

    #[test]
    fn fixed_capture_is_the_default_and_mixing_modes_is_rejected() {
        let root = std::env::current_dir().unwrap();
        let mut config: Capture = serde_json::from_value(serde_json::json!({
            "scenario": {"key":"1:1:12", "options":{}, "inputs":[], "until": 1.},
            "room_ms":0., "times_100ns":[-1,0,1], "camera_pan":[-238,0],
            "output":root.join("image.rga"), "report":root.join("report.json")
        }))
        .unwrap();
        assert!(!config.trial_camera && !config.continue_camera);
        config.validate().unwrap();
        config.continue_camera = true;
        assert!(config.validate().is_err());
        config.trial_camera = true;
        assert!(config.validate().is_err());
        config.camera_pan = None;
        config.validate().unwrap();
        config.trial_center_x = Some(603.);
        assert!(config.validate().is_err());
        config.continue_camera = false;
        config.validate().unwrap();
        config.trial_camera = false;
        assert!(config.validate().is_err());
        config.trial_camera = true;
        for x in [f64::NAN, f64::INFINITY, -100., 1800.] {
            config.trial_center_x = Some(x);
            assert!(config.validate().is_err());
        }
    }

    #[test]
    fn compact_runs_preserve_every_channel_across_rows_and_block_tails() {
        let pitch = 19 * 4;
        let old = vec![50; pitch * 3];
        let mut next = old.clone();
        let mut runs = vec![];
        changed_runs(&next, None, pitch, &mut runs);
        assert_eq!(runs, [(0, next.len())]);
        changed_runs(&next, Some(&old), pitch, &mut runs);
        assert!(runs.is_empty());
        for pos in [pitch - 1, pitch, pitch + 2, 3 * pitch - 4] {
            next[pos] += 1;
        }
        changed_runs(&next, Some(&old), pitch, &mut runs);
        assert_eq!(runs, [(64, pitch + 64), (2 * pitch + 64, 3 * pitch)]);
        let mut restored = old;
        for (start, end) in runs {
            restored[start..end].copy_from_slice(&next[start..end]);
        }
        assert_eq!(next, restored);
    }
}
