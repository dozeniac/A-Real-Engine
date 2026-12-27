// Maps made of tiles.

// How many tiles a block has on each side, see tiles.rs.
const BLOCK_SIDE: f32 = 64.0;

// A block of a map. Its region says which tiles it shows, counted from the
// middle of the map, and one unit of its matrix is one tile.
@vertex
fn vs_tiles(@builtin(vertex_index) index: u32, i: InstanceIn) -> Varyings {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0));
    var plain = i;
    plain.m0.w = 0.0;
    // Neighbours work out their common corners from the same numbers, so
    // nothing opens between them.
    let place = select(i.region.xy, i.region.zw, corners[index] > vec2<f32>(0.5));
    var out: Varyings;
    let world = model_matrix(plain) * vec4<f32>(place, 0.0, 1.0);
    out.clip = globals.view_proj * world;
    out.world = world.xyz;
    out.normal = i.m0.xyz;
    out.origin = i.m1.xyz;
    out.uv = place - floor(i.region.xy / BLOCK_SIDE) * BLOCK_SIDE;
    out.spot = out.uv;
    out.color = i.color;
    return out;
}

@fragment
fn fs_tiles(in: Varyings) -> @location(0) vec4<f32> {
    let step_x = dpdx(in.spot);
    let step_y = dpdy(in.spot);
    let place = clamp(in.uv, vec2<f32>(0.0), vec2<f32>(BLOCK_SIDE - 0.0001));
    let tile = floor(place);
    let code = vec4<u32>(textureLoad(surface_texture, vec2<i32>(tile), 0) * 255.0 + 0.5);
    let first = code.x + code.y * 256u;
    if first == 0u {
        discard;
    }
    let frames = (code.z >> 4u) + 1u;
    let frame = u32(globals.camera.w * f32(code.w) / 8.0) % frames;
    let grid = vec2<u32>(u32(material.options.z), u32(material.options.w));
    let number = first + frame;
    let start = vec2<f32>(f32(number % grid.x), f32(number / grid.x));
    let mirrored = (code.z & 1u) != 0u;
    let upside_down = (code.z & 2u) != 0u;
    let turned = (code.z & 4u) != 0u;

    // Where this is on the picture of the tile, down from its left upper
    // corner.
    let inner = place - tile;
    var on = vec2<f32>(inner.x, 1.0 - inner.y);
    if upside_down {
        on.y = 1.0 - on.y;
    }
    if mirrored {
        on.x = 1.0 - on.x;
    }
    if turned {
        on = vec2<f32>(on.y, 1.0 - on.x);
    }
    let size = vec2<f32>(textureDimensions(color_texture)) / vec2<f32>(grid);
    var level = 0.0;
    if material.options.y > 0.5 {
        on = (floor(min(on, vec2<f32>(0.9999)) * size) + 0.5) / size;
    } else {
        // Every tile chooses for itself how small its picture is, and keeps
        // away from its edge, behind which another one begins.
        let steps = max(length(step_x * size), length(step_y * size));
        // WebGL cannot say how many sizes there are, but smooth images have all.
        let most = log2(min(size.x, size.y));
        level = clamp(log2(max(steps, 0.0001)) - 0.4, 0.0, max(most, 0.0));
        let edge = min(vec2<f32>(0.5 * exp2(ceil(level))) / size, vec2<f32>(0.5));
        on = clamp(on, edge, 1.0 - edge);
    }
    let uv = (start + on) / vec2<f32>(grid);
    var color = textureSampleLevel(color_texture, color_sampler, uv, level) * in.color;
    let glows = (code.z & 8u) != 0u;
    if !glows && globals.flat_light.w > 0.5 && color.a > 0.0 {
        var bumps = textureSampleLevel(normal_texture, color_sampler, uv, level).xyz * 2.0 - 1.0;
        if turned {
            bumps = vec3<f32>(bumps.y, -bumps.x, bumps.z);
        }
        if mirrored {
            bumps.x = -bumps.x;
        }
        if upside_down {
            bumps.y = -bumps.y;
        }
        let n = normalize(in.normal) * bumps.x + normalize(in.origin) * bumps.y
            + vec3<f32>(0.0, 0.0, max(bumps.z, 0.01));
        var world = in.world;
        if material.options.y > 0.5 {
            // One pixel at a time, like sprites.
            let missing = (floor(inner * size) + 0.5) / size - inner;
            world += in.normal * missing.x + in.origin * missing.y;
        }
        let light = light_on_sprite(world, normalize(n), material.options.x);
        color = vec4<f32>(color.rgb * light, color.a);
    }
    return vec4<f32>(encode_target(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), color.a);
}
