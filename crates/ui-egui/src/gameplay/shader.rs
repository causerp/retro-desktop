//! GPU pixel-art shaders.
//!
//! Each selected shader is described as a lazy list of passes. Resources are
//! created only for the shader currently in use; `video_shader = none` never
//! enters this module's render path.

use std::sync::{Arc, Mutex};

use eframe::egui_wgpu::{CallbackTrait, ScreenDescriptor};
use eframe::wgpu;
use egui::{epaint::PaintCallbackInfo, Rect, Ui};

const SUPEREAGLE: &str = include_str!("shaders/supereagle.wgsl");
const MMPX: &str = include_str!("shaders/mmpx.wgsl");
const TWOSAI: &str = include_str!("shaders/2xsai.wgsl");
const BICUBIC: &str = include_str!("shaders/bicubic.wgsl");
const XBRZ: &str = include_str!("shaders/xbrz.wgsl");

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ShaderKind {
    SuperEagle,
    Mmpx,
    TwoxSai,
    Bicubic,
    Xbrz,
}

#[derive(Clone, Copy)]
enum PassSize {
    Viewport,
    Factor(u32),
}

#[derive(Clone, Copy)]
enum Axis {
    Viewport,
    Input,
}

struct PassSpec {
    entry: &'static str,
    size: PassSize,
    axes: Option<(Axis, Axis)>,
    linear: bool,
}

const SUPEREAGLE_PASSES: &[PassSpec] = &[PassSpec {
    entry: "supereagle",
    size: PassSize::Viewport,
    axes: None,
    linear: false,
}];
const MMPX_PASSES: &[PassSpec] = &[
    PassSpec {
        entry: "shader",
        size: PassSize::Factor(2),
        axes: None,
        linear: false,
    },
    PassSpec {
        entry: "bicubic",
        size: PassSize::Viewport,
        axes: None,
        linear: false,
    },
];
const TWOSAI_PASSES: &[PassSpec] = &[
    PassSpec {
        entry: "shader",
        size: PassSize::Factor(2),
        axes: None,
        linear: false,
    },
    PassSpec {
        entry: "bicubic_y",
        size: PassSize::Viewport,
        axes: Some((Axis::Input, Axis::Viewport)),
        linear: false,
    },
    PassSpec {
        entry: "bicubic_x",
        size: PassSize::Viewport,
        axes: Some((Axis::Viewport, Axis::Input)),
        linear: false,
    },
];
const BICUBIC_PASSES: &[PassSpec] = &[PassSpec {
    entry: "bicubic",
    size: PassSize::Viewport,
    axes: None,
    linear: false,
}];
const XBRZ_PASSES: &[PassSpec] = &[
    PassSpec {
        entry: "xbrz",
        size: PassSize::Factor(4),
        axes: None,
        linear: false,
    },
    PassSpec {
        entry: "composite",
        size: PassSize::Viewport,
        axes: None,
        linear: true,
    },
];

impl ShaderKind {
    pub(crate) fn from_key(key: &str) -> Option<Self> {
        match key {
            "super_eagle" => Some(Self::SuperEagle),
            "mmpx" => Some(Self::Mmpx),
            "2xsai" => Some(Self::TwoxSai),
            "bicubic" => Some(Self::Bicubic),
            "xbrz" => Some(Self::Xbrz),
            _ => None,
        }
    }

    fn index(self) -> usize {
        match self {
            Self::SuperEagle => 0,
            Self::Mmpx => 1,
            Self::TwoxSai => 2,
            Self::Bicubic => 3,
            Self::Xbrz => 4,
        }
    }

    fn source(self) -> &'static str {
        match self {
            Self::SuperEagle => SUPEREAGLE,
            Self::Mmpx => MMPX,
            Self::TwoxSai => TWOSAI,
            Self::Bicubic => BICUBIC,
            Self::Xbrz => XBRZ,
        }
    }

    fn passes(self) -> &'static [PassSpec] {
        match self {
            Self::SuperEagle => SUPEREAGLE_PASSES,
            Self::Mmpx => MMPX_PASSES,
            Self::TwoxSai => TWOSAI_PASSES,
            Self::Bicubic => BICUBIC_PASSES,
            Self::Xbrz => XBRZ_PASSES,
        }
    }
}

struct Target {
    view: wgpu::TextureView,
    composite_bind: wgpu::BindGroup,
    size: [u32; 2],
}

struct KindState {
    pipelines: Vec<Option<wgpu::RenderPipeline>>,
    targets: Vec<Option<Target>>,
    inputs: Vec<Option<wgpu::BindGroup>>,
    composite: Option<wgpu::RenderPipeline>,
}

impl KindState {
    fn new(passes: usize) -> Self {
        Self {
            pipelines: (0..passes).map(|_| None).collect(),
            targets: (0..passes).map(|_| None).collect(),
            inputs: (0..passes).map(|_| None).collect(),
            composite: None,
        }
    }
}

struct State {
    kinds: [Option<KindState>; 5],
    layout: Option<wgpu::BindGroupLayout>,
    sampler: Option<wgpu::Sampler>,
    sampler_linear: Option<wgpu::Sampler>,
    target_format: Option<wgpu::TextureFormat>,
}

pub(crate) struct GameShader {
    state: Arc<Mutex<State>>,
}

impl Default for GameShader {
    fn default() -> Self {
        Self {
            state: Arc::new(Mutex::new(State {
                kinds: [None, None, None, None, None],
                layout: None,
                sampler: None,
                sampler_linear: None,
                target_format: None,
            })),
        }
    }
}

impl GameShader {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint(
        &self,
        ui: &Ui,
        rect: Rect,
        view: wgpu::TextureView,
        size: [u32; 2],
        target_format: wgpu::TextureFormat,
        target_size: [u32; 2],
        kind: ShaderKind,
    ) {
        let cb = GameShaderCallback {
            state: self.state.clone(),
            view: Arc::new(view),
            source_size: size,
            target_format,
            target_size,
            kind,
        };
        let callback = eframe::egui_wgpu::Callback::new_paint_callback(rect, cb);
        ui.painter().add(egui::Shape::Callback(callback));
    }
}

struct GameShaderCallback {
    state: Arc<Mutex<State>>,
    view: Arc<wgpu::TextureView>,
    source_size: [u32; 2],
    target_format: wgpu::TextureFormat,
    target_size: [u32; 2],
    kind: ShaderKind,
}

fn make_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("gpu-shader-bind-layout"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

#[allow(clippy::too_many_arguments)]
fn make_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
    entry: &str,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("gpu-shader-pipeline-layout"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl CallbackTrait for GameShaderCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _screen_descriptor: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        _resources: &mut eframe::egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let mut st = self.state.lock().unwrap();
        if st.target_format != Some(self.target_format) {
            st.kinds = [None, None, None, None, None];
            st.layout = None;
            st.target_format = Some(self.target_format);
        }
        if st.layout.is_none() {
            st.layout = Some(make_layout(device));
            st.sampler = Some(device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("gpu-shader-sampler"),
                mag_filter: wgpu::FilterMode::Nearest,
                min_filter: wgpu::FilterMode::Nearest,
                ..Default::default()
            }));
            st.sampler_linear = Some(device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("gpu-shader-sampler-linear"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }));
        }

        let index = self.kind.index();
        if st.kinds[index].is_none() {
            st.kinds[index] = Some(KindState::new(self.kind.passes().len()));
        }
        let layout = st.layout.clone().unwrap();
        let sampler = st.sampler.clone().unwrap();
        let sampler_linear = st.sampler_linear.clone().unwrap();
        let format = self.target_format;
        let kind_state = st.kinds[index].as_mut().unwrap();

        if kind_state.composite.is_none() {
            let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("gpu-shader-module"),
                source: wgpu::ShaderSource::Wgsl(self.kind.source().into()),
            });
            kind_state.composite =
                Some(make_pipeline(device, &module, &layout, format, "composite"));
            for (i, pass) in self.kind.passes().iter().enumerate() {
                if kind_state.pipelines[i].is_none() {
                    kind_state.pipelines[i] =
                        Some(make_pipeline(device, &module, &layout, format, pass.entry));
                }
            }
        }

        let mut previous_size = self.source_size;
        for (i, pass) in self.kind.passes().iter().enumerate() {
            let base = if i == 0 {
                self.source_size
            } else {
                previous_size
            };
            let out_size = match pass.axes {
                Some((x, y)) => [
                    match x {
                        Axis::Viewport => self.target_size[0],
                        Axis::Input => base[0],
                    },
                    match y {
                        Axis::Viewport => self.target_size[1],
                        Axis::Input => base[1],
                    },
                ],
                None => match pass.size {
                    PassSize::Viewport => self.target_size,
                    PassSize::Factor(factor) => [
                        base[0].saturating_mul(factor),
                        base[1].saturating_mul(factor),
                    ],
                },
            };
            let need = kind_state.targets[i]
                .as_ref()
                .is_none_or(|t| t.size != out_size);
            if need {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("gpu-shader-target"),
                    size: wgpu::Extent3d {
                        width: out_size[0].max(1),
                        height: out_size[1].max(1),
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                let composite_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("gpu-shader-composite-bind"),
                    layout: &layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                    ],
                });
                kind_state.targets[i] = Some(Target {
                    view,
                    composite_bind,
                    size: out_size,
                });
            }

            let input_view: &wgpu::TextureView = if i == 0 {
                &self.view
            } else {
                &kind_state.targets[i - 1].as_ref().unwrap().view
            };
            let input_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("gpu-shader-input-bind"),
                layout: &layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(input_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(if pass.linear {
                            &sampler_linear
                        } else {
                            &sampler
                        }),
                    },
                ],
            });
            kind_state.inputs[i] = Some(input_bind);
            let target = kind_state.targets[i].as_ref().unwrap();
            let input_bind = kind_state.inputs[i].as_ref().unwrap();
            let mut pass_encoder = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("gpu-shader-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &target.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass_encoder.set_pipeline(kind_state.pipelines[i].as_ref().unwrap());
            pass_encoder.set_bind_group(0, input_bind, &[]);
            pass_encoder.draw(0..6, 0..1);
            previous_size = out_size;
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _resources: &eframe::egui_wgpu::CallbackResources,
    ) {
        let st = self.state.lock().unwrap();
        let Some(kind_state) = st.kinds[self.kind.index()].as_ref() else {
            return;
        };
        let Some(target) = kind_state.targets.last().and_then(Option::as_ref) else {
            return;
        };
        if let Some(composite) = &kind_state.composite {
            pass.set_pipeline(composite);
            pass.set_bind_group(0, &target.composite_bind, &[]);
            pass.draw(0..6, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn shader_keys_cover_combobox_values() {
        for key in ["super_eagle", "mmpx", "2xsai", "bicubic"] {
            assert!(super::ShaderKind::from_key(key).is_some(), "{key}");
        }
        assert!(super::ShaderKind::from_key("xbrz").is_some());
        assert!(super::ShaderKind::from_key("none").is_none());
    }

    #[test]
    fn shader_wgsl_is_valid() {
        for (name, source) in [
            ("supereagle", super::SUPEREAGLE),
            ("mmpx", super::MMPX),
            ("2xsai", super::TWOSAI),
            ("bicubic", super::BICUBIC),
            ("xbrz", super::XBRZ),
        ] {
            let module = naga::front::wgsl::parse_str(source)
                .unwrap_or_else(|e| panic!("{name}: parse WGSL: {e}"));
            let mut validator = naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            );
            validator
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}: validate WGSL: {e:?}"));
        }
    }
}
