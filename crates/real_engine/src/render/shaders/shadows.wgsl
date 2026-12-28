// Whether the sun reaches a place, read from the shadow maps.

// From here to there, the next wider shadow map takes over, as a share of the
// way from the middle of a map to its edge.
const MAP_BLEND: vec2<f32> = vec2<f32>(0.8, 0.95);

// Where something is in a shadow map: from -1 to 1, and its depth.
fn in_shadow_map(world: vec3<f32>, map: i32) -> vec3<f32> {
    let place = (globals.light_view_proj * vec4<f32>(world, 1.0)).xyz;
    let area = globals.shadow_maps[map];
    return vec3<f32>((place.xy - area.xy) * area.z, place.z - area.w);
}

// The sharpest shadow map that shows a place.
fn shadow_map_at(world: vec3<f32>) -> i32 {
    var map = 0;
    for (; map < 3; map++) {
        let place = in_shadow_map(world, map);
        if max(abs(place.x), abs(place.y)) < MAP_BLEND.y || globals.shadow_maps[map + 1].z == 0.0 {
            break;
        }
    }
    return map;
}

// Shadows are looked for this far from where the surface is, see views.wgsl.
var<private> shadow_shift: vec3<f32> = vec3<f32>(0.0);

// The shadow on a thing whose material may do without.
fn shadow_on(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    if material.slant.w > 0.5 {
        return 1.0;
    }
    return shadow(world + shadow_shift, normal);
}

fn shadow(world: vec3<f32>, normal: vec3<f32>) -> f32 {
    let strength = globals.sun_direction.w * globals.shadows.z;
    if strength <= 0.0 {
        return 1.0;
    }
    // The sampler already blends four pixels, so a spread of zero is still
    // smooth, and looking once is enough.
    let texel = globals.shadows.x * globals.shadows.y;
    let looks = select(9, 1, texel <= 0.0);
    var map = shadow_map_at(world);
    var lit = 0.0;
    // How much is still to be found out: all of it, or what the next map adds.
    var share = 1.0;
    for (var turn = 0; turn < 2; turn++) {
        // A little out of the surface, or it would shade itself.
        let size = 2.0 * globals.shadows.x / globals.shadow_maps[map].z;
        let clip = in_shadow_map(world + normal * (0.01 + size * max(globals.shadows.y, 1.0)), map);
        let uv = clip.xy * vec2<f32>(0.5, -0.5) + 0.5;
        var open = 0.0;
        for (var k = 0; k < looks; k++) {
            open += textureSampleCompareLevel(
                shadow_map, shadow_sampler,
                uv + vec2<f32>(f32(k % 3 - 1), f32(k / 3 - 1)) * texel, map, clip.z);
        }
        open /= f32(looks);
        let edge = max(abs(clip.x), abs(clip.y));
        if map == 3 || globals.shadow_maps[min(map + 1, 3)].z == 0.0 {
            // Behind the last map, everything is lit.
            lit += share * mix(open, 1.0, smoothstep(0.85, 1.0, edge));
            break;
        }
        let next = smoothstep(MAP_BLEND.x, MAP_BLEND.y, edge) * share;
        lit += (share - next) * open;
        share = next;
        if share <= 0.0 || turn == 1 {
            lit += share * open;
            break;
        }
        map += 1;
    }
    return mix(1.0, lit, strength);
}
