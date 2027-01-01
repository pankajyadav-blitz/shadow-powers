use bevy::mesh::{MeshAttributeCompressionFlags, MeshCompressionArgs, MeshVertexBufferLayoutRef};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError};
use bevy::shader::ShaderRef;

pub const WARRIOR_COUNT_MAXIMUM: usize = 4;
pub const LIMBS_PER_WARRIOR: usize = 16;
pub const LIMB_COUNT_MAXIMUM: usize = WARRIOR_COUNT_MAXIMUM * LIMBS_PER_WARRIOR;
pub const FLOOR_LIGHT_COUNT_MAXIMUM: usize = 8;

/// Keep in step with `shared.wesl`.
pub const PICTURE_RANGE: f32 = 2.0;

pub fn plugin(app: &mut App) {
    app.add_plugins((
        MaterialPlugin::<ArenaLayerMaterial>::default(),
        MaterialPlugin::<FloorMaterial>::default(),
        MaterialPlugin::<ShadowBodyMaterial>::default(),
        MaterialPlugin::<GlowShellMaterial>::default(),
        MaterialPlugin::<MistMaterial>::default(),
        MaterialPlugin::<CanvasMaterial>::default(),
    ));
    // The other shaders import it by name, so nothing else keeps it loaded.
    std::mem::forget(app.world().resource::<AssetServer>().load::<Shader>("embedded://shaders/shared.wesl"));
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct LayerLook {
    pub haze_color: Vec3,
    pub haze: f32,
    pub light: f32,
    pub highlight_boost: f32,
    /// The part of the packed picture that holds the painting.
    pub height_share: f32,
    /// How much of the sun this layer keeps back: none for the open sky.
    pub cover: f32,
    pub haze_start: f32,
    pub haze_depth: f32,
    pub haze_height: f32,
    pub liquid: f32,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ArenaLayerMaterial {
    #[uniform(0)]
    pub look: LayerLook,
    #[texture(1)]
    #[sampler(2)]
    pub picture: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    pub grain: Handle<Image>,
    pub alpha_mode: AlphaMode,
}

impl Material for ArenaLayerMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://shaders/arena_layer.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        self.alpha_mode
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        _key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.primitive.cull_mode = None;
        if let (1, Some(fragment)) = (descriptor.multisample.count, &mut descriptor.fragment) {
            fragment.shader_defs.push("ONE_SAMPLE".into());
        }
        Ok(())
    }
}

/// Each warrior: place, then how many limbs are in use. A limb start carries the limb's radius.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct FloorLook {
    pub sun: Vec3,
    pub brightness: f32,
    pub sun_color: Vec3,
    pub shadow_strength: f32,
    pub light_count: u32,
    pub wetness: f32,
    pub ripples: f32,
    pub sky_height_share: f32,
    pub warriors: [Vec4; WARRIOR_COUNT_MAXIMUM],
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
    #[texture(3)]
    #[sampler(4)]
    pub grain: Handle<Image>,
    #[texture(5)]
    #[sampler(6)]
    pub sky: Handle<Image>,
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
    pub sun: Vec3,
    pub sheen: f32,
    pub sun_color: Vec3,
    pub flash_place: Vec3,
    pub flash_color: LinearRgba,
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
    #[texture(1)]
    #[sampler(2)]
    pub grain: Handle<Image>,
}

impl Material for MistMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://shaders/mist.wesl".into()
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
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone, Default)]
pub struct CanvasMaterial {
    #[texture(1)]
    #[sampler(2)]
    pub sprites: Handle<Image>,
}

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

/// Places stay as they are: Bevy loses the box that packed places need once a mesh lives only on the graphics card.
pub fn packed_mesh_parts() -> MeshCompressionArgs {
    let mut parts = MeshCompressionArgs::regular();
    parts.compress_attributes.remove(MeshAttributeCompressionFlags::COMPRESS_POSITION);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::PrimitiveTopology;

    #[test]
    fn a_packed_mesh_keeps_its_size_on_the_graphics_card() {
        let places = vec![[-1.0, 0.0, 2.0], [3.0, 1.0, 2.0], [0.0, 5.0, 4.0]];
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD).with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, places);
        mesh.compress_mesh(&packed_mesh_parts()).expect("a plain mesh can be packed");
        let sent = mesh.take_gpu_data().expect("the mesh was not sent before");
        assert_eq!(sent.final_aabb.map(|size| (size.min.to_array(), size.max.to_array())), Some(([-1.0, 0.0, 2.0], [3.0, 5.0, 4.0])));
    }
}
