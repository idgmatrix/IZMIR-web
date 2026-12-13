use bytemuck::{Pod, Zeroable};
use izmir_assets::bod::TexMap;
use izmir_assets::palette::{Palette, PaletteTint};
use web_sys::HtmlCanvasElement;
use wgpu::util::DeviceExt;

use crate::atlas::AtlasRegion;

pub const VIRTUAL_WIDTH: u32 = 320;
pub const VIRTUAL_HEIGHT: u32 = 200;
pub const HI_WIDTH: u32 = 960;
pub const HI_HEIGHT: u32 = 600;
const BLOOM_WIDTH: u32 = 240;
const BLOOM_HEIGHT: u32 = 150;
const MAX_SPRITE_INSTANCES: usize = 1024;
const MAX_OVERLAY_INSTANCES: usize = 1024;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ViewUniforms {
    pub half_w: f32,
    pub center_x: f32,
    pub _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct BloomUniforms {
    pub dir_x: f32,
    pub dir_y: f32,
    pub threshold: f32,
    pub _pad: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct FloorUniforms {
    pub eye_x: f32,
    pub eye_y: f32,
    pub eye_z: f32,
    pub pers: f32,
    pub sin_th: f32,
    pub cos_th: f32,
    pub detail_step: f32,
    pub remaster: f32,
    pub fog_rgb: [f32; 3],
    pub fog_strength: f32,
    pub shake_x: f32,
    pub shake_y: f32,
    pub view_half_w: f32,
    pub light_count: f32,
    pub lights_pos: [[f32; 4]; 6],
    pub lights_col: [[f32; 4]; 6],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct OverlayInstance {
    pub dst_rect: [f32; 4],
    pub color: [f32; 4],
    pub shape: u32,
    pub _pad: [u32; 3],
}

impl OverlayInstance {
    pub fn rect(x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) -> Self {
        Self {
            dst_rect: [x, y, w, h],
            color,
            shape: 0,
            _pad: [0; 3],
        }
    }

    pub fn shadow(cx: f32, cy: f32, w: f32, h: f32, alpha: f32) -> Self {
        Self {
            dst_rect: [cx - w * 0.5, cy - h * 0.5, w, h],
            color: [0.02, 0.02, 0.04, alpha],
            shape: 1,
            _pad: [0; 3],
        }
    }

    pub fn glow(cx: f32, cy: f32, size: f32, color: [f32; 4]) -> Self {
        Self {
            dst_rect: [cx - size * 0.5, cy - size * 0.5, size, size],
            color,
            shape: 1,
            _pad: [0; 3],
        }
    }

    pub fn reticle(cx: f32, cy: f32, size: f32, color: [f32; 4]) -> Self {
        Self {
            dst_rect: [cx - size * 0.5, cy - size * 0.5, size, size],
            color,
            shape: 2,
            _pad: [0; 3],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct SpriteInstance {
    pub dst_rect: [f32; 4],
    pub src_uv: [f32; 4],
    pub transparent_zero: u32,
    pub _pad: [u32; 3],
}

impl SpriteInstance {
    pub fn from_region(
        region: AtlasRegion,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        mirror_x: bool,
        transparent_zero: bool,
    ) -> Self {
        let (u0, u1) = if mirror_x {
            (region.u1, region.u0)
        } else {
            (region.u0, region.u1)
        };
        Self {
            dst_rect: [x, y, w, h],
            src_uv: [u0, region.v0, u1, region.v1],
            transparent_zero: u32::from(transparent_zero),
            _pad: [0; 3],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PresentUniforms {
    scale_x: f32,
    scale_y: f32,
    crt_mode: f32,
    bloom_strength: f32,
    out_w: f32,
    out_h: f32,
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct QuadVertex {
    corner: [f32; 2],
}

pub struct Renderer {
    backend_name: &'static str,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    surface_config: wgpu::SurfaceConfiguration,

    nearest_sampler: wgpu::Sampler,
    palette_tex: wgpu::Texture,
    palette_view: wgpu::TextureView,

    offscreen_view: wgpu::TextureView,
    hi_offscreen_view: wgpu::TextureView,
    bloom_a_view: wgpu::TextureView,
    bloom_b_view: wgpu::TextureView,
    view_uniform_buf: wgpu::Buffer,
    view_bg: wgpu::BindGroup,

    // Indexed 320x200 screen (FLI / PCX)
    indexed_tex: wgpu::Texture,
    indexed_pipeline: wgpu::RenderPipeline,
    indexed_bg: wgpu::BindGroup,

    // Floor pipeline
    floor_uniform_buf: wgpu::Buffer,
    floor_map_tex: wgpu::Texture,
    floor_tiles_tex: wgpu::Texture,
    floor_pipeline: wgpu::RenderPipeline,
    floor_bg_layout: wgpu::BindGroupLayout,
    floor_bg: wgpu::BindGroup,

    // Sprite pipeline
    atlas_tex: wgpu::Texture,
    atlas_view: wgpu::TextureView,
    quad_vbo: wgpu::Buffer,
    instance_vbo: wgpu::Buffer,
    sprite_pipeline: wgpu::RenderPipeline,
    sprite_bg_layout: wgpu::BindGroupLayout,
    sprite_bg: wgpu::BindGroup,

    // Overlay pipelines (alpha & additive: shadows, particles, reticle, boss HP)
    overlay_instance_vbo: wgpu::Buffer,
    overlay_pipeline: wgpu::RenderPipeline,
    additive_overlay_pipeline: wgpu::RenderPipeline,

    // Bloom pipelines
    bloom_extract_pipeline: wgpu::RenderPipeline,
    bloom_blur_pipeline: wgpu::RenderPipeline,
    bloom_extract_bg: wgpu::BindGroup,
    bloom_blur_h_bg: wgpu::BindGroup,
    bloom_blur_v_bg: wgpu::BindGroup,

    // Present pipeline
    present_uniform_buf: wgpu::Buffer,
    present_pipeline: wgpu::RenderPipeline,
    present_bg_classic: wgpu::BindGroup,
    present_bg_remaster: wgpu::BindGroup,
}

impl Renderer {
    pub async fn new(canvas: HtmlCanvasElement, prefer_webgl: bool) -> Result<Self, String> {
        let width = canvas.width().max(320);
        let height = canvas.height().max(200);

        let attempts: &[(&'static str, wgpu::Backends)] = if prefer_webgl {
            &[("WebGL2", wgpu::Backends::GL)]
        } else {
            &[
                ("WebGPU", wgpu::Backends::BROWSER_WEBGPU),
                ("WebGL2", wgpu::Backends::GL),
            ]
        };

        let mut last_err = String::from("no graphics backend attempted");
        for &(name, backend) in attempts {
            match Self::try_init(canvas.clone(), width, height, name, backend).await {
                Ok(r) => return Ok(r),
                Err(e) => {
                    web_sys::console::warn_1(
                        &format!("[izmir] {name} init failed: {e}").into(),
                    );
                    last_err = e;
                }
            }
        }
        Err(last_err)
    }

    async fn try_init(
        canvas: HtmlCanvasElement,
        width: u32,
        height: u32,
        backend_name: &'static str,
        backends: wgpu::Backends,
    ) -> Result<Self, String> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });

        let surface = instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
            .map_err(|e| format!("create_surface: {e}"))?;

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or_else(|| format!("request_adapter returned None for {backend_name}"))?;

        let limits = wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits());
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: Some("izmir-device"),
                    required_features: wgpu::Features::empty(),
                    required_limits: limits,
                    memory_hints: Default::default(),
                },
                None,
            )
            .await
            .map_err(|e| format!("request_device: {e}"))?;

        let caps = surface.get_capabilities(&adapter);
        if caps.formats.is_empty() {
            return Err("surface has no supported formats".into());
        }
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .unwrap_or(caps.formats[0]);
        let present_mode = caps
            .present_modes
            .iter()
            .copied()
            .find(|m| *m == wgpu::PresentMode::AutoVsync)
            .unwrap_or(caps.present_modes[0]);

        let surface_config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width,
            height,
            present_mode,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &surface_config);

        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("nearest-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("linear-sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let palette_tex = create_2d_tex(
            &device,
            "palette-lut",
            256,
            1,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let palette_view = palette_tex.create_view(&Default::default());

        let offscreen_tex = create_2d_tex(
            &device,
            "virtual-320x200",
            VIRTUAL_WIDTH,
            VIRTUAL_HEIGHT,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let offscreen_view = offscreen_tex.create_view(&Default::default());

        let hi_offscreen_tex = create_2d_tex(
            &device,
            "remaster-960x600",
            HI_WIDTH,
            HI_HEIGHT,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let hi_offscreen_view = hi_offscreen_tex.create_view(&Default::default());

        let bloom_a_tex = create_2d_tex(
            &device,
            "bloom-a",
            BLOOM_WIDTH,
            BLOOM_HEIGHT,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let bloom_a_view = bloom_a_tex.create_view(&Default::default());
        let bloom_b_tex = create_2d_tex(
            &device,
            "bloom-b",
            BLOOM_WIDTH,
            BLOOM_HEIGHT,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let bloom_b_view = bloom_b_tex.create_view(&Default::default());

        let black_1x1_tex = create_2d_tex(
            &device,
            "black-1x1",
            1,
            1,
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &black_1x1_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0, 0, 0, 255],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let black_1x1_view = black_1x1_tex.create_view(&Default::default());

        let view_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("view-uniform-buf"),
            contents: bytemuck::bytes_of(&ViewUniforms {
                half_w: 160.0,
                center_x: 160.0,
                _pad: [0.0; 2],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // 1. Indexed blit pipeline
        let indexed_tex = create_2d_tex(
            &device,
            "indexed-screen",
            VIRTUAL_WIDTH,
            VIRTUAL_HEIGHT,
            wgpu::TextureFormat::R8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let indexed_view = indexed_tex.create_view(&Default::default());
        let indexed_bg_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("indexed-bg-layout"),
                entries: &[
                    tex_2d_entry(0),
                    tex_2d_entry(1),
                    sampler_entry(2),
                ],
            });
        let indexed_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("indexed-bg"),
            layout: &indexed_bg_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&indexed_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&palette_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&nearest_sampler),
                },
            ],
        });
        let indexed_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("indexed-blit-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/indexed_blit.wgsl").into()),
        });
        let indexed_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("indexed-pipeline-layout"),
                bind_group_layouts: &[&indexed_bg_layout],
                push_constant_ranges: &[],
            });
        let indexed_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("indexed-pipeline"),
            layout: Some(&indexed_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &indexed_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &indexed_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 2. Floor pipeline
        let floor_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("floor-uniform-buf"),
            contents: bytemuck::bytes_of(&FloorUniforms {
                eye_x: 1024.0,
                eye_y: -100.0,
                eye_z: 0.0,
                pers: 128.0,
                sin_th: 0.0,
                cos_th: 1.0,
                detail_step: 1.0,
                remaster: 1.0,
                fog_rgb: [0.35, 0.35, 0.45],
                fog_strength: 0.88,
                shake_x: 0.0,
                shake_y: 0.0,
                view_half_w: 160.0,
                light_count: 0.0,
                lights_pos: [[0.0; 4]; 6],
                lights_col: [[0.0; 4]; 6],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let floor_map_tex = create_2d_tex(
            &device,
            "floor-tile-map",
            16,
            128,
            wgpu::TextureFormat::R8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let floor_tiles_tex = create_tile_array_tex(&device, 2);
        let floor_bg_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("floor-bg-layout"),
            entries: &[
                uniform_entry(0),
                tex_2d_entry(1),
                tex_2d_array_entry(2),
                tex_2d_entry(3),
                sampler_entry(4),
            ],
        });
        let floor_bg = make_floor_bg(
            &device,
            &floor_bg_layout,
            &floor_uniform_buf,
            &floor_map_tex,
            &floor_tiles_tex,
            &palette_view,
            &nearest_sampler,
        );
        let floor_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("floor-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/floor.wgsl").into()),
        });
        let floor_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("floor-pipeline-layout"),
                bind_group_layouts: &[&floor_bg_layout],
                push_constant_ranges: &[],
            });
        let floor_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("floor-pipeline"),
            layout: Some(&floor_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &floor_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &floor_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 3. Sprite pipeline
        let atlas_tex = create_2d_tex(
            &device,
            "sprite-atlas",
            2048,
            1024,
            wgpu::TextureFormat::R8Unorm,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        let atlas_view = atlas_tex.create_view(&Default::default());
        let quad_vertices = [
            QuadVertex { corner: [0.0, 0.0] },
            QuadVertex { corner: [1.0, 0.0] },
            QuadVertex { corner: [1.0, 1.0] },
            QuadVertex { corner: [0.0, 0.0] },
            QuadVertex { corner: [1.0, 1.0] },
            QuadVertex { corner: [0.0, 1.0] },
        ];
        let quad_vbo = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("sprite-quad-vbo"),
            contents: bytemuck::cast_slice(&quad_vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let instance_vbo = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("sprite-instance-vbo"),
            size: (MAX_SPRITE_INSTANCES * std::mem::size_of::<SpriteInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sprite_bg_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite-bg-layout"),
            entries: &[
                tex_2d_entry(0),
                tex_2d_entry(1),
                sampler_entry(2),
                uniform_entry(3),
            ],
        });
        let sprite_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprite-bg"),
            layout: &sprite_bg_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&palette_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&nearest_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: view_uniform_buf.as_entire_binding(),
                },
            ],
        });
        let sprite_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sprite-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/sprite.wgsl").into()),
        });
        let sprite_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sprite-pipeline-layout"),
                bind_group_layouts: &[&sprite_bg_layout],
                push_constant_ranges: &[],
            });
        let sprite_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sprite-pipeline"),
            layout: Some(&sprite_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &sprite_shader,
                entry_point: Some("vs_main"),
                buffers: &[
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<QuadVertex>() as u64,
                        step_mode: wgpu::VertexStepMode::Vertex,
                        attributes: &[wgpu::VertexAttribute {
                            offset: 0,
                            shader_location: 0,
                            format: wgpu::VertexFormat::Float32x2,
                        }],
                    },
                    wgpu::VertexBufferLayout {
                        array_stride: std::mem::size_of::<SpriteInstance>() as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &[
                            wgpu::VertexAttribute {
                                offset: 0,
                                shader_location: 1,
                                format: wgpu::VertexFormat::Float32x4,
                            },
                            wgpu::VertexAttribute {
                                offset: 16,
                                shader_location: 2,
                                format: wgpu::VertexFormat::Float32x4,
                            },
                            wgpu::VertexAttribute {
                                offset: 32,
                                shader_location: 3,
                                format: wgpu::VertexFormat::Uint32,
                            },
                        ],
                    },
                ],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &sprite_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 3b. Overlay pipelines (alpha & additive)
        let view_bg_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("view-bg-layout"),
            entries: &[uniform_entry(0)],
        });
        let view_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("view-bg"),
            layout: &view_bg_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view_uniform_buf.as_entire_binding(),
            }],
        });

        let overlay_instance_vbo = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("overlay-instance-vbo"),
            size: (MAX_OVERLAY_INSTANCES * std::mem::size_of::<OverlayInstance>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let overlay_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("overlay-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/overlay.wgsl").into()),
        });
        let overlay_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("overlay-pipeline-layout"),
                bind_group_layouts: &[&view_bg_layout],
                push_constant_ranges: &[],
            });
        let overlay_vbufs = [
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<QuadVertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                }],
            },
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<OverlayInstance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &[
                    wgpu::VertexAttribute {
                        offset: 0,
                        shader_location: 1,
                        format: wgpu::VertexFormat::Float32x4,
                    },
                    wgpu::VertexAttribute {
                        offset: 16,
                        shader_location: 2,
                        format: wgpu::VertexFormat::Float32x4,
                    },
                    wgpu::VertexAttribute {
                        offset: 32,
                        shader_location: 3,
                        format: wgpu::VertexFormat::Uint32,
                    },
                ],
            },
        ];
        let overlay_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay-pipeline"),
            layout: Some(&overlay_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &overlay_shader,
                entry_point: Some("vs_main"),
                buffers: &overlay_vbufs,
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &overlay_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });
        let additive_overlay_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("additive-overlay-pipeline"),
                layout: Some(&overlay_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &overlay_shader,
                    entry_point: Some("vs_main"),
                    buffers: &overlay_vbufs,
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &overlay_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: Some(wgpu::BlendState {
                            color: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::SrcAlpha,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                            alpha: wgpu::BlendComponent {
                                src_factor: wgpu::BlendFactor::Zero,
                                dst_factor: wgpu::BlendFactor::One,
                                operation: wgpu::BlendOperation::Add,
                            },
                        }),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });

        // 3c. Bloom extract + blur pipelines
        let bloom_bg_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bloom-bg-layout"),
            entries: &[
                uniform_entry(0),
                tex_2d_filterable_entry(1),
                sampler_filtering_entry(2),
            ],
        });
        let bloom_extract_u = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bloom-extract-u"),
            contents: bytemuck::bytes_of(&BloomUniforms {
                dir_x: 0.0,
                dir_y: 0.0,
                threshold: 0.72,
                _pad: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bloom_blur_h_u = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bloom-blur-h-u"),
            contents: bytemuck::bytes_of(&BloomUniforms {
                dir_x: 1.0 / (BLOOM_WIDTH as f32),
                dir_y: 0.0,
                threshold: 0.0,
                _pad: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let bloom_blur_v_u = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bloom-blur-v-u"),
            contents: bytemuck::bytes_of(&BloomUniforms {
                dir_x: 0.0,
                dir_y: 1.0 / (BLOOM_HEIGHT as f32),
                threshold: 0.0,
                _pad: 0.0,
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let make_bloom_bg = |label: &str, u_buf: &wgpu::Buffer, view: &wgpu::TextureView| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &bloom_bg_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: u_buf.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&linear_sampler),
                    },
                ],
            })
        };
        let bloom_extract_bg =
            make_bloom_bg("bloom-extract-bg", &bloom_extract_u, &hi_offscreen_view);
        let bloom_blur_h_bg = make_bloom_bg("bloom-blur-h-bg", &bloom_blur_h_u, &bloom_a_view);
        let bloom_blur_v_bg = make_bloom_bg("bloom-blur-v-bg", &bloom_blur_v_u, &bloom_b_view);

        let bloom_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("bloom-pipeline-layout"),
                bind_group_layouts: &[&bloom_bg_layout],
                push_constant_ranges: &[],
            });
        let bloom_extract_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom-extract-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bloom_extract.wgsl").into()),
        });
        let bloom_extract_pipeline =
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("bloom-extract-pipeline"),
                layout: Some(&bloom_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &bloom_extract_shader,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &bloom_extract_shader,
                    entry_point: Some("fs_main"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview: None,
                cache: None,
            });
        let bloom_blur_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bloom-blur-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/bloom_blur.wgsl").into()),
        });
        let bloom_blur_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bloom-blur-pipeline"),
            layout: Some(&bloom_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &bloom_blur_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &bloom_blur_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        // 4. Present pipeline
        let present_uniform_buf = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("present-uniform-buf"),
            contents: bytemuck::bytes_of(&PresentUniforms {
                scale_x: 1.0,
                scale_y: 1.0,
                crt_mode: 0.0,
                bloom_strength: 0.0,
                out_w: width as f32,
                out_h: height as f32,
                _pad: [0.0; 2],
            }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let present_bg_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("present-bg-layout"),
                entries: &[
                    uniform_entry(0),
                    tex_2d_filterable_entry(1),
                    sampler_filtering_entry(2),
                    tex_2d_filterable_entry(3),
                    sampler_filtering_entry(4),
                ],
            });
        let present_bg_classic = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present-bg-classic"),
            layout: &present_bg_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: present_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&offscreen_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&nearest_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&black_1x1_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&linear_sampler),
                },
            ],
        });
        let present_bg_remaster = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("present-bg-remaster"),
            layout: &present_bg_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: present_uniform_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&hi_offscreen_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&linear_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&bloom_a_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::Sampler(&linear_sampler),
                },
            ],
        });
        let present_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("present-wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/present.wgsl").into()),
        });
        let present_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("present-pipeline-layout"),
                bind_group_layouts: &[&present_bg_layout],
                push_constant_ranges: &[],
            });
        let present_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("present-pipeline"),
            layout: Some(&present_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &present_shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &present_shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        Ok(Self {
            backend_name,
            device,
            queue,
            surface,
            surface_config,
            nearest_sampler,
            palette_tex,
            palette_view,
            offscreen_view,
            hi_offscreen_view,
            bloom_a_view,
            bloom_b_view,
            view_uniform_buf,
            view_bg,
            indexed_tex,
            indexed_pipeline,
            indexed_bg,
            floor_uniform_buf,
            floor_map_tex,
            floor_tiles_tex,
            floor_pipeline,
            floor_bg_layout,
            floor_bg,
            atlas_tex,
            atlas_view,
            quad_vbo,
            instance_vbo,
            sprite_pipeline,
            sprite_bg_layout,
            sprite_bg,
            overlay_instance_vbo,
            overlay_pipeline,
            additive_overlay_pipeline,
            bloom_extract_pipeline,
            bloom_blur_pipeline,
            bloom_extract_bg,
            bloom_blur_h_bg,
            bloom_blur_v_bg,
            present_uniform_buf,
            present_pipeline,
            present_bg_classic,
            present_bg_remaster,
        })
    }

    pub fn backend_name(&self) -> &'static str {
        self.backend_name
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.surface_config.width != w || self.surface_config.height != h {
            self.surface_config.width = w;
            self.surface_config.height = h;
            self.surface.configure(&self.device, &self.surface_config);
        }
    }

    pub fn upload_palette(&self, palette: &Palette, gamma: Option<&[u8; 64]>, tint: PaletteTint) {
        let rgba = palette.to_rgba8(gamma, tint);
        let flat: &[u8] = bytemuck::cast_slice(&rgba);
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.palette_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            flat,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(256 * 4),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 256,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn upload_indexed_frame(&self, pixels: &[u8]) {
        if pixels.len() < (VIRTUAL_WIDTH * VIRTUAL_HEIGHT) as usize {
            return;
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.indexed_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels[..(VIRTUAL_WIDTH * VIRTUAL_HEIGHT) as usize],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(VIRTUAL_WIDTH),
                rows_per_image: Some(VIRTUAL_HEIGHT),
            },
            wgpu::Extent3d {
                width: VIRTUAL_WIDTH,
                height: VIRTUAL_HEIGHT,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn upload_atlas(&mut self, width: u32, height: u32, pixels: &[u8]) {
        if self.atlas_tex.width() != width || self.atlas_tex.height() != height {
            self.atlas_tex = create_2d_tex(
                &self.device,
                "sprite-atlas",
                width,
                height,
                wgpu::TextureFormat::R8Unorm,
                wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            );
            self.atlas_view = self.atlas_tex.create_view(&Default::default());
            self.sprite_bg = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("sprite-bg"),
                layout: &self.sprite_bg_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&self.atlas_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&self.palette_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.nearest_sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: self.view_uniform_buf.as_entire_binding(),
                    },
                ],
            });
        }
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.atlas_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    pub fn upload_stage_floor(&mut self, tex_map: &TexMap) {
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.floor_map_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &tex_map.tile_map,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(16),
                rows_per_image: Some(128),
            },
            wgpu::Extent3d {
                width: 16,
                height: 128,
                depth_or_array_layers: 1,
            },
        );

        let layers = (tex_map.tiles.len() as u32).max(2);
        if self.floor_tiles_tex.depth_or_array_layers() != layers {
            self.floor_tiles_tex = create_tile_array_tex(&self.device, layers);
            self.floor_bg = make_floor_bg(
                &self.device,
                &self.floor_bg_layout,
                &self.floor_uniform_buf,
                &self.floor_map_tex,
                &self.floor_tiles_tex,
                &self.palette_view,
                &self.nearest_sampler,
            );
        }

        for (layer_idx, tile) in tex_map.tiles.iter().enumerate() {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.floor_tiles_tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer_idx as u32,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                tile,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(64),
                    rows_per_image: Some(64),
                },
                wgpu::Extent3d {
                    width: 64,
                    height: 64,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    pub fn render_indexed_screen(
        &mut self,
        overlay_sprites: &[SpriteInstance],
        aspect_mode: u8,
        crt_mode: u8,
    ) {
        self.queue.write_buffer(
            &self.view_uniform_buf,
            0,
            bytemuck::bytes_of(&ViewUniforms {
                half_w: 160.0,
                center_x: 160.0,
                _pad: [0.0; 2],
            }),
        );
        let clamped_aspect = if aspect_mode == 1 { 1 } else { 0 };
        self.update_present_uniforms(clamped_aspect, crt_mode, 0.0);
        let sprite_count = overlay_sprites.len().min(MAX_SPRITE_INSTANCES);
        if sprite_count > 0 {
            self.queue.write_buffer(
                &self.instance_vbo,
                0,
                bytemuck::cast_slice(&overlay_sprites[..sprite_count]),
            );
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("indexed-encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("indexed-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.offscreen_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.indexed_pipeline);
            pass.set_bind_group(0, &self.indexed_bg, &[]);
            pass.draw(0..3, 0..1);

            if sprite_count > 0 {
                pass.set_pipeline(&self.sprite_pipeline);
                pass.set_bind_group(0, &self.sprite_bg, &[]);
                pass.set_vertex_buffer(0, self.quad_vbo.slice(..));
                pass.set_vertex_buffer(1, self.instance_vbo.slice(..));
                pass.draw(0..6, 0..sprite_count as u32);
            }
        }

        self.present_offscreen(encoder, false);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_stage(
        &mut self,
        floor_u: FloorUniforms,
        sky_sprites: &[SpriteInstance],
        shadow_overlays: &[OverlayInstance],
        world_sprites: &[SpriteInstance],
        alpha_overlays: &[OverlayInstance],
        additive_overlays: &[OverlayInstance],
        hud_wing_overlays: &[OverlayInstance],
        bloom_glow_overlays: &[OverlayInstance],
        hud_sprites: &[SpriteInstance],
        remaster: bool,
        widescreen: bool,
        bloom_enabled: bool,
        aspect_mode: u8,
        crt_mode: u8,
    ) {
        self.queue
            .write_buffer(&self.floor_uniform_buf, 0, bytemuck::bytes_of(&floor_u));
        self.queue.write_buffer(
            &self.view_uniform_buf,
            0,
            bytemuck::bytes_of(&ViewUniforms {
                half_w: if remaster && widescreen { 213.0 } else { 160.0 },
                center_x: 160.0,
                _pad: [0.0; 2],
            }),
        );
        let eff_aspect = if remaster {
            aspect_mode
        } else if aspect_mode == 1 {
            1
        } else {
            0
        };
        let bloom_strength = if remaster && bloom_enabled { 0.38 } else { 0.0 };
        self.update_present_uniforms(eff_aspect, crt_mode, bloom_strength);

        let sky_count = sky_sprites.len().min(MAX_SPRITE_INSTANCES);
        let world_count = world_sprites
            .len()
            .min(MAX_SPRITE_INSTANCES.saturating_sub(sky_count));
        let hud_count = hud_sprites
            .len()
            .min(MAX_SPRITE_INSTANCES.saturating_sub(sky_count + world_count));
        let total_sprites = sky_count + world_count + hud_count;
        if total_sprites > 0 {
            let mut combined = Vec::with_capacity(total_sprites);
            combined.extend_from_slice(&sky_sprites[..sky_count]);
            combined.extend_from_slice(&world_sprites[..world_count]);
            combined.extend_from_slice(&hud_sprites[..hud_count]);
            self.queue
                .write_buffer(&self.instance_vbo, 0, bytemuck::cast_slice(&combined));
        }

        let sh_count = shadow_overlays.len().min(MAX_OVERLAY_INSTANCES);
        let alpha_count = alpha_overlays
            .len()
            .min(MAX_OVERLAY_INSTANCES.saturating_sub(sh_count));
        let add_count = additive_overlays
            .len()
            .min(MAX_OVERLAY_INSTANCES.saturating_sub(sh_count + alpha_count));
        let wing_count = hud_wing_overlays
            .len()
            .min(MAX_OVERLAY_INSTANCES.saturating_sub(sh_count + alpha_count + add_count));
        let bloom_glow_count = bloom_glow_overlays
            .len()
            .min(MAX_OVERLAY_INSTANCES.saturating_sub(sh_count + alpha_count + add_count + wing_count));
        let total_overlays = sh_count + alpha_count + add_count + wing_count + bloom_glow_count;
        if total_overlays > 0 {
            let mut combined_ov = Vec::with_capacity(total_overlays);
            combined_ov.extend_from_slice(&shadow_overlays[..sh_count]);
            combined_ov.extend_from_slice(&alpha_overlays[..alpha_count]);
            combined_ov.extend_from_slice(&additive_overlays[..add_count]);
            combined_ov.extend_from_slice(&hud_wing_overlays[..wing_count]);
            combined_ov.extend_from_slice(&bloom_glow_overlays[..bloom_glow_count]);
            self.queue.write_buffer(
                &self.overlay_instance_vbo,
                0,
                bytemuck::cast_slice(&combined_ov),
            );
        }

        let (target_view, target_w, target_h, vp_h) = if remaster {
            (&self.hi_offscreen_view, HI_WIDTH, HI_HEIGHT, (HI_HEIGHT * 3) / 4)
        } else {
            (&self.offscreen_view, VIRTUAL_WIDTH, VIRTUAL_HEIGHT, 150)
        };

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("stage-encoder"),
            });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("stage-offscreen-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Pass 1: Mode 7 floor (Y = 54..149)
            pass.set_scissor_rect(0, 0, target_w, vp_h);
            pass.set_pipeline(&self.floor_pipeline);
            pass.set_bind_group(0, &self.floor_bg, &[]);
            pass.draw(0..3, 0..1);

            // Pass 2a: Skybox sprites clipped to viewport
            if sky_count > 0 {
                pass.set_pipeline(&self.sprite_pipeline);
                pass.set_bind_group(0, &self.sprite_bg, &[]);
                pass.set_vertex_buffer(0, self.quad_vbo.slice(..));
                pass.set_vertex_buffer(1, self.instance_vbo.slice(..));
                pass.draw(0..6, 0..sky_count as u32);
            }

            // Pass 2b: Ground drop shadows under world objects & COPS
            if sh_count > 0 {
                pass.set_pipeline(&self.overlay_pipeline);
                pass.set_bind_group(0, &self.view_bg, &[]);
                pass.set_vertex_buffer(0, self.quad_vbo.slice(..));
                pass.set_vertex_buffer(1, self.overlay_instance_vbo.slice(..));
                pass.draw(0..6, 0..sh_count as u32);
            }

            // Pass 2c: Depth-sorted 3D world sprites & COPS
            if world_count > 0 {
                pass.set_pipeline(&self.sprite_pipeline);
                pass.set_bind_group(0, &self.sprite_bg, &[]);
                pass.set_vertex_buffer(0, self.quad_vbo.slice(..));
                pass.set_vertex_buffer(1, self.instance_vbo.slice(..));
                let s0 = sky_count as u32;
                pass.draw(0..6, s0..s0 + world_count as u32);
            }

            // Pass 2d: Smoke particles, Reticle & Boss HP bar overlays inside viewport
            if alpha_count > 0 {
                pass.set_pipeline(&self.overlay_pipeline);
                pass.set_bind_group(0, &self.view_bg, &[]);
                pass.set_vertex_buffer(0, self.quad_vbo.slice(..));
                pass.set_vertex_buffer(1, self.overlay_instance_vbo.slice(..));
                let a0 = sh_count as u32;
                pass.draw(0..6, a0..a0 + alpha_count as u32);
            }

            // Pass 2e: Additive sparks, muzzle flashes & beam/explosion glow overlays
            if add_count > 0 {
                pass.set_pipeline(&self.additive_overlay_pipeline);
                pass.set_bind_group(0, &self.view_bg, &[]);
                pass.set_vertex_buffer(0, self.quad_vbo.slice(..));
                pass.set_vertex_buffer(1, self.overlay_instance_vbo.slice(..));
                let ad0 = (sh_count + alpha_count) as u32;
                pass.draw(0..6, ad0..ad0 + add_count as u32);
            }

            // Pass 3: Bottom HUD Panel + Widescreen wing bezels (unclipped full height)
            if hud_count > 0 || wing_count > 0 {
                pass.set_scissor_rect(0, 0, target_w, target_h);
                if wing_count > 0 {
                    pass.set_pipeline(&self.overlay_pipeline);
                    pass.set_bind_group(0, &self.view_bg, &[]);
                    pass.set_vertex_buffer(0, self.quad_vbo.slice(..));
                    pass.set_vertex_buffer(1, self.overlay_instance_vbo.slice(..));
                    let w0 = (sh_count + alpha_count + add_count) as u32;
                    pass.draw(0..6, w0..w0 + wing_count as u32);
                }
                if hud_count > 0 {
                    pass.set_pipeline(&self.sprite_pipeline);
                    pass.set_bind_group(0, &self.sprite_bg, &[]);
                    pass.set_vertex_buffer(0, self.quad_vbo.slice(..));
                    pass.set_vertex_buffer(1, self.instance_vbo.slice(..));
                    let h0 = (sky_count + world_count) as u32;
                    pass.draw(0..6, h0..h0 + hud_count as u32);
                }
            }
        }

        if remaster && bloom_enabled {
            // Bloom B1: Extract highlights + add radial glow halos into bloom_a
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom-extract-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.bloom_a_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.bloom_extract_pipeline);
                pass.set_bind_group(0, &self.bloom_extract_bg, &[]);
                pass.draw(0..3, 0..1);

                if bloom_glow_count > 0 {
                    pass.set_scissor_rect(0, 0, BLOOM_WIDTH, 112);
                    pass.set_pipeline(&self.additive_overlay_pipeline);
                    pass.set_bind_group(0, &self.view_bg, &[]);
                    pass.set_vertex_buffer(0, self.quad_vbo.slice(..));
                    pass.set_vertex_buffer(1, self.overlay_instance_vbo.slice(..));
                    let b0 = (sh_count + alpha_count + add_count + wing_count) as u32;
                    pass.draw(0..6, b0..b0 + bloom_glow_count as u32);
                }
            }

            // Bloom B2: Horizontal blur (bloom_a -> bloom_b)
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom-blur-h-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.bloom_b_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.bloom_blur_pipeline);
                pass.set_bind_group(0, &self.bloom_blur_h_bg, &[]);
                pass.draw(0..3, 0..1);
            }

            // Bloom B3: Vertical blur (bloom_b -> bloom_a)
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("bloom-blur-v-pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &self.bloom_a_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                });
                pass.set_pipeline(&self.bloom_blur_pipeline);
                pass.set_bind_group(0, &self.bloom_blur_v_bg, &[]);
                pass.draw(0..3, 0..1);
            }
        }

        self.present_offscreen(encoder, remaster);
    }

    fn update_present_uniforms(&self, aspect_mode: u8, crt_mode: u8, bloom_strength: f32) {
        let target_aspect = match aspect_mode {
            2 => 16.0 / 9.0,
            1 => (VIRTUAL_WIDTH as f32) / (VIRTUAL_HEIGHT as f32),
            _ => 4.0 / 3.0,
        };
        let canvas_aspect =
            (self.surface_config.width as f32) / (self.surface_config.height.max(1) as f32);

        let (scale_x, scale_y) = if canvas_aspect > target_aspect {
            (target_aspect / canvas_aspect, 1.0)
        } else {
            (1.0, canvas_aspect / target_aspect)
        };

        let u = PresentUniforms {
            scale_x,
            scale_y,
            crt_mode: f32::from(crt_mode.min(2)),
            bloom_strength,
            out_w: self.surface_config.width as f32,
            out_h: self.surface_config.height.max(1) as f32,
            _pad: [0.0; 2],
        };
        self.queue
            .write_buffer(&self.present_uniform_buf, 0, bytemuck::bytes_of(&u));
    }

    fn present_offscreen(&mut self, mut encoder: wgpu::CommandEncoder, remaster: bool) {
        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.surface_config);
                return;
            }
            Err(_) => return,
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let present_bg = if remaster {
            &self.present_bg_remaster
        } else {
            &self.present_bg_classic
        };

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("present-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.present_pipeline);
            pass.set_bind_group(0, present_bg, &[]);
            pass.draw(0..3, 0..1);
        }

        self.queue.submit(Some(encoder.finish()));
        frame.present();
    }
}

fn create_2d_tex(
    device: &wgpu::Device,
    label: &str,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn create_tile_array_tex(device: &wgpu::Device, layers: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("floor-tiles-array"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: layers.max(2),
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn make_floor_bg(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    uniform_buf: &wgpu::Buffer,
    map_tex: &wgpu::Texture,
    tiles_tex: &wgpu::Texture,
    palette_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    let map_view = map_tex.create_view(&Default::default());
    let tiles_view = tiles_tex.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    });
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("floor-bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buf.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&map_view),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::TextureView(&tiles_view),
            },
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::TextureView(palette_view),
            },
            wgpu::BindGroupEntry {
                binding: 4,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn tex_2d_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn tex_2d_filterable_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn tex_2d_array_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    }
}

fn sampler_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
        count: None,
    }
}

fn sampler_filtering_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}
