// Sprites, the 2D lights on them, and billboards of particles.

fn sprite_corner(index: u32, i: InstanceIn) -> Varyings {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 1.0));
    let corner = corners[index];
    var out: Varyings;
    let world = model_matrix(i) * vec4<f32>(corner.x - 0.5, 0.5 - corner.y, 0.0, 1.0);
    out.clip = globals.view_proj * world;
    out.world = world.xyz;
    out.normal = vec3<f32>(0.0, 0.0, 1.0);
    out.uv = mix(i.region.xy, i.region.zw, corner);
    out.color = i.color;
    out.origin = i.m3.xyz;
    return out;
}

// How much of a light arrives along one ray, `far` away from it.
fn flat_ray(light: FlatLight, row: i32, slot: f32, far: f32) -> f32 {
    let place = select(slot - 1024.0 * floor(slot / 1024.0), clamp(slot, 0.0, 1023.0), light.way.w > 0.5);
    let first = floor(place);
    let rays = textureLoad(extra_map, vec2<i32>(min(i32(first), 1023), row), 0);
    let into = max(vec2<f32>(far) - rays.xz, vec2<f32>(0.0));
    let behind = vec2<f32>(far) - rays.yw;
    // Light gets weaker inside of a thing, and behind it there is none.
    let inside = into / light.shade.w;
    let glow = 1.0 / (1.0 + inside * inside);
    let gone = clamp(behind / light.shade.z, vec2<f32>(0.0), vec2<f32>(1.0));
    let open = select(glow, gone * gone, behind > vec2<f32>(0.0));
    return mix(open.x, open.y, place - first);
}

fn flat_shadow(light: FlatLight, row: i32, slot: f32, far: f32) -> f32 {
    // How wide the light looks from here, in rays.
    let sun = light.way.w > 0.5;
    let wide = light.shade.y * 0.5
        * select(1024.0 / (6.2831853 * max(far, 0.2)), 512.0 / light.place.w, sun);
    // Edges are sharp next to what casts the shadow, and soft far away.
    var blocked = far;
    for (var i = -1; i <= 1; i++) {
        let at = slot + f32(i) * wide;
        let place = select(at - 1024.0 * floor(at / 1024.0), clamp(at, 0.0, 1023.0), sun);
        blocked = min(blocked, textureLoad(extra_map, vec2<i32>(min(i32(place), 1023), row), 0).y);
    }
    let gap = max(far - blocked, 0.0);
    let soft = clamp(select(gap / max(blocked, 0.2), gap * 0.25, sun), 0.0, 2.0) * wide + 0.75;
    var open = 0.0;
    for (var i = 0; i < 8; i++) {
        open += flat_ray(light, row, slot + (f32(i) - 3.5) / 3.5 * soft, far);
    }
    return mix(1.0, open / 8.0, light.shade.x);
}

// The light that falls on a sprite. `n` is where its picture faces here, and
// `uneven` is 1 if that is known.
fn light_on_sprite(world: vec3<f32>, n: vec3<f32>, uneven: f32) -> vec3<f32> {
    var light = globals.flat_light.rgb;
    for (var i = 0; i < i32(globals.flat_counts.x); i++) {
        let lamp = globals.flat_lights[i];
        if abs(world.z - lamp.place.z) > lamp.color.w {
            continue;
        }
        let offset = world.xy - lamp.place.xy;
        var far = length(offset);
        var strength = 1.0;
        var slot = 0.0;
        var to_light = vec3<f32>(-offset, lamp.way.z);
        if lamp.way.w > 0.5 {
            let along = dot(offset, lamp.way.xy);
            let across = dot(offset, vec2<f32>(-lamp.way.y, lamp.way.x));
            far = along + lamp.place.w;
            slot = (across / lamp.place.w * 0.5 + 0.5) * 1024.0;
            to_light = vec3<f32>(-lamp.way.xy, lamp.way.z);
        } else {
            let share = far / lamp.place.w;
            if share >= 1.0 {
                continue;
            }
            strength = (1.0 - share * share) * (1.0 - share * share);
            slot = (atan2(offset.y, offset.x) / 6.2831853 + 0.5) * 1024.0;
        }
        // A flat picture is as bright as its light. An uneven one is brighter
        // where it faces the light, and darker where it does not.
        let facing = max(dot(n, normalize(to_light + vec3<f32>(0.0, 0.0, 0.0001))), 0.0);
        strength *= mix(1.0, facing * 1.35, uneven);
        if strength > 0.0 && lamp.shade.x > 0.0 {
            strength *= flat_shadow(lamp, i32(globals.flat_counts.y) + i, slot, far);
        }
        light += lamp.color.rgb * strength;
    }
    return light;
}

@fragment
fn fs_sprite(in: Varyings) -> @location(0) vec4<f32> {
    var color = textureSample(color_texture, color_sampler, in.uv) * in.color;
    let bumps = read_bump(textureSample(normal_texture, color_sampler, in.uv).xyz);
    if in.spot.x > 0.5 && globals.flat_light.w > 0.5 && color.a > 0.0 {
        let right = normalize(in.normal);
        let up = -normalize(in.origin);
        let n = right * bumps.x + up * bumps.y + vec3<f32>(0.0, 0.0, max(bumps.z, 0.01));
        var place = in.world;
        if material.options.y > 0.5 {
            // Pixel art is lit one pixel at a time, or its light would be
            // finer than its picture.
            let size = vec2<f32>(textureDimensions(color_texture));
            let missing = (floor(in.uv * size) + 0.5) / size - in.uv;
            place += in.normal * missing.x + in.origin * missing.y;
        }
        let light = light_on_sprite(place, normalize(n), material.options.x);
        color = vec4<f32>(color.rgb * light, color.a);
    }
    return vec4<f32>(encode_target(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), color.a);
}

@vertex
fn vs_sprite(@builtin(vertex_index) index: u32, i: InstanceIn) -> Varyings {
    var plain = i;
    plain.m0.w = 0.0;
    var out = sprite_corner(index, plain);
    // Where right and down are on the picture, which may be mirrored, and how
    // far one gets there from one edge of the whole picture to the other.
    let shown = i.region.zw - i.region.xy;
    out.normal = i.m0.xyz / select(shown.x, 1.0, abs(shown.x) < 1e-6);
    out.origin = -i.m1.xyz / select(shown.y, 1.0, abs(shown.y) < 1e-6);
    // Whether light falls on it is in the last row of its matrix.
    out.spot = vec2<f32>(i.m0.w, 0.0);
    return out;
}

// Like a sprite, and it knows how softly it ends and how much light it takes.
// Both are in the last row of its matrix.
@vertex
fn vs_billboard(@builtin(vertex_index) index: u32, i: InstanceIn) -> Varyings {
    var plain = i;
    plain.m0.w = 0.0;
    plain.m1.w = 0.0;
    var out = sprite_corner(index, plain);
    // Which way a round thing would face here. Between the corners it is
    // blended, so it must not be made one long yet.
    let away = (out.world - i.m3.xyz) * 2.0;
    out.normal = away / max(length(i.m1.xyz), 0.0001)
        + normalize(cross(i.m0.xyz, i.m1.xyz)) * 0.75;
    out.origin = vec3<f32>(i.m0.w, i.m1.w, 0.0);
    return out;
}

// One look at the shadow map, for things that are soft anyway.
fn soft_shadow(world: vec3<f32>) -> f32 {
    let map = shadow_map_at(world);
    let clip = in_shadow_map(world, map);
    if max(abs(clip.x), abs(clip.y)) > MAP_BLEND.y {
        return 1.0;
    }
    let lit = textureSampleCompareLevel(
        shadow_map, shadow_sampler, clip.xy * vec2<f32>(0.5, -0.5) + 0.5, map, clip.z);
    return mix(1.0, lit, globals.sun_direction.w * globals.shadows.z);
}

// Light that falls on smoke and dust. It wraps far around, because light also
// goes through them.
fn cloud_light(world: vec3<f32>, n: vec3<f32>) -> vec3<f32> {
    let around = dot(n, globals.sun_direction.xyz) * 0.5 + 0.5;
    var light = globals.sun_color.rgb * around * soft_shadow(world) / 3.14159;
    var near = lamps_near(world);
    for (var i = next_lamp(&near); i >= 0; i = next_lamp(&near)) {
        let lamp = lamps.each[i];
        let offset = lamp.position_range.xyz - world;
        let distance2 = max(dot(offset, offset), 0.05);
        let ratio = distance2 / (lamp.position_range.w * lamp.position_range.w);
        let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
        let side = dot(n, offset / sqrt(distance2)) * 0.5 + 0.5;
        light += lamp.color.rgb * side * window * window * lamp_cone(lamp, offset) / distance2 / 3.14159;
    }
    let sky = mix(globals.horizon.rgb * 0.4, globals.sky.rgb * 0.5 + globals.horizon.rgb * 0.5, n.y * 0.5 + 0.5);
    return light + sky * globals.counts.y;
}

@fragment
fn fs_billboard(in: Varyings) -> @location(0) vec4<f32> {
    let color = textureSample(color_texture, color_sampler, in.uv) * in.color;
    var opacity = color.a;
    if in.origin.x > 0.0 && globals.occlusion.z > 0.5 {
        let room = scene_distance(in.clip.xy) - view_depth(in.clip.z);
        opacity *= smoothstep(0.0, 1.0, room / in.origin.x);
    }
    var shown = encode_target(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
    if in.origin.y > 0.0 {
        let shaded = color.rgb * cloud_light(in.world, normalize(in.normal));
        shown = mix(shown, finish(shaded, in.world), clamp(in.origin.y, 0.0, 1.0));
    }
    return vec4<f32>(shown, opacity);
}
