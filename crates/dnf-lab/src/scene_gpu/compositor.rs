//! GPU-owned canvas. Each dispatch blends one layer in place, in scene order.
//! Only displacement needs a snapshot. No readback or device waits in the UI.
use dnf_assets::img::CanvasImage;
use dnf_render::RgbaCanvas;
use eframe::egui_wgpu::wgpu;
use std::{
    collections::HashMap,
    sync::{Arc, Weak},
};
use wgpu::{BufferUsages as Usage, ShaderStages as Stage};

use super::scene::{DISTORT, Params, Scene};

const CACHE_BYTES: usize = 96 * 1024 * 1024;
const PARAM_BYTES: u64 = std::mem::size_of::<Params>() as u64;

struct CachedImage {
    owner: Weak<CanvasImage>,
    binding: wgpu::BindGroup,
    used: u64,
    bytes: usize,
}

pub(crate) struct Compositor {
    pipeline: wgpu::ComputePipeline,
    buffers: wgpu::BindGroupLayout,
    images: wgpu::BindGroupLayout,
    canvas: wgpu::Buffer,
    snapshot: wgpu::Buffer,
    params: wgpu::Buffer,
    extra: wgpu::Buffer,
    frame_group: Option<wgpu::BindGroup>,
    param_bytes: Vec<u8>,
    cache: HashMap<usize, CachedImage>,
    room: Option<(Weak<RgbaCanvas>, wgpu::BindGroup)>,
    generation: u64,
    alignment: usize,
}

fn buffer(device: &wgpu::Device, label: &str, size: u64, usage: Usage) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage,
        mapped_at_creation: false,
    })
}

fn upload(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    pitch: u32,
    [x, y, right, bottom]: [u32; 4],
    pixels: &[u8],
) -> wgpu::BindGroup {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("sprite RGBA bytes"),
        size: wgpu::Extent3d {
            width: right - x,
            height: bottom - y,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Uint,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    queue.write_texture(
        texture.as_image_copy(),
        pixels,
        wgpu::TexelCopyBufferLayout {
            offset: u64::from(y * pitch + x) * 4,
            bytes_per_row: Some(pitch * 4),
            rows_per_image: None,
        },
        texture.size(),
    );
    let view = texture.create_view(&Default::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sprite image"),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::TextureView(&view),
        }],
    })
}

impl Compositor {
    pub(crate) fn new(
        device: &wgpu::Device,
        adapter: &wgpu::AdapterInfo,
        width: u32,
        height: u32,
    ) -> Option<Self> {
        // Only enable the compute shader on the validated backend. In
        // particular the D3D compiler can fail outside wgpu's error scope.
        if adapter.backend != wgpu::Backend::Vulkan || adapter.device_type == wgpu::DeviceType::Cpu
        {
            return None;
        }
        let limits = device.limits();
        if limits.max_storage_buffers_per_shader_stage < 3
            || limits.max_compute_invocations_per_workgroup < 64
            || limits.max_storage_buffer_binding_size < 64 * 1024 * 1024
            || limits.max_texture_dimension_2d < 8192
        {
            return None;
        }
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("ordered sprite compositing"),
            source: wgpu::ShaderSource::Wgsl(include_str!("composite.wgsl").into()),
        });
        let binding = |index: u32| wgpu::BindGroupLayoutEntry {
            binding: index,
            visibility: Stage::COMPUTE,
            count: None,
            ty: wgpu::BindingType::Buffer {
                ty: if index == 0 {
                    wgpu::BufferBindingType::Uniform
                } else {
                    wgpu::BufferBindingType::Storage {
                        read_only: index != 1,
                    }
                },
                has_dynamic_offset: index == 0,
                min_binding_size: wgpu::BufferSize::new(if index == 0 { PARAM_BYTES } else { 4 }),
            },
        };
        let buffers = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("composite buffers"),
            entries: &[binding(0), binding(1), binding(2), binding(3)],
        });
        let images = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("integer sprite texture"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: Stage::COMPUTE,
                count: None,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            }],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("composite layout"),
            bind_group_layouts: &[Some(&buffers), Some(&images)],
            immediate_size: 0,
        });
        // Match the actual toolchain's f32::round lowering at the float
        // immediately below 0.5. See rounded() in composite.wgsl.
        let add_half = std::hint::black_box(f32::from_bits(0x3eff_ffff)).round() == 1.;
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("composite"),
            layout: Some(&layout),
            module: &shader,
            entry_point: Some("composite"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[("ADD_HALF", if add_half { 1.0 } else { 0.0 })],
                ..Default::default()
            },
            cache: None,
        });
        if let Some(error) = pollster::block_on(validation.pop()) {
            eprintln!("GPU compositor disabled: {error}");
            return None;
        }
        let bytes = u64::from((width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT))
            * u64::from(height);
        Some(Self {
            pipeline,
            buffers,
            images,
            generation: 0,
            alignment: (PARAM_BYTES as usize)
                .next_multiple_of(limits.min_uniform_buffer_offset_alignment as usize),
            canvas: buffer(
                device,
                "room canvas",
                bytes,
                Usage::STORAGE | Usage::COPY_SRC,
            ),
            snapshot: buffer(device, "unused snapshot", 4, Usage::STORAGE),
            params: buffer(
                device,
                "layer parameters",
                16384,
                Usage::UNIFORM | Usage::COPY_DST,
            ),
            extra: buffer(
                device,
                "sampling coordinates",
                65536,
                Usage::STORAGE | Usage::COPY_DST,
            ),
            cache: HashMap::new(),
            room: None,
            frame_group: None,
            param_bytes: Vec::new(),
        })
    }

    fn textures(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene) {
        self.generation += 1;
        let sheet = &scene.sheet;
        if self
            .room
            .as_ref()
            .is_none_or(|(weak, _)| weak.as_ptr() != Arc::as_ptr(sheet))
        {
            self.room = Some((
                Arc::downgrade(sheet),
                upload(
                    device,
                    queue,
                    &self.images,
                    sheet.width,
                    [0, 0, sheet.width, sheet.height],
                    &sheet.rgba,
                ),
            ));
        }
        for (img, crop) in scene.draws.iter().filter_map(|d| d.source.as_ref()) {
            // The weak reference keeps the allocation address unique without
            // pinning decoded pixels after eviction from the asset library.
            let key = Arc::as_ptr(img) as usize;
            self.cache
                .entry(key)
                .or_insert_with(|| CachedImage {
                    owner: Arc::downgrade(img),
                    binding: upload(device, queue, &self.images, img.width, *crop, &img.rgba),
                    bytes: ((crop[2] - crop[0]) * (crop[3] - crop[1]) * 4) as usize,
                    used: 0,
                })
                .used = self.generation;
        }
    }

    fn trim(&mut self) {
        self.cache
            .retain(|_, entry| entry.owner.strong_count() != 0);
        let mut bytes = self.cache.values().map(|v| v.bytes).sum::<usize>();
        if bytes <= CACHE_BYTES && self.cache.len() <= 512 {
            return;
        }
        let mut lru: Vec<_> = self
            .cache
            .iter()
            .map(|(&key, item)| (item.used, key))
            .collect();
        lru.sort_unstable();
        for (_, key) in lru {
            if bytes <= CACHE_BYTES && self.cache.len() <= 512 {
                break;
            }
            bytes -= self.cache.remove(&key).unwrap().bytes;
        }
    }

    pub(crate) fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        scene: &Scene,
        output: &wgpu::Texture,
    ) {
        self.textures(device, queue, scene);
        let params = &mut self.param_bytes;
        params.resize(self.alignment * scene.draws.len(), 0);
        for (chunk, draw) in params.chunks_exact_mut(self.alignment).zip(&scene.draws) {
            chunk[..PARAM_BYTES as usize].copy_from_slice(bytemuck::bytes_of(&draw.params));
        }
        let extra = bytemuck::cast_slice(&scene.data);
        if self.params.size() < params.len() as u64 {
            self.frame_group = None;
            self.params = buffer(
                device,
                "layer parameters",
                params.len().next_power_of_two() as u64,
                Usage::UNIFORM | Usage::COPY_DST,
            );
        }
        if self.extra.size() < extra.len() as u64 {
            self.frame_group = None;
            self.extra = buffer(
                device,
                "sampling coordinates",
                extra.len().next_power_of_two() as u64,
                Usage::STORAGE | Usage::COPY_DST,
            );
        }
        if self.snapshot.size() < self.canvas.size()
            && scene.draws.iter().any(|d| d.params.flags & DISTORT != 0)
        {
            self.frame_group = None;
            self.snapshot = buffer(
                device,
                "displacement snapshot",
                self.canvas.size(),
                Usage::STORAGE | Usage::COPY_DST,
            );
        }
        queue.write_buffer(&self.params, 0, params);
        if !extra.is_empty() {
            queue.write_buffer(&self.extra, 0, extra);
        }
        // Contents change every frame, bindings only when a buffer grows.
        let group = self.frame_group.get_or_insert_with(|| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("frame constants and canvas"),
                layout: &self.buffers,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.params,
                            offset: 0,
                            size: wgpu::BufferSize::new(PARAM_BYTES),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: self.canvas.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: self.extra.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self.snapshot.as_entire_binding(),
                    },
                ],
            })
        });
        let mut first = 0;
        while first < scene.draws.len() {
            if scene.draws[first].params.flags & DISTORT != 0 {
                encoder.copy_buffer_to_buffer(
                    &self.canvas,
                    0,
                    &self.snapshot,
                    0,
                    self.canvas.size(),
                );
            }
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("sprite layers"),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            let mut last_image = None;
            loop {
                let draw = &scene.draws[first];
                pass.set_bind_group(0, &*group, &[(first * self.alignment) as u32]);
                let key = draw
                    .source
                    .as_ref()
                    .map(|(image, _)| Arc::as_ptr(image) as usize);
                if last_image != Some(key) {
                    let binding = match key {
                        Some(id) => &self.cache[&id].binding,
                        None => &self.room.as_ref().unwrap().1,
                    };
                    pass.set_bind_group(1, binding, &[]);
                    last_image = Some(key);
                }
                let [left, top, right, bottom] = draw.params.rect;
                pass.dispatch_workgroups((right - left).div_ceil(8), (bottom - top).div_ceil(8), 1);
                first += 1;
                if first == scene.draws.len() || scene.draws[first].params.flags & DISTORT != 0 {
                    break;
                }
            }
        }
        encoder.copy_buffer_to_texture(
            wgpu::TexelCopyBufferInfo {
                buffer: &self.canvas,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(
                        (output.width() * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT),
                    ),
                    rows_per_image: None,
                },
            },
            output.as_image_copy(),
            output.size(),
        );
        self.trim();
    }
}
