// Auto exposure: the picture gets used to dark and bright places.

// The brightness that the eye makes of every place when it adapts fully, and the least
// and the most that it changes.
const EYE_SEES: f32 = 0.16;
const EYE_RANGE: vec2<f32> = vec2<f32>(0.2, 5.0);

// How much brighter or darker everything looks to an eye that got used to it.
fn eye() -> f32 {
    if globals.lens.z <= 0.0 || globals.lens.w < 0.0 {
        return 1.0;
    }
    let seen = exp2(textureLoad(normal_texture, vec2<i32>(0), 0).r * METER_STEP);
    return pow(clamp(EYE_SEES / max(seen, 0.0001), EYE_RANGE.x, EYE_RANGE.y), globals.lens.z);
}

// Keeps the numbers of the meter small.
const METER_STEP: f32 = 8.0;

// One pixel for the whole picture: how bright it is, and one by how far away its middle
// is. It is blended with what was there before.
@fragment
fn fs_meter(in: SkyVaryings) -> @location(0) vec4<f32> {
    var bright = 0.0;
    var weight = 0.0;
    for (var k = 0; k < 240; k++) {
        let at = (vec2<f32>(f32(k % 20), f32(k / 20)) + 0.5) / vec2<f32>(20.0, 12.0);
        var stored = max(textureSampleLevel(color_texture, color_sampler, at, 0.0).rgb, vec3<f32>(0.0));
        if globals.sky.a > 0.5 {
            stored = to_light(stored);
        }
        let light = dot(stored_light(stored), vec3<f32>(0.2126, 0.7152, 0.0722));
        // What is in the middle counts more.
        let off = (at - 0.5) * 2.0;
        let share = 1.0 - 0.7 * min(dot(off, off), 1.0);
        bright += log2(max(light, 0.0005)) * share;
        weight += share;
    }
    // Near things count more, so that it does not look out of a window.
    var near = 0.0;
    let size = vec2<f32>(textureDimensions(scene_depth));
    for (var k = 0; k < 25; k++) {
        let at = vec2<f32>(0.5) + vec2<f32>(f32(k % 5 - 2), f32(k / 5 - 2)) * vec2<f32>(0.03, 0.06);
        near += 1.0 / max(scene_distance(at * size), 0.05);
    }
    return vec4<f32>(bright / weight / METER_STEP, near / 25.0, 0.0, 1.0);
}
