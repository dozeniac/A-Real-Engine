// Depth of field: blurs what is nearer or farther than the focus.

// The widest blur, as a share of the height of the picture.
const LENS_WIDEST: f32 = 0.022;
const LENS_LOOKS: i32 = 56;

// How wide something this far away gets blurred, in pixels.
fn lens_width(away: f32, focus: f32, high: f32) -> f32 {
    return min(abs(1.0 - focus / max(away, 0.01)) * globals.lens.x, 1.0) * LENS_WIDEST * high;
}

// How far around this pixel the lens looked, in pixels.
var<private> lens_reach: f32 = 0.0;

// The picture through a lens that is sharp at one distance only.
fn through_lens(uv: vec2<f32>, color: vec3<f32>) -> vec3<f32> {
    if globals.lens.x <= 0.0 || globals.occlusion.z < 0.5 {
        return color;
    }
    var focus = globals.lens.y;
    if focus <= 0.0 {
        if globals.lens.w < 0.0 {
            return color;
        }
        focus = 1.0 / max(textureLoad(normal_texture, vec2<i32>(0), 0).g, 0.001);
    }
    let size = vec2<f32>(textureDimensions(color_texture));
    let deep = vec2<f32>(textureDimensions(scene_depth));
    let away = scene_distance(uv * deep);
    let own = lens_width(away, focus, size.y);
    // What is blurred in front reaches over what is sharp behind it.
    var wide = own;
    for (var k = 0; k < 8; k++) {
        let angle = f32(k) * 0.7854;
        let at = uv + vec2<f32>(cos(angle), sin(angle)) * LENS_WIDEST * size.y * select(0.45, 0.9, (k & 1) == 0) / size;
        let other = scene_distance(clamp(at, vec2<f32>(0.0), vec2<f32>(0.999)) * deep);
        if other < away {
            wide = max(wide, lens_width(other, focus, size.y));
        }
    }
    if wide < 0.6 {
        return color;
    }
    lens_reach = wide;
    var total = color;
    var weight = 1.0;
    for (var k = 1; k < LENS_LOOKS; k++) {
        let reach = sqrt(f32(k) / f32(LENS_LOOKS)) * wide;
        let angle = f32(k) * 2.3999632;
        let at = clamp(uv + vec2<f32>(cos(angle), sin(angle)) * reach / size, vec2<f32>(0.0), vec2<f32>(0.999));
        let other = scene_distance(at * deep);
        var width = lens_width(other, focus, size.y);
        // What lies behind does not reach over what is in front.
        if other > away {
            width = min(width, own * 1.5);
        }
        let share = smoothstep(reach - 1.0, reach + 1.0, width + 0.5);
        total += textureSampleLevel(color_texture, color_sampler, at, 0.0).rgb * share;
        weight += share;
    }
    return total / weight;
}
