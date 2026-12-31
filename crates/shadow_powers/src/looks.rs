use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

pub const LIMB_COUNT_MAXIMUM: usize = 40;
pub const FLOOR_LIGHT_COUNT_MAXIMUM: usize = 6;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<ArenaLayerMaterial>::default(),
        MaterialPlugin::<FloorMaterial>::default(),
        MaterialPlugin::<ShadowBodyMaterial>::default(),
        MaterialPlugin::<GlowShellMaterial>::default(),
        MaterialPlugin::<MistMaterial>::default(),
        MaterialPlugin::<CanvasMaterial>::default(),
    ));
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct LayerLook {
    pub light: f32,
    pub highlight_boost: f32,
    pub unused_a: f32,
    pub unused_b: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ArenaLayerMaterial {
    #[uniform(0)]
    pub look: LayerLook,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
    pub alpha_mode: AlphaMode,
}

impl Material for ArenaLayerMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://shaders/arena_layer.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }
}

/// eye: distance, height, reach. picture_range: low, high, brightness, shadow strength. counts: limbs, lights.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct FloorLook {
    pub eye: Vec4,
    pub picture_range: Vec4,
    pub sun: Vec4,
    pub counts: Vec4,
    pub limb_starts: [Vec4; LIMB_COUNT_MAXIMUM],
    pub limb_ends: [Vec4; LIMB_COUNT_MAXIMUM],
    pub light_places: [Vec4; FLOOR_LIGHT_COUNT_MAXIMUM],
    pub light_colors: [Vec4; FLOOR_LIGHT_COUNT_MAXIMUM],
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct FloorMaterial {
    #[uniform(0)]
    pub look: FloorLook,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
}

impl Material for FloorMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://shaders/floor.wesl".into()
    }
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct BodyLook {
    pub edge_light: LinearRgba,
    pub interior: LinearRgba,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct ShadowBodyMaterial {
    #[uniform(0)]
    pub look: BodyLook,
}

impl Material for ShadowBodyMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://shaders/shadow_body.wesl".into()
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct GlowLook {
    pub color: LinearRgba,
    pub width: f32,
    pub depth_push: f32,
    pub unused_a: f32,
    pub unused_b: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct GlowShellMaterial {
    #[uniform(0)]
    pub look: GlowLook,
}

impl Material for GlowShellMaterial {
    fn vertex_shader() -> ShaderRef {
        "embedded://shaders/glow_shell.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://shaders/glow_shell.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = Some(Face::Front);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct MistLook {
    pub color: LinearRgba,
    pub offset: f32,
    pub unused_a: f32,
    pub unused_b: f32,
    pub unused_c: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct MistMaterial {
    #[uniform(0)]
    pub look: MistLook,
}

impl Material for MistMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://shaders/mist.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Blend
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct CanvasMaterial {}

impl Material for CanvasMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://shaders/canvas.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}
