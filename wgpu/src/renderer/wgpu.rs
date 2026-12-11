use crate::core::state::ViewerState;

#[cfg(target_os = "android")]
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};
#[cfg(target_os = "android")]
use std::ffi::c_void;
#[cfg(target_os = "android")]
use std::ptr::NonNull;

const SHADER: &str = include_str!("shader.wgsl");
const PREVIEW_SHADER: &str = include_str!("preview.wgsl");
const UNIFORM_SIZE: u64 = 16;

const PREVIEW_BAR_HEIGHT: u32 = 120;
const COLLAPSED_BAR_HEIGHT: u32 = 32;
const PREVIEW_BUTTON_WIDTH: u32 = 32;
const THUMB_WIDTH: u32 = 128;
const THUMB_HEIGHT: u32 = 88;
const THUMB_GAP: u32 = 8;
const THUMB_MARGIN: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewAction {
    MainView,
    Toggle,
    Select(usize),
}

struct Solid {
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

impl Solid {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        rgba: [u8; 4],
    ) -> Self {
        let texture = create_rgba_texture(device, 1, 1, "solid texture");
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::ImageDataLayout {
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
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
            ],
        });
        Self { texture, bind_group }
    }

    fn write_color(&self, queue: &wgpu::Queue, rgba: [u8; 4]) {
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::ImageDataLayout {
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
    }
}

struct PreviewTexture {
    #[allow(dead_code)]
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
}

fn create_rgba_texture(device: &wgpu::Device, width: u32, height: u32, label: &str) -> wgpu::Texture {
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
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

pub fn create_instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all(),
        flags: wgpu::InstanceFlags::default(),
        dx12_shader_compiler: wgpu::Dx12Compiler::Fxc,
        gles_minor_version: wgpu::Gles3MinorVersion::Automatic,
    })
}

#[cfg(all(
    not(target_arch = "wasm32"),
    not(target_os = "android"),
    not(target_os = "ios")
))]
pub fn create_surface<'a>(
    instance: &wgpu::Instance,
    window: &'a winit::window::Window,
) -> Result<wgpu::Surface<'a>, String> {
    instance.create_surface(window).map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
pub fn create_surface(
    instance: &wgpu::Instance,
    canvas: &web_sys::HtmlCanvasElement,
) -> Result<wgpu::Surface<'static>, String> {
    instance
        .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
        .map_err(|error| format!("无法从 canvas 创建 WebGPU surface：{error}"))
}

#[cfg(target_os = "android")]
pub unsafe fn create_surface_from_window(
    instance: &wgpu::Instance,
    native_window: *mut c_void,
) -> Result<wgpu::Surface<'static>, String> {
    let pointer = NonNull::new(native_window)
        .ok_or_else(|| "ANativeWindow 指针为空".to_string())?;
    let raw_display_handle = RawDisplayHandle::Android(AndroidDisplayHandle::new());
    let raw_window_handle = RawWindowHandle::AndroidNdk(AndroidNdkWindowHandle::new(pointer));
    instance
        .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
            raw_display_handle,
            raw_window_handle,
        })
        .map_err(|error| format!("无法从 ANativeWindow 创建 surface：{error}"))
}

pub struct Renderer<'a> {
    surface: wgpu::Surface<'a>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    uniform_buffer: wgpu::Buffer,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    sampler: wgpu::Sampler,
    texture: wgpu::Texture,
    width: u32,
    height: u32,
    /// 当前空闲背景色，随系统主题切换。
    clear: wgpu::Color,
    /// 是否已加载全景图（加载后不再绘制空闲背景）。
    has_panorama: bool,
    preview_pipeline: wgpu::RenderPipeline,
    preview_bind_group_layout: wgpu::BindGroupLayout,
    preview_sampler: wgpu::Sampler,
    previews: Vec<Option<PreviewTexture>>,
    active_preview: usize,
    previews_visible: bool,
    panel: Solid,
    button_open: Solid,
    button_closed: Solid,
    border_active: Solid,
    border_inactive: Solid,
    placeholder_thumb: Solid,
}

impl<'a> Renderer<'a> {
    pub async fn new(
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'a>,
        width: u32,
        height: u32,
    ) -> Result<Self, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or_else(|| "未找到可用的 WebGPU 适配器".to_string())?;
        eprintln!("[wgpu] adapter: {:?}", adapter.get_info());

        let limits = adapter.limits();
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    label: None,
                    required_features: wgpu::Features::empty(),
                    required_limits: limits,
                },
                None,
            )
            .await
            .map_err(|e| e.to_string())?;

        let capabilities = surface.get_capabilities(&adapter);
        let format = capabilities
            .formats
            .iter()
            .copied()
            .find(|format| format.is_srgb())
            .or_else(|| capabilities.formats.first().copied())
            .ok_or_else(|| "surface 没有可用的纹理格式".to_string())?;
        let present_mode = capabilities
            .present_modes
            .first()
            .copied()
            .ok_or_else(|| "surface 没有可用的呈现模式".to_string())?;
        let alpha_mode = capabilities
            .alpha_modes
            .first()
            .copied()
            .ok_or_else(|| "surface 没有可用的 alpha 模式".to_string())?;

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode,
            desired_maximum_frame_latency: 2,
            alpha_mode,
            view_formats: vec![],
        };
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("panorama shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("uniforms"),
            size: UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("panorama pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: "vs",
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: "fs",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let preview_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("preview shader"),
            source: wgpu::ShaderSource::Wgsl(PREVIEW_SHADER.into()),
        });
        let preview_bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let preview_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[&preview_bind_group_layout],
            push_constant_ranges: &[],
        });
        let preview_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("preview pipeline"),
            layout: Some(&preview_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &preview_shader,
                entry_point: "vs",
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &preview_shader,
                entry_point: "fs",
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::REPLACE),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        });

        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });

        let preview_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: None,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let panel = Solid::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, [16, 23, 42, 255]);
        let button_open = Solid::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, [122, 162, 255, 255]);
        let button_closed = Solid::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, [147, 162, 196, 255]);
        let border_active = Solid::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, [122, 162, 255, 255]);
        let border_inactive = Solid::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, [41, 54, 87, 255]);
        let placeholder_thumb = Solid::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, [48, 58, 82, 255]);

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("initial texture"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &[0, 0, 0, 255],
            wgpu::ImageDataLayout {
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

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
            ],
        });

        let initial_width = config.width;
        let initial_height = config.height;
        Ok(Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            uniform_buffer,
            bind_group_layout,
            bind_group,
            sampler,
            texture,
            width: initial_width,
            height: initial_height,
            clear: wgpu::Color {
                r: 0.015,
                g: 0.027,
                b: 0.055,
                a: 1.0,
            },
            has_panorama: false,
            preview_pipeline,
            preview_bind_group_layout,
            preview_sampler,
            previews: Vec::new(),
            active_preview: 0,
            previews_visible: true,
            panel,
            button_open,
            button_closed,
            border_active,
            border_inactive,
            placeholder_thumb,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if self.width == width && self.height == height {
            return;
        }
        self.width = width;
        self.height = height;
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
    }

    pub fn upload_rgba(&mut self, pixels: &[u8], width: u32, height: u32) -> Result<(), String> {
        let expected = width as usize * height as usize * 4;
        if width == 0 || height == 0 || pixels.len() != expected {
            return Err(format!("RGBA 数据尺寸不匹配：{} != {}", pixels.len(), expected));
        }

        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("panorama texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );

        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });
        self.texture = texture;
        self.has_panorama = true;
        Ok(())
    }

    /// 随系统主题切换更新空闲背景色（清除色 + 占位纹理）。
    /// 全景图已加载后不改动纹理，避免破坏正在显示的图像。
    pub fn set_theme(&mut self, dark: bool) {
        let color = if dark {
            wgpu::Color { r: 0.015, g: 0.027, b: 0.055, a: 1.0 }
        } else {
            wgpu::Color { r: 0.925, g: 0.937, b: 0.949, a: 1.0 }
        };
        self.clear = color;
        self.panel.write_color(&self.queue, if dark { [16, 23, 42, 255] } else { [226, 232, 240, 255] });
        if self.has_panorama {
            return;
        }
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let rgba = [byte(color.r), byte(color.g), byte(color.b), byte(color.a)];
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::ImageDataLayout {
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
    }

    pub fn clear_previews(&mut self) {
        self.previews.clear();
        self.active_preview = 0;
    }

    pub fn set_preview_count(&mut self, count: usize) {
        self.previews = (0..count).map(|_| None).collect();
        self.active_preview = 0;
    }

    pub fn replace_preview(&mut self, index: usize, pixels: &[u8], width: u32, height: u32) -> Result<(), String> {
        let expected = width as usize * height as usize * 4;
        if width == 0 || height == 0 || pixels.len() != expected {
            return Err(format!("缩略图尺寸不匹配：{} != {}", pixels.len(), expected));
        }
        if index >= self.previews.len() {
            return Err(format!("缩略图索引越界：{index}"));
        }
        let texture = create_rgba_texture(&self.device, width, height, "preview thumbnail");
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            pixels,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.preview_bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Sampler(&self.preview_sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
            ],
        });
        self.previews[index] = Some(PreviewTexture { texture, bind_group });
        Ok(())
    }

    pub fn set_active_preview(&mut self, index: usize) {
        if index < self.previews.len() {
            self.active_preview = index;
        }
    }

    pub fn set_previews_visible(&mut self, visible: bool) {
        self.previews_visible = visible;
    }

    pub fn toggle_previews_visible(&mut self) {
        self.previews_visible = !self.previews_visible;
    }

    fn preview_bar_height(&self) -> u32 {
        if self.previews_visible && !self.previews.is_empty() {
            PREVIEW_BAR_HEIGHT
        } else {
            COLLAPSED_BAR_HEIGHT
        }
    }

    pub fn preview_hit_test(&self, x: f32, y: f32) -> PreviewAction {
        let bar_height = self.preview_bar_height();
        let main_height = self.height.saturating_sub(bar_height).max(1);
        if y < main_height as f32 {
            return PreviewAction::MainView;
        }
        if x < PREVIEW_BUTTON_WIDTH as f32 {
            return PreviewAction::Toggle;
        }
        if !self.previews_visible || self.previews.is_empty() {
            return PreviewAction::MainView;
        }
        let step = (THUMB_WIDTH + THUMB_GAP) as f32;
        let offset = x - (PREVIEW_BUTTON_WIDTH + THUMB_MARGIN) as f32;
        if offset < 0.0 {
            return PreviewAction::MainView;
        }
        let index = (offset / step) as usize;
        if index < self.previews.len() && offset - index as f32 * step <= THUMB_WIDTH as f32 {
            PreviewAction::Select(index)
        } else {
            PreviewAction::MainView
        }
    }

    fn draw_rect<'b>(
        pass: &mut wgpu::RenderPass<'b>,
        pipeline: &'b wgpu::RenderPipeline,
        bind_group: &'b wgpu::BindGroup,
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    ) {
        pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0.0, 1.0);
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bind_group, &[]);
        pass.draw(0..3, 0..1);
    }

    pub fn render(&mut self, state: &mut ViewerState) -> Result<(), String> {
        state.tick_auto_rotate();
        if !state.dirty {
            return Ok(());
        }

        let bar_height = self.preview_bar_height();
        let main_height = self.height.saturating_sub(bar_height).max(1);
        let aspect = self.width as f32 / main_height as f32;
        let uniforms = [state.yaw, state.pitch, state.fov, aspect];
        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&uniforms));

        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost) | Err(wgpu::SurfaceError::Outdated) => {
                self.resize(self.width, self.height);
                return Ok(());
            }
            Err(error) => return Err(format!("获取 surface 纹理失败：{error}")),
        };
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_viewport(0.0, 0.0, self.width as f32, main_height as f32, 0.0, 1.0);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.draw(0..3, 0..1);

            let bar_y = main_height;
            Self::draw_rect(
                &mut pass,
                &self.preview_pipeline,
                &self.panel.bind_group,
                0,
                bar_y,
                self.width,
                bar_height,
            );
            let button = if self.previews_visible && !self.previews.is_empty() {
                &self.button_open.bind_group
            } else {
                &self.button_closed.bind_group
            };
            Self::draw_rect(
                &mut pass,
                &self.preview_pipeline,
                button,
                0,
                bar_y,
                PREVIEW_BUTTON_WIDTH.min(self.width),
                bar_height,
            );
            if self.previews_visible && !self.previews.is_empty() {
                let thumb_y = bar_y + (bar_height - THUMB_HEIGHT) / 2;
                for (index, preview) in self.previews.iter().enumerate() {
                    let x = PREVIEW_BUTTON_WIDTH
                        + THUMB_MARGIN
                        + index as u32 * (THUMB_WIDTH + THUMB_GAP);
                    if x + THUMB_WIDTH > self.width {
                        break;
                    }
                    let border = if index == self.active_preview {
                        &self.border_active.bind_group
                    } else {
                        &self.border_inactive.bind_group
                    };
                    Self::draw_rect(
                        &mut pass,
                        &self.preview_pipeline,
                        border,
                        x,
                        thumb_y,
                        THUMB_WIDTH,
                        THUMB_HEIGHT,
                    );
                    let thumbnail = preview
                        .as_ref()
                        .map(|value| &value.bind_group)
                        .unwrap_or(&self.placeholder_thumb.bind_group);
                    Self::draw_rect(
                        &mut pass,
                        &self.preview_pipeline,
                        thumbnail,
                        x + 2,
                        thumb_y + 2,
                        THUMB_WIDTH - 4,
                        THUMB_HEIGHT - 4,
                    );
                }
            }
        }
        self.queue.submit(Some(encoder.finish()));
        frame.present();
        state.mark_clean();
        Ok(())
    }
}
