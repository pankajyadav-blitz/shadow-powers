//! The world is drawn at a size of its own. One pass then adds the glow and the sun rays, grades the colours
//! and fits it to the window, and the menus go on top in full sharpness.

use crate::arena::{ArenaStage, Grading};
use crate::looks::PICTURE_RANGE;
use crate::quality::{PictureQuality, QualityLevel};
use crate::warriors::WarriorStage;
use crate::view::View;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{CameraOutputMode, CameraUpdateSystems, ImageRenderTarget, MsaaWriteback, NormalizedRenderTarget, RenderTarget};
use bevy::core_pipeline::FullscreenShader;
use bevy::core_pipeline::schedule::{Core2d, Core2dSystems, Core3d, Core3dSystems};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::render_resource::binding_types::{sampler, texture_2d, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery};
use bevy::render::sync_world::RenderEntity;
use bevy::render::render_asset::{RenderAssets, prepare_assets};
use bevy::render::texture::{CachedTexture, GpuImage, OutputColorAttachment, TextureCache};
use bevy::render::view::{ExtractedView, ViewTarget, ViewTargetAttachments, prepare_view_attachments, prepare_view_targets};
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};

const GLOW_FORMAT: TextureFormat = TextureFormat::Rg11b10Ufloat;
const RAY_FORMAT: TextureFormat = TextureFormat::R8Unorm;
const GLOW_COPIES: u32 = 5;
const SUN_DISTANCE: f32 = 250.0;
const BRIGHTEST_FLASH: f32 = 420.0;

/// The camera that draws the arena and the fighters.
#[derive(Component)]
pub struct WorldCamera;

/// The camera of the window: it shows the finished world and the menus.
#[derive(Component)]
struct WindowCamera;

struct WorldSize {
    share: f32,
    pixels_maximum: f32,
    samples: Msaa,
    format: TextureFormat,
}

/// Four fighters take longer to draw, so the world behind the words gets fewer points.
const SHARE_WITH_FOUR_FIGHTERS: f32 = 0.78;

fn world_size(level: QualityLevel, is_crowded: bool) -> WorldSize {
    let (share, pixels_maximum, samples, format) = match level {
        QualityLevel::Low => (0.72, 1280.0 * 720.0, Msaa::Off, TextureFormat::Rgba8UnormSrgb),
        QualityLevel::Medium => (if is_crowded { SHARE_WITH_FOUR_FIGHTERS } else { 1.0 }, 2560.0 * 1440.0, Msaa::Sample4, TextureFormat::Rgba8UnormSrgb),
        QualityLevel::High => (1.0, 3840.0 * 2160.0, Msaa::Sample4, TextureFormat::Rgba16Float),
    };
    WorldSize {
        share,
        pixels_maximum,
        samples,
        format,
    }
}

#[derive(Resource, Clone, Copy, Default, ShaderType)]
struct FinishLook {
    shadow_tint: Vec3,
    exposure: f32,
    light_tint: Vec3,
    contrast: f32,
    glow_tint: Vec3,
    saturation: f32,
    ray_color: Vec3,
    vignette: f32,
    flash: Vec3,
    shimmer: f32,
    sun_place: Vec2,
    glow_threshold: f32,
    clock_seconds: f32,
    picture_range: f32,
    width_to_height: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<FinishLook>()
        .add_systems(Startup, place_window_camera)
        .add_systems(PostUpdate, (fit_world_to_window.before(CameraUpdateSystems), choose_finish));
    app.sub_app_mut(RenderApp)
        .init_resource::<PictureViews>()
        .init_resource::<FinishUniform>()
        .init_resource::<SpecializedRenderPipelines<PicturePipelines>>()
        .add_systems(RenderStartup, prepare_pipelines)
        .add_systems(ExtractSchedule, receive_look)
        .add_systems(
            Render,
            (
                register_world_picture
                    .in_set(RenderSystems::PrepareViews)
                    .after(prepare_assets::<GpuImage>)
                    .after(prepare_view_attachments)
                    .before(prepare_view_targets),
                prepare_textures.in_set(RenderSystems::PrepareResources),
            ),
        )
        .add_systems(Core3d, gather_glow.in_set(Core3dSystems::PostProcess))
        .add_systems(Core2d, finish_picture.in_set(Core2dSystems::PostProcess));
}

fn place_window_camera(mut commands: Commands) {
    commands.spawn((Camera2d, WindowCamera, Msaa::Off, Tonemapping::None, IsDefaultUiCamera));
}

/// Everything the camera of the world needs besides its place.
pub fn world_camera() -> impl Bundle {
    (
        WorldCamera,
        Camera {
            order: -1,
            output_mode: CameraOutputMode::Skip,
            msaa_writeback: MsaaWriteback::Off,
            ..default()
        },
        Tonemapping::None,
    )
}

fn fit_world_to_window(
    quality: Res<PictureQuality>,
    warriors: Res<WarriorStage>,
    window: Single<Ref<Window>>,
    mut images: ResMut<Assets<Image>>,
    camera: Single<(&mut RenderTarget, &mut Msaa), With<WorldCamera>>,
    mut shown: Local<Option<(UVec2, TextureFormat)>>,
) {
    let WorldSize {
        share,
        pixels_maximum,
        samples,
        format,
    } = world_size(quality.level, warriors.orders.iter().flatten().count() > 2);
    let window_size = window.physical_size().max(UVec2::ONE).as_vec2();
    let scale = share.min((pixels_maximum / window_size.element_product()).sqrt());
    let size = (window_size * scale).round().as_uvec2().max(UVec2::splat(64));
    let (mut target, mut msaa) = camera.into_inner();
    if *msaa != samples {
        *msaa = samples;
    }
    if *shown == Some((size, format)) && !window.is_changed() {
        return;
    }
    *shown = Some((size, format));
    let mut picture = Image::new_target_texture(size.x, size.y, format, None);
    picture.data = None;
    picture.asset_usage = RenderAssetUsages::RENDER_WORLD;
    picture.copy_on_resize = false;
    *target = RenderTarget::Image(ImageRenderTarget {
        handle: images.add(picture),
        scale_factor: size.y as f32 / window.height().max(1.0),
    });
}

fn choose_finish(
    time: Res<Time>,
    stage: Res<ArenaStage>,
    view: Res<View>,
    quality: Res<PictureQuality>,
    camera: Single<(&Camera, &Transform), With<WorldCamera>>,
    mut finish: ResMut<FinishLook>,
) {
    let (camera, eye) = *camera;
    let Grading {
        exposure,
        contrast,
        saturation,
        shadow_tint,
        light_tint,
        glow_tint,
        glow_strength,
        glow_threshold,
        ray_strength,
        vignette,
        shimmer,
    } = stage.arena().grading;
    let (sun, sun_color) = (stage.sun(), stage.arena().sun_color);
    let sun_ahead = eye.forward().dot(sun);
    let sun_place = camera.world_to_ndc(&GlobalTransform::from(*eye), eye.translation + sun * SUN_DISTANCE).unwrap_or(Vec3::splat(9.0));
    let flash = stage.flash();
    *finish = FinishLook {
        shadow_tint,
        exposure,
        light_tint,
        contrast,
        glow_tint: glow_tint * glow_strength,
        saturation,
        ray_color: sun_color * ray_strength * (sun_ahead * 2.5).clamp(0.0, 1.0) * stage.brightness(),
        vignette: vignette + view.punch() * 0.25,
        flash: (flash / BRIGHTEST_FLASH).clamp_length_max(0.16),
        shimmer: if quality.level.is_simple() { 0.0 } else { shimmer },
        sun_place: Vec2::new(sun_place.x * 0.5 + 0.5, 0.5 - sun_place.y * 0.5),
        glow_threshold,
        clock_seconds: time.elapsed_secs_wrapped(),
        picture_range: PICTURE_RANGE,
        width_to_height: camera.logical_target_size().map_or(1.78, |size| size.x / size.y.max(1.0)),
    };
}

#[derive(Resource, Default)]
struct PictureViews {
    world: Option<Entity>,
    window: Option<Entity>,
}

#[derive(Resource, Default)]
struct FinishUniform(UniformBuffer<FinishLook>);

#[derive(Component)]
struct PictureTextures {
    glows: Vec<CachedTexture>,
    rays: [CachedTexture; 2],
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum PicturePass {
    Gather,
    Shrink,
    Spread,
    CatchSun,
    StretchSun,
    Finish { format: TextureFormat, smooths_edges: bool },
}

#[derive(Resource)]
struct PicturePipelines {
    small_layout: BindGroupLayoutDescriptor,
    finish_layout: BindGroupLayoutDescriptor,
    sampler: Sampler,
    vertex: VertexState,
    shader: Handle<Shader>,
}

impl SpecializedRenderPipeline for PicturePipelines {
    type Key = PicturePass;

    fn specialize(&self, pass: PicturePass) -> RenderPipelineDescriptor {
        let is_added = pass == PicturePass::Spread;
        let (entry, format) = match pass {
            PicturePass::Gather => ("gather", GLOW_FORMAT),
            PicturePass::Shrink => ("shrink", GLOW_FORMAT),
            PicturePass::Spread => ("spread", GLOW_FORMAT),
            PicturePass::CatchSun => ("catch_sun", RAY_FORMAT),
            PicturePass::StretchSun => ("stretch_sun", RAY_FORMAT),
            PicturePass::Finish { format, .. } => ("finish", format),
        };
        let smooths_edges = matches!(pass, PicturePass::Finish { smooths_edges: true, .. });
        let is_finish = matches!(pass, PicturePass::Finish { .. });
        let added = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };
        RenderPipelineDescriptor {
            label: Some(format!("picture_{entry}").into()),
            layout: vec![if is_finish { self.finish_layout.clone() } else { self.small_layout.clone() }],
            vertex: self.vertex.clone(),
            fragment: Some(FragmentState {
                shader: self.shader.clone(),
                shader_defs: [(smooths_edges, "SMOOTHS_EDGES"), (is_finish, "FINISHES")]
                    .into_iter()
                    .filter_map(|(is_wanted, name)| is_wanted.then(|| name.into()))
                    .collect(),
                entry_point: Some(entry.into()),
                targets: vec![Some(ColorTargetState {
                    format,
                    blend: is_added.then_some(BlendState { color: added, alpha: added }),
                    write_mask: ColorWrites::ALL,
                })],
                ..default()
            }),
            ..default()
        }
    }
}

fn prepare_pipelines(mut commands: Commands, device: Res<RenderDevice>, assets: Res<AssetServer>, full_screen: Res<FullscreenShader>) {
    let picture = || texture_2d(TextureSampleType::Float { filterable: true });
    commands.insert_resource(PicturePipelines {
        small_layout: BindGroupLayoutDescriptor::new(
            "picture_small_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (uniform_buffer::<FinishLook>(false), sampler(SamplerBindingType::Filtering), picture()),
            ),
        ),
        finish_layout: BindGroupLayoutDescriptor::new(
            "picture_finish_layout",
            &BindGroupLayoutEntries::sequential(
                ShaderStages::FRAGMENT,
                (
                    uniform_buffer::<FinishLook>(false),
                    sampler(SamplerBindingType::Filtering),
                    picture(),
                    picture(),
                    picture(),
                ),
            ),
        ),
        sampler: device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..default()
        }),
        vertex: full_screen.to_vertex_state(),
        shader: assets.load("embedded://shaders/picture.wesl"),
    });
}

fn receive_look(
    look: Extract<Res<FinishLook>>,
    world: Extract<Query<RenderEntity, With<WorldCamera>>>,
    window: Extract<Query<RenderEntity, With<WindowCamera>>>,
    mut uniform: ResMut<FinishUniform>,
    mut views: ResMut<PictureViews>,
) {
    uniform.0.set(**look);
    *views = PictureViews {
        world: world.iter().next(),
        window: window.iter().next(),
    };
}

/// Bevy leaves out a camera that skips its output unless the target is known, so the world would stay black.
fn register_world_picture(views: Res<PictureViews>, cameras: Query<&ExtractedCamera>, images: Res<RenderAssets<GpuImage>>, mut attachments: ResMut<ViewTargetAttachments>) {
    let Some(target) = views.world.and_then(|world| cameras.get(world).ok()?.target.as_ref()) else { return };
    let NormalizedRenderTarget::Image(picture) = target else { return };
    if let Some(picture) = images.get(&picture.handle) {
        attachments.insert(target.clone(), OutputColorAttachment::new(picture.texture_view.clone(), picture.view_format()));
    }
}

fn prepare_textures(
    mut commands: Commands,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut cache: ResMut<TextureCache>,
    mut uniform: ResMut<FinishUniform>,
    views: Res<PictureViews>,
    cameras: Query<&ExtractedCamera>,
) {
    uniform.0.write_buffer(&device, &queue);
    let Some((world, size)) = views.world.and_then(|world| cameras.get(world).ok()?.physical_target_size.map(|size| (world, size))) else {
        return;
    };
    let mut small_picture = |shrinking: u32, format: TextureFormat| {
        cache.get(
            &device,
            TextureDescriptor {
                label: Some("picture_small"),
                size: Extent3d {
                    width: size.x.div_ceil(shrinking).max(1),
                    height: size.y.div_ceil(shrinking).max(1),
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
        )
    };
    let textures = PictureTextures {
        glows: (0..GLOW_COPIES).map(|copy| small_picture(4 << copy, GLOW_FORMAT)).collect(),
        rays: [small_picture(8, RAY_FORMAT), small_picture(8, RAY_FORMAT)],
    };
    commands.entity(world).insert(textures);
}

/// Everything one small pass needs besides what it reads and where it writes.
struct PassKit<'a> {
    pipelines: &'a PicturePipelines,
    cache: &'a PipelineCache,
    device: &'a RenderDevice,
    uniform: BindingResource<'a>,
}

impl PassKit<'_> {
    fn draw(&self, encoder: &mut CommandEncoder, pipeline: &RenderPipeline, bindings: &BindGroup, target: &TextureView, keeps_target: bool) {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("picture_pass"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: if keeps_target { LoadOp::Load } else { LoadOp::Clear(Default::default()) },
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, bindings, &[]);
        pass.draw(0..3, 0..1);
    }

    fn small_bindings(&self, source: &TextureView) -> BindGroup {
        self.device.create_bind_group(
            "picture_small",
            &self.cache.get_bind_group_layout(&self.pipelines.small_layout),
            &BindGroupEntries::sequential((self.uniform.clone(), &self.pipelines.sampler, source)),
        )
    }
}

fn gather_glow(
    view: ViewQuery<(&ViewTarget, &PictureTextures)>,
    pipelines: Option<Res<PicturePipelines>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    uniform: Res<FinishUniform>,
    mut special: ResMut<SpecializedRenderPipelines<PicturePipelines>>,
    mut context: RenderContext,
) {
    let (target, textures) = view.into_inner();
    let (Some(pipelines), Some(uniform)) = (pipelines, uniform.0.binding()) else { return };
    let passes = [PicturePass::Gather, PicturePass::Shrink, PicturePass::Spread, PicturePass::CatchSun, PicturePass::StretchSun];
    let ready = passes.map(|pass| cache.get_render_pipeline(special.specialize(&cache, &pipelines, pass)));
    let [Some(gather), Some(shrink), Some(spread), Some(catch_sun), Some(stretch_sun)] = ready else { return };
    let kit = PassKit {
        pipelines: &pipelines,
        cache: &cache,
        device: &device,
        uniform,
    };
    let encoder = context.command_encoder();
    let glows: Vec<&TextureView> = textures.glows.iter().map(|glow| &glow.default_view).collect();
    let [caught, stretched] = [0, 1].map(|index| &textures.rays[index].default_view);
    let world = kit.small_bindings(target.main_texture_view());
    kit.draw(encoder, gather, &world, glows[0], false);
    for pair in glows.windows(2) {
        kit.draw(encoder, shrink, &kit.small_bindings(pair[0]), pair[1], false);
    }
    for pair in glows.windows(2).rev() {
        kit.draw(encoder, spread, &kit.small_bindings(pair[1]), pair[0], true);
    }
    kit.draw(encoder, catch_sun, &world, caught, false);
    kit.draw(encoder, stretch_sun, &kit.small_bindings(caught), stretched, false);
}

fn finish_picture(
    window: ViewQuery<(&ViewTarget, &ExtractedView)>,
    worlds: Query<(&ViewTarget, &PictureTextures, &Msaa)>,
    views: Res<PictureViews>,
    pipelines: Option<Res<PicturePipelines>>,
    cache: Res<PipelineCache>,
    device: Res<RenderDevice>,
    uniform: Res<FinishUniform>,
    mut special: ResMut<SpecializedRenderPipelines<PicturePipelines>>,
    mut context: RenderContext,
) {
    let is_window = views.window == Some(window.entity());
    let (target, window_view) = window.into_inner();
    let (Some(pipelines), Some(uniform), Some((world, textures, msaa))) = (pipelines, uniform.0.binding(), views.world.and_then(|world| worlds.get(world).ok())) else {
        return;
    };
    let pass = PicturePass::Finish {
        format: window_view.target_format,
        smooths_edges: msaa.samples() == 1,
    };
    let Some(pipeline) = cache.get_render_pipeline(special.specialize(&cache, &pipelines, pass)).filter(|_| is_window) else { return };
    let kit = PassKit {
        pipelines: &pipelines,
        cache: &cache,
        device: &device,
        uniform,
    };
    let bindings = device.create_bind_group(
        "picture_finish",
        &cache.get_bind_group_layout(&pipelines.finish_layout),
        &BindGroupEntries::sequential((
            kit.uniform.clone(),
            &pipelines.sampler,
            world.main_texture_view(),
            &textures.glows[0].default_view,
            &textures.rays[1].default_view,
        )),
    );
    kit.draw(context.command_encoder(), pipeline, &bindings, target.main_texture_view(), false);
}
