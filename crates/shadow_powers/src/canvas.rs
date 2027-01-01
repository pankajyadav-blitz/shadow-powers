use crate::looks::CanvasMaterial;
use crate::painted_textures::{PaintedTextures, SPRITE_COLUMNS, SPRITE_ROWS, Sprite};
use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;

/// Everything that moves and glows (particles, trails, bolts, cloth, weather) is painted into one mesh each frame.
#[derive(Resource, Default)]
pub struct Canvas {
    corners: Vec<[f32; 3]>,
    shapes: Vec<[f32; 2]>,
    sprite_places: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    indices: Vec<u32>,
    pub eye: Vec3,
    pub right: Vec3,
    pub up: Vec3,
}

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub struct CanvasSystems;

#[derive(Component)]
struct CanvasMesh;

pub fn plugin(app: &mut App) {
    app.init_resource::<Canvas>().add_systems(Startup, hang_canvas).add_systems(PostUpdate, show_canvas.in_set(CanvasSystems));
}

/// Light adds to the picture; paint covers it.
pub fn light(color: LinearRgba, strength: f32) -> [f32; 4] {
    [color.red * strength, color.green * strength, color.blue * strength, 0.0]
}

pub fn paint(color: LinearRgba, opacity: f32) -> [f32; 4] {
    [color.red * opacity, color.green * opacity, color.blue * opacity, opacity]
}

/// Marks a shape that is drawn by its own soft border and not by a sprite.
const NO_SPRITE: [[f32; 2]; 4] = [[-1.0; 2]; 4];

impl Canvas {
    fn quad(&mut self, corners: [Vec3; 4], shapes: [[f32; 2]; 4], colors: [[f32; 4]; 4]) {
        self.painted_quad(corners, shapes, NO_SPRITE, colors);
    }

    fn painted_quad(&mut self, corners: [Vec3; 4], shapes: [[f32; 2]; 4], sprite_places: [[f32; 2]; 4], colors: [[f32; 4]; 4]) {
        let first = self.corners.len() as u32;
        self.corners.extend(corners.map(|corner| corner.to_array()));
        self.shapes.extend(shapes);
        self.sprite_places.extend(sprite_places);
        self.colors.extend(colors);
        self.indices.extend([0, 1, 2, 0, 2, 3].map(|index| first + index));
    }

    pub fn disc(&mut self, center: Vec3, radius: f32, color: [f32; 4]) {
        let (right, up) = (self.right * radius, self.up * radius);
        self.quad(
            [center - right - up, center + right - up, center + right + up, center - right + up],
            [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]],
            [color; 4],
        );
    }

    /// A small painted picture that faces the camera, turned by an angle.
    pub fn sprite(&mut self, sprite: Sprite, center: Vec3, radius: f32, turn: f32, color: [f32; 4]) {
        let (sine, cosine) = turn.sin_cos();
        let right = (self.right * cosine + self.up * sine) * radius;
        let up = (self.up * cosine - self.right * sine) * radius;
        let cell = sprite.cell();
        let corner = |right: usize, down: usize| [(cell % SPRITE_COLUMNS + right) as f32 / SPRITE_COLUMNS as f32, (cell / SPRITE_COLUMNS + down) as f32 / SPRITE_ROWS as f32];
        self.painted_quad(
            [center - right - up, center + right - up, center + right + up, center - right + up],
            [[0.0; 2]; 4],
            [corner(0, 1), corner(1, 1), corner(1, 0), corner(0, 0)],
            [color; 4],
        );
    }

    pub fn streak(&mut self, from: Vec3, to: Vec3, radius: f32, color: [f32; 4]) {
        self.ribbon(&[(from, radius, color), (to, radius, color)]);
    }

    /// A soft line that always faces the camera. Each point: place, half width, color.
    pub fn ribbon(&mut self, points: &[(Vec3, f32, [f32; 4])]) {
        for pair in points.windows(2) {
            let [(from, from_width, from_color), (to, to_width, to_color)] = [pair[0], pair[1]];
            let side = (to - from).cross(self.eye - from).normalize_or_zero();
            self.quad(
                [from - side * from_width, from + side * from_width, to + side * to_width, to - side * to_width],
                [[0.0, -1.0], [0.0, 1.0], [0.0, 1.0], [0.0, -1.0]],
                [from_color, from_color, to_color, to_color],
            );
        }
    }

    /// A soft ring lying on the floor.
    pub fn floor_ring(&mut self, center: Vec3, radius: f32, half_width: f32, color: [f32; 4]) {
        const CORNERS: usize = 40;
        let spoke = |corner: usize| {
            let (sine, cosine) = (corner as f32 / CORNERS as f32 * std::f32::consts::TAU).sin_cos();
            Vec3::new(cosine, 0.0, sine)
        };
        for corner in 0..CORNERS {
            let (from, to) = (spoke(corner), spoke(corner + 1));
            let (inner, outer) = (radius - half_width, radius + half_width);
            self.quad(
                [center + from * inner, center + from * outer, center + to * outer, center + to * inner],
                [[0.0, -1.0], [0.0, 1.0], [0.0, 1.0], [0.0, -1.0]],
                [color; 4],
            );
        }
    }

    /// A flat sheet between two edges with no soft border.
    pub fn sheet(&mut self, edges: &[(Vec3, Vec3, [f32; 4])]) {
        for pair in edges.windows(2) {
            let [(from_a, from_b, from_color), (to_a, to_b, to_color)] = [pair[0], pair[1]];
            self.quad([from_a, from_b, to_b, to_a], [[0.0; 2]; 4], [from_color, from_color, to_color, to_color]);
        }
    }
}

fn hang_canvas(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<CanvasMaterial>>, textures: Res<PaintedTextures>) {
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0f32; 3]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[2.0f32; 2]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[-1.0f32; 2]; 3])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0f32; 4]; 3])
        .with_inserted_indices(Indices::U32(vec![0, 1, 2]));
    commands.spawn((
        CanvasMesh,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(CanvasMaterial {
            sprites: textures.sprites.clone(),
        })),
        NoFrustumCulling,
        Transform::default(),
    ));
}

fn show_canvas(mut canvas: ResMut<Canvas>, mut meshes: ResMut<Assets<Mesh>>, canvas_mesh: Single<&Mesh3d, With<CanvasMesh>>, camera: Single<&Transform, With<Camera3d>>) {
    if canvas.indices.is_empty() {
        canvas.quad([Vec3::ZERO; 4], [[2.0; 2]; 4], [[0.0; 4]; 4]);
    }
    if let Some(mut mesh) = meshes.get_mut(&canvas_mesh.0) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, std::mem::take(&mut canvas.corners));
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, std::mem::take(&mut canvas.shapes));
        mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, std::mem::take(&mut canvas.sprite_places));
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, std::mem::take(&mut canvas.colors));
        mesh.insert_indices(Indices::U32(std::mem::take(&mut canvas.indices)));
    }
    canvas.eye = camera.translation;
    canvas.right = *camera.right();
    canvas.up = *camera.up();
}
