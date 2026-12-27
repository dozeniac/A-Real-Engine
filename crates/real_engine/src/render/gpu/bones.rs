//! The matrices of bones, for models that move.

use super::*;

/// Also in `shaders`.
pub(super) const BONES_WIDTH: u32 = 1024;
/// What every graphics card can do.
pub(super) const BONES_HEIGHT: u32 = 2048;

/// Adds the matrices of a character's bones. They replace its own place.
pub(super) fn place_bones(
    world: &World,
    model: &mut Model,
    entities: &[Option<Entity>],
    bones: &mut Vec<Vec4>,
) {
    let mesh = world.resource::<Assets<Mesh>>().get(model.renderer.mesh);
    let Some(skin) = mesh.and_then(|mesh| mesh.skin.as_ref()) else {
        return;
    };
    let fits = bones.len() + skin.bones.len() * 3 <= (BONES_WIDTH * BONES_HEIGHT) as usize;
    if entities.len() != skin.bones.len() || !fits {
        return;
    }
    let own = model.matrix;
    model.bones = Some(bones.len() as u32);
    for (index, (bone, entity)) in skin.bones.iter().zip(entities).enumerate() {
        let place = entity.and_then(|entity| world.get::<GlobalTransform>(entity));
        let matrix = place.map_or(own, |place| place.0 * bone.bind);
        if index == 0 {
            model.matrix = matrix;
        }
        let rows = matrix.transpose();
        bones.extend([rows.x_axis, rows.y_axis, rows.z_axis]);
    }
}

pub(super) fn make_bone_texture(device: &wgpu::Device, height: u32) -> wgpu::Texture {
    make_number_texture(device, "bones", (BONES_WIDTH, height))
}

pub(super) fn make_number_texture(
    device: &wgpu::Device,
    label: &str,
    size: (u32, u32),
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent(size),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}
