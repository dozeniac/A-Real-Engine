// Volumetric light: beams of the sun and of lamps in the air.

// How far light in the air is looked for, in meters.
const AIR_FAR: f32 = 70.0;
// How much more of the light goes on ahead than to the sides.
const AIR_AHEAD: f32 = 0.55;

// A different number for each pixel, evenly spread between neighbors.
fn even_noise(pixel: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(floor(pixel), vec2<f32>(0.06711056, 0.00583715))));
}

// How much light goes on in this direction, 1 on average. `along` is the cosine of the
// angle by which it bends.
fn air_bends(along: f32) -> f32 {
    let g = AIR_AHEAD;
    let below = 1.0 + g * g - 2.0 * g * along;
    return (1.0 - g * g) / (below * sqrt(below));
}

// The light that dust in the air sends to the camera, and one by the distance to which
// it was looked for.
@fragment
fn fs_air(in: SkyVaryings) -> @location(0) vec4<f32> {
    let uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    let far = globals.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let way = normalize(far.xyz / far.w - globals.camera.xyz);
    let straight = scene_distance(uv * vec2<f32>(textureDimensions(scene_depth)));
    // The depth is measured straight ahead.
    let middle = globals.inv_view_proj * vec4<f32>(0.0, 0.0, 1.0, 1.0);
    let ahead = normalize(middle.xyz / middle.w - globals.camera.xyz);
    let end = min(straight / max(dot(way, ahead), 0.1), AIR_FAR);
    let looks = i32(globals.air.y);
    let shift = even_noise(in.clip.xy);
    let sun = globals.sun_color.rgb * air_bends(dot(way, globals.sun_direction.xyz));
    var light = vec3<f32>(0.0);
    var before = 0.0;
    for (var k = 0; k < looks; k++) {
        // More looks close by, where beams are seen best.
        let share = (f32(k) + 1.0) / f32(looks);
        let next = end * share * (0.35 + 0.65 * share);
        let away = mix(before, next, shift);
        let at = globals.camera.xyz + way * away;
        // Dust hangs in slow clouds.
        let drift = vec2<f32>(globals.camera.w * 0.03, globals.camera.w * -0.02);
        let dust = 0.65 + 0.7 * noise(at.xz * 0.9 + at.y * vec2<f32>(0.8, -0.5) + drift);
        var here = sun * soft_shadow(at);
        for (var i = 0; i < min(i32(globals.counts.x), AIR_LAMPS); i++) {
            let lamp = lamps.each[i];
            let offset = lamp.position_range.xyz - at;
            let distance2 = max(dot(offset, offset), 0.04);
            let ratio = distance2 / (lamp.position_range.w * lamp.position_range.w);
            let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
            here += lamp.color.rgb * window * window * lamp_cone(lamp, offset) / distance2;
        }
        light += here * dust * (next - before) * exp(-globals.air.x * away);
        before = next;
    }
    // Spread over all directions.
    return vec4<f32>(min(light * globals.air.x * 0.0796, vec3<f32>(60.0)), 1.0 / max(end, 0.05));
}

// Only the first lamps show in the air.
const AIR_LAMPS: i32 = 8;

// Puts the light in the air over the picture. Its grain goes away between neighbors
// that are as far away.
fn with_air(uv: vec2<f32>, stored: vec3<f32>) -> vec3<f32> {
    if globals.air.z < 0.5 {
        return stored;
    }
    let size = vec2<f32>(textureDimensions(surface_texture));
    // Where the lens blurs, the light in the air has to be as soft as the edges.
    let step = max(1.2, lens_reach * 0.25) / size;
    let alike = 0.03 + lens_reach * 0.04;
    let away = 1.0 / clamp(scene_distance(uv * vec2<f32>(textureDimensions(scene_depth))), 0.05, AIR_FAR);
    var total = vec3<f32>(0.0);
    var weight = 0.0001;
    for (var k = 0; k < 25; k++) {
        let at = uv + vec2<f32>(f32(k % 5 - 2), f32(k / 5 - 2)) * step;
        let seen = textureSampleLevel(surface_texture, color_sampler, clamp(at, 0.5 / size, 1.0 - 0.5 / size), 0.0);
        let share = 1.0 / (alike + abs(seen.a - away) / away);
        total += seen.rgb * share;
        weight += share;
    }
    let air = total / weight;
    let encoded = globals.sky.a > 0.5;
    var shown = stored;
    if encoded {
        shown = to_light(stored);
    }
    return encode_target(store_light(stored_light(shown) + air));
}
