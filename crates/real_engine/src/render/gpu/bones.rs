//! The matrices of bones, for models that move, and random numbers. They share a
//! texture, because WebGL2 has few.

use super::*;

/// Also in `shaders`.
pub(super) const BONES_WIDTH: u32 = 1024;
/// The random numbers are in the first rows. Also in `shaders`.
pub(super) const NOISE_ROWS: u32 = (NOISE_SIZE * NOISE_SIZE) as u32 / BONES_WIDTH;
/// What every graphics card can do.
const BONES_HEIGHT: u32 = 2048 - NOISE_ROWS;
/// `shaders` counts on this size.
const NOISE_SIZE: usize = 256;

/// "SplitMix64" by Sebastiano Vigna.
pub(in crate::render) fn noise_cell(x: usize, y: usize) -> u8 {
    let cell = (y % NOISE_SIZE) * NOISE_SIZE + x % NOISE_SIZE + 1;
    let mut state = (cell as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    state = (state ^ (state >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    (state >> 56) as u8
}

/// Random numbers for the shaders, in whole cells, one after the other. Each texel
/// also has those of the cells right of it and below, so a smooth noise takes one
/// look at it. Working them out in the shader takes some compilers minutes.
fn noise() -> Vec<Vec4> {
    let cells = (0..NOISE_SIZE).flat_map(|y| (0..NOISE_SIZE).map(move |x| (x, y)));
    let around = |(x, y)| {
        let near = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
        Vec4::from(near.map(|(x, y)| noise_cell(x, y) as f32 / 255.0))
    };
    cells.map(around).collect()
}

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

/// A texture with the random numbers and room for so many rows of bones.
pub(super) fn make_bone_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    rows: u32,
) -> wgpu::Texture {
    let size = (BONES_WIDTH, NOISE_ROWS + rows.min(BONES_HEIGHT));
    let texture = make_number_texture(device, "bones and noise", size);
    write_rows(queue, &texture, 0, &noise());
    texture
}

/// Writes whole rows, starting at row `first`.
pub(super) fn write_rows(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    first: u32,
    texels: &[Vec4],
) {
    let mut to = texture.as_image_copy();
    to.origin.y = first;
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(BONES_WIDTH * size_of::<Vec4>() as u32),
        rows_per_image: None,
    };
    let rows = texels.len() as u32 / BONES_WIDTH;
    let bytes = bytemuck::cast_slice(texels);
    queue.write_texture(to, bytes, layout, extent((BONES_WIDTH, rows)));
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
