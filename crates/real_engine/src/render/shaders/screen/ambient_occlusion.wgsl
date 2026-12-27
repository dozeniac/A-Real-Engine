// Ambient occlusion: how open the place behind each pixel is.

// Ambient occlusion: for every pixel, how open the place behind it is. Read
// from the scene depth alone, then blurred, then used by the shaders of the
// picture.

// Places looked at around every pixel.
const OCCLUSION_COUNT: i32 = 10;
// The pattern of turns repeats after this many pixels, and the blur is as wide.
const OCCLUSION_TILE: i32 = 4;

struct ScenePlace {
    world: vec3<f32>,
    distance: f32,
};

// What the scene depth holds at a point of the screen, 0 to 1 from the top left.
fn scene_place(uv: vec2<f32>) -> ScenePlace {
    var out: ScenePlace;
    let depth = textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x;
    let ndc = vec3<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth);
    let far = globals.inv_view_proj * vec4<f32>(ndc, 1.0);
    out.world = far.xyz / far.w;
    out.distance = view_depth(depth);
    return out;
}

@fragment
fn fs_occlusion(in: SkyVaryings) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene_depth));
    let uv = in.clip.xy / size;
    let depth = textureSampleLevel(scene_depth, depth_sampler, uv, 0.0).x;
    if depth >= 0.999999 {
        return vec4<f32>(1.0);
    }
    let here = scene_place(uv);
    // The direction the surface faces, from its neighbors. On each axis the
    // neighbor that is nearer in depth belongs to the same surface.
    let step_x = vec2<f32>(1.0 / size.x, 0.0);
    let step_y = vec2<f32>(0.0, 1.0 / size.y);
    let left = scene_place(uv - step_x);
    let right = scene_place(uv + step_x);
    let up = scene_place(uv - step_y);
    let down = scene_place(uv + step_y);
    let along_x = select(right.world - here.world, here.world - left.world,
        abs(left.distance - here.distance) < abs(right.distance - here.distance));
    let along_y = select(down.world - here.world, here.world - up.world,
        abs(up.distance - here.distance) < abs(down.distance - here.distance));
    var n = normalize(cross(along_y, along_x));
    if dot(n, globals.camera.xyz - here.world) < 0.0 {
        n = -n;
    }

    let radius = globals.occlusion.y;
    let helper = select(vec3<f32>(1.0, 0.0, 0.0), vec3<f32>(0.0, 1.0, 0.0), abs(n.x) > 0.7);
    let side = normalize(cross(n, helper));
    let forward = cross(n, side);
    // Every pixel of a tile turns the places by another angle. The blur over
    // one tile then sees all of them.
    let cell = vec2<i32>(in.clip.xy) % OCCLUSION_TILE;
    let tiles = OCCLUSION_TILE * OCCLUSION_TILE;
    let turn = f32((cell.x + cell.y * OCCLUSION_TILE) * 7 % tiles) / f32(tiles) * 6.2832;
    var hidden = 0.0;
    for (var k = 0; k < OCCLUSION_COUNT; k++) {
        let share = (f32(k) + 0.5) / f32(OCCLUSION_COUNT);
        // The golden angle spreads the places evenly.
        let angle = turn + f32(k) * 2.39996;
        let flat = sqrt(share) * 0.92;
        let direction = (side * cos(angle) + forward * sin(angle)) * flat
            + n * sqrt(1.0 - flat * flat);
        let place = here.world + direction * radius * mix(0.25, 1.0, share);
        let clip = globals.view_proj * vec4<f32>(place, 1.0);
        let ndc = clip.xyz / clip.w;
        let at = clamp(ndc.xy * vec2<f32>(0.5, -0.5) + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
        let gap = view_depth(ndc.z)
            - view_depth(textureSampleLevel(scene_depth, depth_sampler, at, 0.0).x);
        // Things far in front are not near this place, they only cover it.
        hidden += step(radius * 0.04, gap) * (1.0 - smoothstep(radius, radius * 2.5, gap));
    }
    return vec4<f32>(vec3<f32>(1.0 - hidden / f32(OCCLUSION_COUNT)), 1.0);
}

// Evens out the grain. Pixels at another depth belong to something else and
// count less, so shade does not leak over edges.
@fragment
fn fs_occlusion_blur(in: SkyVaryings) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(scene_depth));
    let center = scene_distance(in.clip.xy);
    let reach = center * 0.02 + globals.occlusion.y * 0.5;
    let low = vec2<f32>(0.5) / size;
    var sum = 0.0;
    var weight = 0.0;
    for (var y = 0; y < OCCLUSION_TILE; y++) {
        for (var x = 0; x < OCCLUSION_TILE; x++) {
            let offset = vec2<f32>(f32(x), f32(y)) - f32(OCCLUSION_TILE - 1) * 0.5;
            let at = clamp((in.clip.xy + offset) / size, low, 1.0 - low);
            let distance = view_depth(textureSampleLevel(scene_depth, depth_sampler, at, 0.0).x);
            let w = max(1.0 - abs(distance - center) / reach, 0.0) + 0.001;
            sum += textureSampleLevel(color_texture, color_sampler, at, 0.0).r * w;
            weight += w;
        }
    }
    return vec4<f32>(vec3<f32>(sum / weight), 1.0);
}
