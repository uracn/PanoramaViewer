use crate::core::state::ViewerState;

use super::gallery_ui;

#[cfg(target_os = "android")]
use raw_window_handle::{AndroidDisplayHandle, AndroidNdkWindowHandle, RawDisplayHandle, RawWindowHandle};
#[cfg(target_os = "android")]
use std::ffi::c_void;
#[cfg(target_os = "android")]
use std::ptr::NonNull;

const SHADER: &str = include_str!("shader.wgsl");
const PREVIEW_SHADER: &str = include_str!("preview.wgsl");
const UNIFORM_SIZE: u64 = 48;

const PREVIEW_BAR_HEIGHT: u32 = 120;
const COLLAPSED_BAR_HEIGHT: u32 = 32;
const PREVIEW_BUTTON_WIDTH: u32 = 32;
const SORT_BUTTON_WIDTH: u32 = 68;
const MODE_BUTTON_WIDTH: u32 = 76;
const ARROW_WIDTH: u32 = 22;
const THUMB_WIDTH: u32 = 128;
const THUMB_HEIGHT: u32 = 88;
const THUMB_GAP: u32 = 8;
const THUMB_MARGIN: u32 = 8;
const THUMB_STEP: u32 = THUMB_WIDTH + THUMB_GAP;
const MINI_THUMB_WIDTH: u32 = 40;
const MINI_THUMB_HEIGHT: u32 = 24;
const MINI_THUMB_GAP: u32 = 4;
const MINI_THUMB_STEP: u32 = MINI_THUMB_WIDTH + MINI_THUMB_GAP;
const MINI_THUMBS_START: u32 = PREVIEW_BUTTON_WIDTH + THUMB_MARGIN;
const COMPARE_BUTTON_WIDTH: u32 = 68;
const CONTROLS_END: u32 = PREVIEW_BUTTON_WIDTH
    + SORT_BUTTON_WIDTH
    + MODE_BUTTON_WIDTH
    + COMPARE_BUTTON_WIDTH
    + ARROW_WIDTH;
const THUMBS_START: u32 = CONTROLS_END + THUMB_MARGIN;
const MENU_WIDTH: u32 = 132;
const MENU_ITEM_HEIGHT: u32 = 30;
const MENU_ITEMS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GallerySort {
    Name,
    Time,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareMode {
    Off,
    Split,
    Overlay,
}

impl CompareMode {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::Split,
            Self::Split => Self::Overlay,
            Self::Overlay => Self::Off,
        }
    }

    pub fn is_on(self) -> bool {
        self != Self::Off
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "CMP",
            Self::Split => "SPLT",
            Self::Overlay => "OVER",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GalleryMenuAction {
    None,
    Delete,
    Compare,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewAction {
    MainView,
    Toggle,
    ToggleSort,
    ToggleMode,
    ToggleCompare,
    ScrollLeft,
    ScrollRight,
    Select(usize),
    ContextMenu(usize),
}

struct Label {
    #[allow(dead_code)]
    texture: wgpu::Texture,
    bind_group: wgpu::BindGroup,
    width: u32,
    height: u32,
}

impl Label {
    fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        text: &str,
        fg: [u8; 4],
        bg: [u8; 4],
    ) -> Self {
        let (pixels, width, height) = gallery_ui::rasterize(text, 2, fg, bg);
        let texture = create_rgba_texture(device, width.max(1), height.max(1), "gallery label");
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &pixels,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some((width * 4).max(4)),
                rows_per_image: Some(height.max(1)),
            },
            wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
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
        Self { texture, bind_group, width, height }
    }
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
    width: u32,
    height: u32,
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
    image_aspect: f32,
    compare_uniform_buffer: wgpu::Buffer,
    compare_bind_group: wgpu::BindGroup,
    compare_texture: wgpu::Texture,
    compare_image_aspect: f32,
    compare_active: bool,
    compare_mode: CompareMode,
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
    sort: GallerySort,
    preview_scroll: u32,
    mini_scroll: u32,
    menu_visible: bool,
    menu_index: usize,
    menu_x: u32,
    menu_y: u32,
    menu_hover: Option<GalleryMenuAction>,
    label_name: Label,
    label_time: Label,
    label_pano: Label,
    label_photo: Label,
    label_left: Label,
    label_right: Label,
    label_delete: Label,
    label_compare: Label,
    label_cmp: Label,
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

        let alpha_blend = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                operation: wgpu::BlendOperation::Add,
            },
        };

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
                    blend: Some(alpha_blend),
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
        let label_fg = [219, 231, 255, 255];
        let label_dim = [147, 162, 196, 255];
        let label_bg_open = [30, 52, 102, 255];
        let label_bg_dim = [13, 22, 48, 255];
        let label_name = Label::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, "NAME", label_fg, label_bg_open);
        let label_time = Label::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, "TIME", label_fg, label_bg_open);
        let label_pano = Label::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, "PANO", label_fg, label_bg_open);
        let label_photo = Label::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, "PHOTO", label_fg, label_bg_open);
        let label_left = Label::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, "<", label_dim, label_bg_dim);
        let label_right = Label::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, ">", label_dim, label_bg_dim);
        let label_delete = Label::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, "DEL FILE", label_fg, label_bg_dim);
        let label_compare = Label::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, "COMPARE", label_fg, label_bg_dim);
        let label_cmp = Label::new(&device, &queue, &preview_bind_group_layout, &preview_sampler, "CMP", label_fg, label_bg_open);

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

        let compare_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("compare uniforms"),
            size: UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let compare_texture = create_rgba_texture(&device, 1, 1, "initial compare texture");
        queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &compare_texture,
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
            wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        );
        let compare_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: compare_uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        &compare_texture.create_view(&wgpu::TextureViewDescriptor::default()),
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
            image_aspect: 1.0,
            compare_uniform_buffer,
            compare_bind_group,
            compare_texture,
            compare_image_aspect: 1.0,
            compare_active: false,
            compare_mode: CompareMode::Off,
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
            sort: GallerySort::Name,
            preview_scroll: 0,
            mini_scroll: 0,
            menu_visible: false,
            menu_index: 0,
            menu_x: 0,
            menu_y: 0,
            menu_hover: None,
            label_name,
            label_time,
            label_pano,
            label_photo,
            label_left,
            label_right,
            label_delete,
            label_compare,
            label_cmp,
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

        if self.texture.width() != width || self.texture.height() != height {
            let texture = create_rgba_texture(&self.device, width, height, "panorama texture");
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
        }
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &self.texture,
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
        self.image_aspect = width as f32 / height as f32;
        self.has_panorama = true;
        Ok(())
    }

    pub fn upload_compare_rgba(&mut self, pixels: &[u8], width: u32, height: u32) -> Result<(), String> {
        let expected = width as usize * height as usize * 4;
        if width == 0 || height == 0 || pixels.len() != expected {
            return Err(format!("对比图尺寸不匹配：{} != {}", pixels.len(), expected));
        }
        if self.compare_texture.width() != width || self.compare_texture.height() != height {
            let texture = create_rgba_texture(&self.device, width, height, "compare texture");
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.compare_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout: &self.bind_group_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.compare_uniform_buffer.as_entire_binding(),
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
            self.compare_texture = texture;
        }
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &self.compare_texture,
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
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.compare_image_aspect = width as f32 / height as f32;
        self.compare_active = true;
        Ok(())
    }

    pub fn compare_mode(&self) -> CompareMode {
        self.compare_mode
    }

    pub fn compare_active(&self) -> bool {
        self.compare_active
    }

    pub fn set_compare_mode(&mut self, mode: CompareMode) {
        self.compare_mode = mode;
        self.close_menu();
    }

    pub fn cycle_compare_mode(&mut self) -> CompareMode {
        self.compare_mode = self.compare_mode.next();
        self.close_menu();
        self.compare_mode
    }

    pub fn clear_compare(&mut self) {
        self.compare_mode = CompareMode::Off;
        self.compare_active = false;
        self.compare_image_aspect = 1.0;
        self.close_menu();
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
        self.preview_scroll = 0;
        self.mini_scroll = 0;
        self.close_menu();
    }

    pub fn set_preview_count(&mut self, count: usize) {
        self.previews = (0..count).map(|_| None).collect();
        self.active_preview = 0;
        self.preview_scroll = 0;
        self.mini_scroll = 0;
        self.close_menu();
    }

    pub fn replace_preview(&mut self, index: usize, pixels: &[u8], width: u32, height: u32) -> Result<(), String> {
        let expected = width as usize * height as usize * 4;
        if width == 0 || height == 0 || pixels.len() != expected {
            return Err(format!("缩略图尺寸不匹配：{} != {}", pixels.len(), expected));
        }
        if index >= self.previews.len() {
            return Err(format!("缩略图索引越界：{index}"));
        }
        let (texture, bind_group) = match self.previews[index].take() {
            Some(old) if old.width == width && old.height == height => (old.texture, old.bind_group),
            _ => {
                let texture = create_rgba_texture(&self.device, width, height, "preview thumbnail");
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
                (texture, bind_group)
            }
        };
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
        self.previews[index] = Some(PreviewTexture { texture, bind_group, width, height });
        Ok(())
    }

    pub fn set_active_preview(&mut self, index: usize) {
        if index < self.previews.len() {
            self.active_preview = index;
        }
    }

    pub fn active_preview(&self) -> usize {
        self.active_preview
    }

    pub fn image_aspect(&self) -> f32 {
        self.image_aspect
    }

    pub fn sort(&self) -> GallerySort {
        self.sort
    }

    pub fn set_sort(&mut self, sort: GallerySort) {
        self.sort = sort;
    }

    pub fn set_previews_visible(&mut self, visible: bool) {
        self.previews_visible = visible;
    }

    pub fn toggle_previews_visible(&mut self) {
        self.previews_visible = !self.previews_visible;
    }

    fn preview_bar_height(&self) -> u32 {
        if self.previews.is_empty() {
            COLLAPSED_BAR_HEIGHT
        } else if self.previews_visible {
            PREVIEW_BAR_HEIGHT
        } else {
            COLLAPSED_BAR_HEIGHT
        }
    }

    pub fn is_in_preview_bar(&self, y: f32) -> bool {
        let main_height = self.height.saturating_sub(self.preview_bar_height()).max(1);
        y >= main_height as f32
    }

    fn visible_thumbs_width(&self) -> u32 {
        self.width.saturating_sub(ARROW_WIDTH).saturating_sub(THUMBS_START)
    }

    fn visible_mini_width(&self) -> u32 {
        self.width.saturating_sub(ARROW_WIDTH).saturating_sub(MINI_THUMBS_START)
    }

    fn max_scroll(&self) -> u32 {
        if self.previews.is_empty() {
            return 0;
        }
        if self.previews_visible {
            let needed = self.previews.len() as u32 * THUMB_STEP;
            let max = needed.saturating_sub(self.visible_thumbs_width());
            (max / THUMB_STEP) * THUMB_STEP
        } else {
            let needed = self.previews.len() as u32 * MINI_THUMB_STEP;
            let max = needed.saturating_sub(self.visible_mini_width());
            (max / MINI_THUMB_STEP) * MINI_THUMB_STEP
        }
    }

    pub fn scroll_previews(&mut self, steps: i32) {
        let (step, max_scroll, current) = if self.previews_visible {
            (THUMB_STEP, self.max_scroll(), self.preview_scroll)
        } else {
            (MINI_THUMB_STEP, self.max_scroll(), self.mini_scroll)
        };
        let max_steps = (max_scroll / step) as i64;
        let current_step = (current / step) as i64;
        let next = (current_step + steps as i64).clamp(0, max_steps) as u32 * step;
        if self.previews_visible {
            self.preview_scroll = next;
        } else {
            self.mini_scroll = next;
        }
    }

    pub fn ensure_preview_visible(&mut self, index: usize) {
        if index >= self.previews.len() {
            return;
        }
        let (step, size, visible, current) = if self.previews_visible {
            (THUMB_STEP, THUMB_WIDTH, self.visible_thumbs_width(), self.preview_scroll)
        } else {
            (MINI_THUMB_STEP, MINI_THUMB_WIDTH, self.visible_mini_width(), self.mini_scroll)
        };
        if visible == 0 {
            return;
        }
        let offset = index as u32 * step;
        let next = if offset < current {
            offset
        } else if offset + size > current + visible {
            let needed = offset + size - visible;
            ((needed + step - 1) / step) * step
        } else {
            current
        };
        let max = self.max_scroll();
        if self.previews_visible {
            self.preview_scroll = next.min(max);
        } else {
            self.mini_scroll = next.min(max);
        }
    }

    pub fn reorder_previews(&mut self, order: &[usize]) {
        if order.len() > self.previews.len() {
            return;
        }
        let mut old = std::mem::take(&mut self.previews);
        let mut reordered = Vec::with_capacity(order.len());
        for &source in order {
            reordered.push(if source < old.len() {
                std::mem::replace(&mut old[source], None)
            } else {
                None
            });
        }
        self.previews = reordered;
        self.preview_scroll = 0;
        self.mini_scroll = 0;
        self.close_menu();
    }

    pub fn preview_hit_test(&self, x: f32, y: f32) -> PreviewAction {
        let bar_height = self.preview_bar_height();
        let main_height = self.height.saturating_sub(bar_height).max(1);
        if y < main_height as f32 || x < 0.0 {
            return PreviewAction::MainView;
        }
        if x < PREVIEW_BUTTON_WIDTH as f32 {
            return PreviewAction::Toggle;
        }
        if self.previews.is_empty() {
            return PreviewAction::MainView;
        }
        if !self.previews_visible {
            if x >= self.width.saturating_sub(ARROW_WIDTH) as f32 {
                return PreviewAction::ScrollRight;
            }
            let offset = x - MINI_THUMBS_START as f32 + self.mini_scroll as f32;
            if offset < 0.0 {
                return PreviewAction::MainView;
            }
            let index = (offset / MINI_THUMB_STEP as f32) as usize;
            return if index < self.previews.len()
                && offset - index as f32 * MINI_THUMB_STEP as f32 <= MINI_THUMB_WIDTH as f32
            {
                PreviewAction::Select(index)
            } else {
                PreviewAction::MainView
            };
        }
        if x < (PREVIEW_BUTTON_WIDTH + SORT_BUTTON_WIDTH) as f32 {
            return PreviewAction::ToggleSort;
        }
        if x < (PREVIEW_BUTTON_WIDTH + SORT_BUTTON_WIDTH + MODE_BUTTON_WIDTH) as f32 {
            return PreviewAction::ToggleMode;
        }
        if x < (PREVIEW_BUTTON_WIDTH + SORT_BUTTON_WIDTH + MODE_BUTTON_WIDTH + COMPARE_BUTTON_WIDTH) as f32 {
            return PreviewAction::ToggleCompare;
        }
        if x < CONTROLS_END as f32 {
            return PreviewAction::ScrollLeft;
        }
        if x >= self.width.saturating_sub(ARROW_WIDTH) as f32 {
            return PreviewAction::ScrollRight;
        }
        let offset = x - THUMBS_START as f32 + self.preview_scroll as f32;
        if offset < 0.0 {
            return PreviewAction::MainView;
        }
        let index = (offset / THUMB_STEP as f32) as usize;
        if index < self.previews.len() && offset - index as f32 * THUMB_STEP as f32 <= THUMB_WIDTH as f32 {
            PreviewAction::Select(index)
        } else {
            PreviewAction::MainView
        }
    }

    pub fn open_menu(&mut self, index: usize, x: f32, y: f32) {
        if index >= self.previews.len() || !self.previews_visible {
            return;
        }
        self.menu_visible = true;
        self.menu_index = index;
        self.menu_x = (x as u32).min(self.width.saturating_sub(MENU_WIDTH));
        self.menu_y = (y as u32).min(self.height.saturating_sub((MENU_ITEMS as u32) * MENU_ITEM_HEIGHT));
        self.menu_hover = None;
    }

    pub fn close_menu(&mut self) {
        self.menu_visible = false;
        self.menu_hover = None;
    }

    pub fn menu_visible(&self) -> bool {
        self.menu_visible
    }

    pub fn menu_hit_test(&self, x: f32, y: f32) -> GalleryMenuAction {
        if !self.menu_visible {
            return GalleryMenuAction::None;
        }
        let local_x = x as u32;
        let local_y = y as u32;
        if local_x < self.menu_x
            || local_x >= self.menu_x + MENU_WIDTH
            || local_y < self.menu_y
            || local_y >= self.menu_y + MENU_ITEMS as u32 * MENU_ITEM_HEIGHT
        {
            return GalleryMenuAction::None;
        }
        let row = (local_y - self.menu_y) / MENU_ITEM_HEIGHT;
        match row {
            0 => GalleryMenuAction::Delete,
            1 => GalleryMenuAction::Compare,
            _ => GalleryMenuAction::None,
        }
    }

    pub fn menu_target(&self) -> usize {
        self.menu_index
    }

    pub fn set_menu_hover(&mut self, action: GalleryMenuAction) {
        self.menu_hover = Some(action);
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
        let uniforms = [
            state.yaw,
            state.pitch,
            state.fov,
            aspect,
            state.mode.as_u32() as f32,
            state.photo_zoom,
            state.pan_x,
            state.pan_y,
            self.image_aspect,
            self.width as f32,
            main_height as f32,
            1.0,
        ];
        self.queue
            .write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&uniforms));

        let compare_on = self.compare_mode.is_on() && self.compare_active;
        let split_uniforms = if compare_on && self.compare_mode == CompareMode::Split {
            let half = (self.width / 2).max(1) as f32;
            let mut split = uniforms;
            split[3] = half / main_height.max(1) as f32;
            split[9] = half;
            Some(split)
        } else {
            None
        };
        if compare_on {
            let mut compare_uniforms = split_uniforms.unwrap_or(uniforms);
            compare_uniforms[8] = self.compare_image_aspect;
            compare_uniforms[11] = if self.compare_mode == CompareMode::Overlay {
                0.5
            } else {
                1.0
            };
            self.queue.write_buffer(
                &self.compare_uniform_buffer,
                0,
                bytemuck::cast_slice(&compare_uniforms),
            );
            if let Some(split) = split_uniforms {
                self.queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&split));
            }
        }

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
            pass.set_pipeline(&self.pipeline);
            match self.compare_mode {
                CompareMode::Off | CompareMode::Overlay => {
                    pass.set_viewport(0.0, 0.0, self.width as f32, main_height as f32, 0.0, 1.0);
                    pass.set_bind_group(0, &self.bind_group, &[]);
                    pass.draw(0..3, 0..1);
                    if compare_on && self.compare_mode == CompareMode::Overlay {
                        pass.set_bind_group(0, &self.compare_bind_group, &[]);
                        pass.draw(0..3, 0..1);
                    }
                }
                CompareMode::Split => {
                    if compare_on {
                        let half = (self.width / 2).max(1);
                        let right_width = self.width.saturating_sub(half);
                        pass.set_viewport(0.0, 0.0, half as f32, main_height as f32, 0.0, 1.0);
                        pass.set_bind_group(0, &self.bind_group, &[]);
                        pass.draw(0..3, 0..1);
                        pass.set_viewport(half as f32, 0.0, right_width as f32, main_height as f32, 0.0, 1.0);
                        pass.set_bind_group(0, &self.compare_bind_group, &[]);
                        pass.draw(0..3, 0..1);
                    } else {
                        pass.set_viewport(0.0, 0.0, self.width as f32, main_height as f32, 0.0, 1.0);
                        pass.set_bind_group(0, &self.bind_group, &[]);
                        pass.draw(0..3, 0..1);
                    }
                }
            }
            pass.set_viewport(0.0, 0.0, self.width as f32, self.height as f32, 0.0, 1.0);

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
            if !self.previews.is_empty() && !self.previews_visible {
                let mini_y = bar_y + (bar_height - MINI_THUMB_HEIGHT) / 2;
                let visible = self.visible_mini_width();
                let visible_right = self.width.saturating_sub(ARROW_WIDTH);
                let first = (self.mini_scroll / MINI_THUMB_STEP) as usize;
                let last = (first + (visible / MINI_THUMB_STEP) as usize + 1).min(self.previews.len());
                for index in first..last {
                    let x = MINI_THUMBS_START + index as u32 * MINI_THUMB_STEP - self.mini_scroll;
                    if x + MINI_THUMB_WIDTH > visible_right {
                        break;
                    }
                    let border = if index == self.active_preview {
                        &self.border_active.bind_group
                    } else {
                        &self.border_inactive.bind_group
                    };
                    Self::draw_rect(&mut pass, &self.preview_pipeline, border, x, mini_y, MINI_THUMB_WIDTH, MINI_THUMB_HEIGHT);
                    let thumb = self.previews[index]
                        .as_ref()
                        .map(|v| &v.bind_group)
                        .unwrap_or(&self.placeholder_thumb.bind_group);
                    Self::draw_rect(&mut pass, &self.preview_pipeline, thumb, x + 1, mini_y + 1, MINI_THUMB_WIDTH - 2, MINI_THUMB_HEIGHT - 2);
                }
                Self::draw_rect(
                    &mut pass,
                    &self.preview_pipeline,
                    &self.label_right.bind_group,
                    visible_right + (ARROW_WIDTH - self.label_right.width) / 2,
                    bar_y + (bar_height - self.label_right.height) / 2,
                    self.label_right.width,
                    self.label_right.height,
                );
            }
            if self.previews_visible && !self.previews.is_empty() {
                let label_y = bar_y + (bar_height - self.label_name.height) / 2;
                let sort_x = PREVIEW_BUTTON_WIDTH;
                let sort_label = match self.sort {
                    GallerySort::Name => &self.label_name,
                    GallerySort::Time => &self.label_time,
                };
                Self::draw_rect(
                    &mut pass,
                    &self.preview_pipeline,
                    &sort_label.bind_group,
                    sort_x + (SORT_BUTTON_WIDTH.saturating_sub(sort_label.width)) / 2,
                    label_y,
                    sort_label.width.min(SORT_BUTTON_WIDTH),
                    sort_label.height,
                );
                let mode_x = PREVIEW_BUTTON_WIDTH + SORT_BUTTON_WIDTH;
                let mode_label = if state.mode.as_u32() == 1 {
                    &self.label_photo
                } else {
                    &self.label_pano
                };
                Self::draw_rect(
                    &mut pass,
                    &self.preview_pipeline,
                    &mode_label.bind_group,
                    mode_x + (MODE_BUTTON_WIDTH.saturating_sub(mode_label.width)) / 2,
                    label_y,
                    mode_label.width.min(MODE_BUTTON_WIDTH),
                    mode_label.height,
                );

                let visible = self.visible_thumbs_width();
                let visible_right = self.width.saturating_sub(ARROW_WIDTH);
                let first = (self.preview_scroll / THUMB_STEP) as usize;
                let last = (first + (visible / THUMB_STEP) as usize + 1).min(self.previews.len());
                let thumb_y = bar_y + (bar_height - THUMB_HEIGHT) / 2;
                for index in first..last {
                    let x = THUMBS_START + index as u32 * THUMB_STEP - self.preview_scroll;
                    if x + THUMB_WIDTH > visible_right {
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
                    let thumbnail = self.previews[index]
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

                let cmp_x = PREVIEW_BUTTON_WIDTH + SORT_BUTTON_WIDTH + MODE_BUTTON_WIDTH;
                Self::draw_rect(
                    &mut pass,
                    &self.preview_pipeline,
                    &self.label_cmp.bind_group,
                    cmp_x + (COMPARE_BUTTON_WIDTH.saturating_sub(self.label_cmp.width)) / 2,
                    label_y,
                    self.label_cmp.width.min(COMPARE_BUTTON_WIDTH),
                    self.label_cmp.height,
                );
                if self.compare_mode.is_on() {
                    Self::draw_rect(
                        &mut pass,
                        &self.preview_pipeline,
                        &self.border_active.bind_group,
                        cmp_x,
                        bar_y + bar_height - 3,
                        COMPARE_BUTTON_WIDTH,
                        3,
                    );
                }

                let arrow_x = PREVIEW_BUTTON_WIDTH + SORT_BUTTON_WIDTH + MODE_BUTTON_WIDTH + COMPARE_BUTTON_WIDTH;
                Self::draw_rect(
                    &mut pass,
                    &self.preview_pipeline,
                    &self.label_left.bind_group,
                    arrow_x + (ARROW_WIDTH - self.label_left.width) / 2,
                    label_y,
                    self.label_left.width,
                    self.label_left.height,
                );
                Self::draw_rect(
                    &mut pass,
                    &self.preview_pipeline,
                    &self.label_right.bind_group,
                    visible_right + (ARROW_WIDTH - self.label_right.width) / 2,
                    label_y,
                    self.label_right.width,
                    self.label_right.height,
                );

                let max_scroll = self.max_scroll();
                if max_scroll > 0 && visible > 8 {
                    let slider = ((visible * visible / (visible + max_scroll)).max(8)).min(visible);
                    let slider_x = THUMBS_START
                        + (self.preview_scroll as f32 / max_scroll as f32 * (visible - slider) as f32) as u32;
                    Self::draw_rect(
                        &mut pass,
                        &self.preview_pipeline,
                        &self.border_active.bind_group,
                        slider_x,
                        bar_y + bar_height - 4,
                        slider,
                        3,
                    );
                }
            }

            if self.menu_visible {
                let menu_h = MENU_ITEMS as u32 * MENU_ITEM_HEIGHT;
                Self::draw_rect(
                    &mut pass,
                    &self.preview_pipeline,
                    &self.panel.bind_group,
                    self.menu_x,
                    self.menu_y,
                    MENU_WIDTH,
                    menu_h,
                );
                Self::draw_rect(
                    &mut pass,
                    &self.preview_pipeline,
                    &self.border_active.bind_group,
                    self.menu_x,
                    self.menu_y,
                    MENU_WIDTH,
                    2,
                );
                let items = [
                    (&self.label_delete, GalleryMenuAction::Delete),
                    (&self.label_compare, GalleryMenuAction::Compare),
                ];
                for (row, (label, action)) in items.iter().enumerate() {
                    let item_y = self.menu_y + row as u32 * MENU_ITEM_HEIGHT;
                    if self.menu_hover == Some(*action) {
                        Self::draw_rect(
                            &mut pass,
                            &self.preview_pipeline,
                            &self.border_inactive.bind_group,
                            self.menu_x + 1,
                            item_y + 1,
                            MENU_WIDTH - 2,
                            MENU_ITEM_HEIGHT - 2,
                        );
                    }
                    Self::draw_rect(
                        &mut pass,
                        &self.preview_pipeline,
                        &label.bind_group,
                        self.menu_x + 8,
                        item_y + (MENU_ITEM_HEIGHT - label.height) / 2,
                        label.width,
                        label.height,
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
