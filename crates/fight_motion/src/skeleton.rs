use glam::{Quat, Vec3};
use serde::Deserialize;

use crate::error::MotionError;

#[derive(Clone, Debug)]
pub struct BoneRest {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: Vec3,
    pub rotation: Quat,
    pub world_translation: Vec3,
    pub world_rotation: Quat,
}

#[derive(Clone, Debug)]
pub struct Skeleton {
    bones: Vec<BoneRest>,
    parents_first: Vec<usize>,
}

impl Skeleton {
    pub fn from_bones(bones: Vec<BoneRest>) -> Result<Self, MotionError> {
        let mut parents_first = Vec::with_capacity(bones.len());
        let mut is_placed = vec![false; bones.len()];
        while parents_first.len() < bones.len() {
            let placed_before = parents_first.len();
            for (index, bone) in bones.iter().enumerate() {
                let is_parent_ready = bone.parent.is_none_or(|parent| is_placed.get(parent) == Some(&true));
                if !is_placed[index] && is_parent_ready {
                    is_placed[index] = true;
                    parents_first.push(index);
                }
            }
            if parents_first.len() == placed_before {
                return Err(MotionError::BrokenModel("bones form a loop"));
            }
        }
        Ok(Self { bones, parents_first })
    }

    pub fn from_glb(bytes: &[u8]) -> Result<Self, MotionError> {
        let nodes = read_glb_nodes(bytes)?;
        let mut parent_nodes = vec![None; nodes.len()];
        for (index, node) in nodes.iter().enumerate() {
            for &child in &node.children {
                *parent_nodes.get_mut(child).ok_or(MotionError::BrokenModel("a child node is missing"))? = Some(index);
            }
        }
        let is_bone = |node: &GlbNode| node.name == "Root" || node.name.starts_with("Bip01") || node.name.starts_with("Hang_");
        let bone_nodes: Vec<usize> = (0..nodes.len()).filter(|&index| is_bone(&nodes[index])).collect();
        let bones = bone_nodes
            .iter()
            .map(|&index| {
                let node = &nodes[index];
                let (world_translation, world_rotation) = world_transform(&nodes, &parent_nodes, index);
                BoneRest {
                    name: node.name.clone(),
                    parent: parent_nodes[index].and_then(|parent| bone_nodes.iter().position(|&bone| bone == parent)),
                    translation: node.translation.into(),
                    rotation: Quat::from_array(node.rotation).normalize(),
                    world_translation,
                    world_rotation,
                }
            })
            .collect();
        Self::from_bones(bones)
    }

    pub fn bones(&self) -> &[BoneRest] {
        &self.bones
    }

    pub fn bone_index(&self, name: &str) -> Option<usize> {
        self.bones.iter().position(|bone| bone.name == name)
    }

    pub(crate) fn parents_first(&self) -> &[usize] {
        &self.parents_first
    }

    pub(crate) fn expect_bone(&self, name: &str) -> Result<usize, MotionError> {
        self.bone_index(name).ok_or_else(|| MotionError::MissingBone(name.to_owned()))
    }
}

#[derive(Deserialize)]
struct GlbScene {
    nodes: Vec<GlbNode>,
}

#[derive(Deserialize)]
struct GlbNode {
    #[serde(default)]
    name: String,
    #[serde(default)]
    children: Vec<usize>,
    #[serde(default)]
    translation: [f32; 3],
    #[serde(default = "unit_scale")]
    scale: [f32; 3],
    #[serde(default = "no_rotation")]
    rotation: [f32; 4],
}

fn unit_scale() -> [f32; 3] {
    [1.0; 3]
}

fn no_rotation() -> [f32; 4] {
    [0.0, 0.0, 0.0, 1.0]
}

fn read_glb_nodes(bytes: &[u8]) -> Result<Vec<GlbNode>, MotionError> {
    if bytes.get(..4) != Some(b"glTF") {
        return Err(MotionError::BrokenModel("not a glb file"));
    }
    let length_bytes = bytes.get(12..16).and_then(|length| length.try_into().ok());
    let length = u32::from_le_bytes(length_bytes.ok_or(MotionError::BrokenModel("the file is cut short"))?) as usize;
    let text = bytes.get(20..20 + length).ok_or(MotionError::BrokenModel("the file is cut short"))?;
    Ok(serde_json::from_slice::<GlbScene>(text)?.nodes)
}

fn world_transform(nodes: &[GlbNode], parents: &[Option<usize>], index: usize) -> (Vec3, Quat) {
    let node = &nodes[index];
    let mut position = Vec3::from(node.translation);
    let mut rotation = Quat::from_array(node.rotation);
    let mut above = parents[index];
    while let Some(parent) = above {
        let turn = Quat::from_array(nodes[parent].rotation);
        position = Vec3::from(nodes[parent].translation) + turn * (Vec3::from(nodes[parent].scale) * position);
        rotation = turn * rotation;
        above = parents[parent];
    }
    (position, rotation.normalize())
}
