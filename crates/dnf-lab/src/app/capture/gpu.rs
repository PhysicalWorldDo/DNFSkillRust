//! Opt-in, synchronous readback for offline recordings only.

use std::sync::{Arc, mpsc};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use dnf_render::RgbaCanvas;
use eframe::egui_wgpu::{WgpuSetupCreateNew, wgpu};

use super::{LabApp, RecordedScene, camera};
use crate::scene_gpu::{Compositor, Scene};

pub(super) struct Readback {
    device: wgpu::Device,
    queue: wgpu::Queue,
    compositor: Compositor,
    texture: wgpu::Texture,
    staging: wgpu::Buffer,
    verify: bool,
    frames: usize,
    mismatches: usize,
}

impl Readback {
    pub(super) fn configured([width, height]: [u32; 2]) -> Result<Option<Self>> {
        let verify = match std::env::var("DNF_LAB_CAPTURE_GPU").as_deref() {
            Err(std::env::VarError::NotPresent) | Ok("0" | "") => return Ok(None),
            Ok("1") => false,
            Ok("verify") => true,
            _ => bail!("DNF_LAB_CAPTURE_GPU 必须是 0、1 或 verify"),
        };
        let setup = WgpuSetupCreateNew::without_display_handle();
        let instance = wgpu::Instance::new(setup.instance_descriptor);
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: setup.power_preference,
            ..Default::default()
        }))?;
        let info = adapter.get_info();
        eprintln!("capture GPU {} {:?}", info.name, info.backend);
        ensure!(
            info.device_type != wgpu::DeviceType::Cpu,
            "无法使用硬件 GPU"
        );
        let (device, queue) =
            pollster::block_on(adapter.request_device(&(setup.device_descriptor)(&adapter)))?;
        let compositor = Compositor::new(&device, &info, width, height)
            .context("无法在此设备上创建 GPU 合成器")?;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("capture output"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let staging = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("capture readback"),
            size: u64::from(stride * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        Ok(Some(Self {
            device,
            queue,
            compositor,
            texture,
            staging,
            verify,
            frames: 0,
            mismatches: 0,
        }))
    }

    pub(super) fn draw(
        &mut self,
        app: &mut LabApp,
        camera: Option<camera::Pan>,
        cache: Option<&mut RecordedScene>,
        time: i64,
    ) -> Result<()> {
        let before = app.preview_generation;
        app.gpu_enabled = true;
        app.draw_recorded(camera, if self.verify { None } else { cache });
        let scene = app.gpu_scene.as_deref().with_context(|| {
            format!(
                "GPU 录制发生 CPU 回退，时刻 {time} × 100 ns，警告 {:?}",
                app.scene_warning
            )
        })?;
        if !self.verify && app.preview_generation == before {
            // Keep the last readback's Arc, so RGA can emit an empty delta.
            return Ok(());
        }
        let image = self.render(scene)?;
        self.frames += 1;
        if self.verify {
            // No simulation step, camera update or room clock tick between the draws.
            app.gpu_enabled = false;
            app.draw_recorded(camera, None);
            if image != *app.preview {
                self.mismatches += 1;
                let cpu = &app.preview.rgba;
                let gpu = &image.rgba;
                let (rgb, alpha, peak) = difference(cpu, gpu);
                let i = cpu
                    .iter()
                    .zip(gpu)
                    .position(|(a, b)| a != b)
                    .context("画布尺寸不一致")?
                    / 4;
                let x = i % image.width as usize;
                let y = i / image.width as usize;
                eprintln!(
                    "GPU mismatch {} variant={} t100ns={time} rgb={rgb} alpha={alpha} peak={peak} first=({x},{y}) CPU={:?} GPU={:?}",
                    app.practice.session.scene().key,
                    app.practice.session.scene().variant(),
                    &cpu[4 * i..4 * i + 4],
                    &gpu[4 * i..4 * i + 4]
                );
            }
        }
        // Always write the GPU output, even when the reference differs.
        app.preview = Arc::new(image);
        Ok(())
    }

    fn render(&mut self, scene: &Scene) -> Result<RgbaCanvas> {
        let width = self.texture.width();
        let height = self.texture.height();
        let pitch = width * 4;
        let stride = pitch.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.compositor.encode(
            &self.device,
            &self.queue,
            &mut encoder,
            scene,
            &self.texture,
        );
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            self.texture.size(),
        );
        let submitted = self.queue.submit([encoder.finish()]);
        let (send, recv) = mpsc::channel();
        let slice = self.staging.slice(..);
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(submitted),
            timeout: Some(Duration::from_secs(30)),
        })?;
        recv.try_recv().context("未收到 GPU 映射结果")??;
        let bytes = slice.get_mapped_range()?;
        let mut rgba = Vec::with_capacity((pitch * height) as usize);
        for row in bytes.chunks_exact(stride as usize) {
            rgba.extend_from_slice(&row[..pitch as usize]);
        }
        drop(bytes);
        self.staging.unmap();
        Ok(RgbaCanvas {
            width,
            height,
            rgba,
        })
    }

    pub(super) fn finish(self) -> Result<()> {
        eprintln!(
            "GPU frames={} verify={} mismatches={}",
            self.frames, self.verify, self.mismatches
        );
        ensure!(
            self.mismatches == 0,
            "{} 帧 GPU 与 CPU 结果不同",
            self.mismatches
        );
        Ok(())
    }
}

fn difference(cpu: &[u8], gpu: &[u8]) -> (usize, usize, u8) {
    let (mut rgb, mut alpha, mut peak) = (0, 0, 0);
    for (a, b) in cpu.chunks_exact(4).zip(gpu.chunks_exact(4)) {
        if a != b {
            rgb += usize::from(a[..3] != b[..3]);
            alpha += usize::from(a[3] != b[3]);
            for c in 0..4 {
                peak = peak.max(a[c].abs_diff(b[c]));
            }
        }
    }
    (rgb, alpha, peak)
}

#[cfg(test)]
mod tests {
    #[test]
    fn compare_includes_transparent_rgb_and_counts_pixels_once() {
        let cpu = [0; 12];
        let gpu = [1, 2, 3, 0, 0, 0, 0, 7, 2, 3, 4, 1];
        assert_eq!(super::difference(&cpu, &gpu), (2, 2, 7));
    }
}
