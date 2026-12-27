// Bloom: bright places shine into their surroundings.

// Passes over the whole picture after it is drawn: the glow of bright places,
// the look that the environment asks for, and what being under water does.

fn to_light(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn to_screen(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}

// A pixel of the picture as amounts of light. Targets that the graphics card
// does not convert hold numbers for the screen instead.
fn picture_light(uv: vec2<f32>) -> vec3<f32> {
    let stored = textureSampleLevel(color_texture, color_sampler, uv, 0.0).rgb;
    if globals.sky.a < 0.5 {
        return stored;
    }
    return to_light(stored);
}

// Things up to this bright glow as they look. Beyond it, twice the light is
// twice the glow, so a flame shines far more than a white wall in the sun, which
// looks nearly as bright.
const LAMP: f32 = 3.0;
// The most that a single place can glow.
const MOST_GLOW: f32 = 12.0;

// How much a pixel glows in a picture that keeps true light. Its alpha says how
// much of it is light. The rest are sprites and other things that only show
// their own colors: white text is not a lamp.
fn true_glow(uv: vec2<f32>) -> vec3<f32> {
    let kept = textureSampleLevel(color_texture, color_sampler, uv, 0.0);
    var stored = max(kept.rgb, vec3<f32>(0.0));
    if globals.sky.a > 0.5 {
        stored = to_light(stored);
    }
    let light = stored_light(stored);
    let brightest = max(light.r, max(light.g, light.b));
    let lamp = min(max(brightest / LAMP, 1.0), MOST_GLOW);
    return screen_glow(min(stored, vec3<f32>(1.0))) * mix(1.0, lamp, clamp(kept.a, 0.0, 1.0));
}

// What is bright enough to glow, as the screen shows it.
fn screen_glow(light: vec3<f32>) -> vec3<f32> {
    let brightness = max(light.r, max(light.g, light.b));
    let threshold = globals.look_glow.y;
    return light * smoothstep(threshold, threshold + 0.25, brightness);
}

// Strong glow gets no stronger than this lets it, and keeps its color.
const GLOW_KNEE: f32 = 0.7;

fn soft_glow(glow: vec3<f32>) -> vec3<f32> {
    let brightest = max(glow.r, max(glow.g, glow.b));
    let over = max(brightest - GLOW_KNEE, 0.0);
    return glow * (min(brightest, GLOW_KNEE) + over / (1.0 + over)) / max(brightest, 0.0001);
}

// Keeps what is bright enough to glow, at a quarter of the size.
@fragment
fn fs_bloom_bright(in: SkyVaryings) -> @location(0) vec4<f32> {
    let uv = in.ndc * vec2<f32>(0.5, -0.5) + 0.5;
    let texel = 1.0 / vec2<f32>(textureDimensions(color_texture));
    var light = vec3<f32>(0.0);
    var weight = 0.0;
    for (var k = 0; k < 4; k++) {
        let corner = vec2<f32>(f32(k % 2), f32(k / 2)) * 2.0 - 1.0;
        let at = clamp(uv + corner * texel, texel, 1.0 - texel);
        if keeps_light() {
            let glow = true_glow(at);
            // A single bright pixel counts less, or glitter on water would blink.
            let share = 1.0 / (1.0 + max(glow.r, max(glow.g, glow.b)));
            light += glow * share;
            weight += share;
        } else {
            light += picture_light(at);
        }
    }
    if keeps_light() {
        return vec4<f32>(light / weight, 1.0);
    }
    return vec4<f32>(screen_glow(light * 0.25), 1.0);
}

// Spreads the glow along one direction. Two of these make it round.
fn spread(uv: vec2<f32>, direction: vec2<f32>) -> vec3<f32> {
    var weights = array<f32, 5>(0.227, 0.194, 0.122, 0.054, 0.016);
    let texel = direction / vec2<f32>(textureDimensions(color_texture));
    let low = vec2<f32>(0.002);
    var sum = textureSampleLevel(color_texture, color_sampler, uv, 0.0).rgb * weights[0];
    for (var k = 1; k < 5; k++) {
        // Between two pixels, so every reading blends both.
        let offset = texel * (f32(k) * 2.0 - 0.5);
        sum += textureSampleLevel(color_texture, color_sampler, clamp(uv + offset, low, 1.0 - low), 0.0).rgb * weights[k];
        sum += textureSampleLevel(color_texture, color_sampler, clamp(uv - offset, low, 1.0 - low), 0.0).rgb * weights[k];
    }
    return sum;
}

@fragment
fn fs_bloom_across(in: SkyVaryings) -> @location(0) vec4<f32> {
    return vec4<f32>(spread(in.ndc * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(1.0, 0.0)), 1.0);
}

@fragment
fn fs_bloom_down(in: SkyVaryings) -> @location(0) vec4<f32> {
    return vec4<f32>(spread(in.ndc * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(0.0, 1.0)), 1.0);
}
