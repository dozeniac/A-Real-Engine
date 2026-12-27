// The whole picture made of letters (ASCII).

// Letters from thin to thick, 5 dots wide and 6 high, a bit for each dot from the
// left upper one: space . : + = o % 8 M # @ and then | / - and the other slash.
const LETTERS: i32 = 11;

fn letter_dots(letter: i32) -> u32 {
    switch letter {
        case 1: { return 0x18c00000u; }
        case 2: { return 0x0c6018c0u; }
        case 3: { return 0x084f9080u; }
        case 4: { return 0x01f003e0u; }
        case 5: { return 0x1d18c5c0u; }
        case 6: { return 0x32d11173u; }
        case 7: { return 0x1d18ba2eu; }
        case 8: { return 0x2318d771u; }
        case 9: { return 0x15f52beau; }
        case 10: { return 0x3c1ed72eu; }
        case 11: { return 0x08421084u; }
        case 12: { return 0x02222110u; }
        case 13: { return 0x00007c00u; }
        case 14: { return 0x20820841u; }
        default: { return 0u; }
    }
}

// The part of the picture that a letter covers: its middle, its color, and how much
// brighter it gets to the right and down.
struct LetterPart {
    middle: vec2<f32>,
    color: vec3<f32>,
    slope: vec2<f32>,
}

// How many pixels of the screen a letter takes, with the gaps around it.
fn letter_cell() -> vec2<f32> {
    return vec2<f32>(0.75, 1.0) * globals.light_below.w;
}

// `place` is in pixels of the screen. Only reads the picture: compilers for WebGL write
// out every round of a loop, and give up if there is much in it.
fn letter_part(uv: vec2<f32>, place: vec2<f32>) -> LetterPart {
    let cell = letter_cell();
    let corner = floor(place / cell) * cell;
    let per_pixel = uv / place;
    let low = 0.5 / vec2<f32>(textureDimensions(color_texture));
    var part = LetterPart(clamp((corner + cell * 0.5) * per_pixel, low, 1.0 - low), vec3<f32>(0.0), vec2<f32>(0.0));
    for (var at = 0; at < 9; at++) {
        let from_middle = vec2<f32>(f32(at % 3), f32(at / 3)) - 1.0;
        let spot = clamp((corner + cell * (0.5 + from_middle / 3.0)) * per_pixel, low, 1.0 - low);
        let color = textureSampleLevel(color_texture, color_sampler, spot, 0.0).rgb;
        part.color += color / 9.0;
        part.slope += from_middle * min(brightness(color), 1.0) / 3.0;
    }
    return part;
}

// The picture as colored letters. Each stands for the part that it covers: thick ones
// where it is bright, and lines where an edge runs through.
fn letter_at(place: vec2<f32>, part: LetterPart, color: vec3<f32>) -> vec3<f32> {
    let cell = letter_cell();
    let corner = floor(place / cell) * cell;
    let slope = part.slope;
    var seen = color;
    if globals.sky.a < 0.5 {
        seen = to_screen(seen);
    }
    let bright = dot(seen, vec3<f32>(0.299, 0.587, 0.114));
    var letter = i32(clamp(bright * 1.1, 0.0, 0.999) * f32(LETTERS));
    if length(slope) > 0.16 {
        // The line goes along the edge, across the slope of the light.
        let across = abs(normalize(slope));
        if across.x > 0.92 {
            letter = 11;
        } else if across.y > 0.92 {
            letter = 13;
        } else {
            letter = select(14, 12, slope.x * slope.y > 0.0);
        }
    }
    let dot_at = vec2<i32>(floor((place - corner) / cell.y * 8.0));
    var ink = 0.0;
    if dot_at.x < 5 && dot_at.y >= 1 && dot_at.y < 7 {
        ink = f32((letter_dots(letter) >> u32((dot_at.y - 1) * 5 + dot_at.x)) & 1u);
    }
    // The letter has the full color, and behind it is most of the same. Where nothing
    // happens the letters are calm, so that figures and edges stand out.
    let most = max(max(seen.r, max(seen.g, seen.b)), 0.001);
    let full = seen / most * mix(0.45, 1.0, sqrt(most));
    let loud = mix(0.7, 1.0, smoothstep(0.02, 0.14, length(slope)));
    let shown = mix(seen * 0.54, full, ink * loud);
    if globals.sky.a < 0.5 {
        return to_light(shown);
    }
    return shown;
}
