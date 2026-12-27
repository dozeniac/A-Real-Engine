// Grass, bushes and flowers.

// How much of the ambient occlusion grass takes.
const GRASS_SHADE: f32 = 0.7;

// Turns a color around the gray axis, which changes its hue and nothing else.
fn turn_hue(color: vec3<f32>, angle: f32) -> vec3<f32> {
    let axis = vec3<f32>(0.57735);
    let c = cos(angle);
    return color * c + cross(axis, color) * sin(angle) + axis * dot(axis, color) * (1.0 - c);
}

// What a vertex of a grass mesh belongs to: the whole part of its first
// texture coordinate. The rest is a random number of its plant. The mesh
// builder knows the same numbers.
const GRASS_STEM: f32 = 1.0;
const GRASS_PETAL: f32 = 2.0;
const GRASS_HEART: f32 = 3.0;
const GRASS_LEAF: f32 = 4.0;

// Flowers that the material does not want. "Flowers" says which share shows.
// And blades that the quality leaves out.
fn plant_hidden(uv_x: f32) -> bool {
    let kind = floor(uv_x);
    if kind < GRASS_STEM {
        return fract(uv_x) >= globals.detail.z && !low_poly();
    }
    return kind >= GRASS_STEM && kind < GRASS_LEAF && fract(uv_x) >= material.extra.w;
}

// A place that is never drawn, for all corners of a hidden triangle.
const NOWHERE: vec4<f32> = vec4<f32>(2.0, 2.0, 2.0, 1.0);

// How plants thin out with the distance. The processor leaves out what cannot
// show by the same numbers, see plants.rs.
const FLOWERS_STAY: f32 = 2.0;
const LEAVES_STAY: f32 = 5.0;
const FEWEST_PLANTS: f32 = 0.12;

struct Plant {
    world: vec3<f32>,
    grown: f32, // from 0, sunk into the ground, to 1
    uv: vec2<f32>,
};

// Where a vertex of a plant is before the wind. Every plant has a random
// number, and the ones with a high number go first. What is left gets wider, so
// that the ground stays as covered as it was.
fn plant_place(v: VertexIn, i: InstanceIn) -> Plant {
    let matrix = model_matrix(i);
    var plant = Plant((matrix * vec4<f32>(v.position, 1.0)).xyz, 1.0, v.uv);
    // White means that the mesh is not sorted for this.
    if globals.plants.x <= 0.0 || all(v.color > vec4<f32>(0.99)) {
        return plant;
    }
    // From the middle of the plant to this corner, and up from its root.
    let part = (v.color.xyz * 255.0 - 127.0) / 127.0;
    let side = (matrix * vec4<f32>(part * abs(part), 0.0)).xyz;
    let up = matrix[1].xyz * v.color.w * v.color.w * 4.0;
    let root = plant.world - side - up;
    let near = globals.plants.x * length(matrix[1].xyz)
        / max(distance(root, globals.camera.xyz), 0.01);
    let share = globals.detail.z * max(near, FEWEST_PLANTS);
    let kind = floor(v.uv.x);
    let blade = kind < GRASS_STEM;
    let stay = select(select(FLOWERS_STAY, LEAVES_STAY, kind >= GRASS_LEAF), 1.0, blade);
    let rank = fract(v.uv.x) / stay;
    plant.grown = clamp((share - rank) / (0.25 * rank + 0.02), 0.0, 1.0);
    // The share of its kind that is left, compared to right here.
    let left = clamp(select(share * stay, near, blade), FEWEST_PLANTS, 1.0);
    // Blades only get wider. The others grow in every direction, so they need
    // less of it. A little more than that makes up for blades on their way
    // into the ground.
    var wider = select(inverseSqrt(left), pow(left, -1.1), blade);
    if !blade && kind < GRASS_LEAF {
        // Many large flowers would turn a far meadow into confetti.
        wider = min(wider, 1.4);
    }
    plant.world = root + up * plant.grown + side * plant.grown * wider;
    // The random number also gives blades and leaves their color. Spread over
    // what is left, it goes on showing all of them from afar.
    if blade || kind >= GRASS_LEAF {
        plant.uv.x = kind + min(fract(v.uv.x) / left, 0.998);
    }
    return plant;
}

// Where wind and passers-by put a vertex of a blade. W is how strong the gust is.
fn grass_place(v: VertexIn, i: InstanceIn, plant: Plant) -> vec4<f32> {
    var world = plant.world;
    let t = globals.camera.w * material.params.y;
    // Bushes are stiffer than blades and flowers.
    var soft = select(1.0, 0.3, floor(v.uv.x) >= GRASS_LEAF);
    if low_poly() && soft < 1.0 {
        // The sides of a lump would come apart.
        soft = 0.0;
    }
    // Broad gusts roll across the field, with a small flutter per blade.
    let gust = noise(world.xz * 0.16 - vec2<f32>(t * 0.9, t * 0.55));
    let flutter = sin(t * 5.0 + fract(v.uv.x) * 40.0 + world.x) * 0.12;
    // The tip moves most, the root stays where it is.
    let height = v.uv.y * v.uv.y * plant.grown;
    let bend = (gust * 1.3 - 0.25 + flutter) * material.params.x * height * soft;
    var pushed = 0.0;
    for (var k = 0; k < i32(globals.counts.z); k++) {
        let presence = globals.presences[k];
        let offset = world.xz - presence.xz;
        let distance = length(offset);
        let radius = presence.w;
        // Not for things that fly over the field.
        let reaches = 1.0 - smoothstep(radius, radius + 0.8, abs(presence.y - world.y));
        let push = clamp(1.0 - distance / radius, 0.0, 1.0) * reaches * material.extra.y * soft;
        if push > 0.0 {
            // Blades lie down away from it, and flat right below it.
            let away = offset / max(distance, 0.001);
            world += vec3<f32>(away.x, 0.0, away.y) * push * radius * 0.6 * height;
            world.y -= push * push * 0.42 * height;
            pushed = max(pushed, push);
        }
    }
    world += vec3<f32>(bend * 0.85, -abs(bend) * 0.25, bend * 0.5) * (1.0 - pushed * 0.8);
    return vec4<f32>(world, gust);
}

@vertex
fn vs_grass(v: VertexIn, i: InstanceIn) -> Varyings {
    var out: Varyings;
    let plant = plant_place(v, i);
    let place = grass_place(v, i, plant);
    out.clip = globals.view_proj * vec4<f32>(place.xyz, 1.0);
    out.world = place.xyz;
    out.normal = world_normal(model_matrix(i), unfold(v.normal));
    out.uv = plant.uv;
    out.color = vec4<f32>(i.color.rgb, place.w);
    out.origin = i.m3.xyz;
    if plant_hidden(v.uv.x) {
        out.clip = NOWHERE;
    }
    return out;
}

// For the scene depth, so that water and corners know where grass stands.
@vertex
fn vs_depth_grass(v: VertexIn, i: InstanceIn) -> @builtin(position) vec4<f32> {
    if plant_hidden(v.uv.x) {
        return NOWHERE;
    }
    return globals.view_proj * vec4<f32>(grass_place(v, i, plant_place(v, i)).xyz, 1.0);
}

@fragment
fn fs_grass(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let height = in.uv.y;
    let v = normalize(globals.camera.xyz - in.world);
    let sun = globals.sun_direction.xyz;
    let kind = floor(in.uv.x + 0.0005);
    let chance = fract(in.uv.x);
    let bloom = kind == GRASS_PETAL || kind == GRASS_HEART;
    let leaf = kind >= GRASS_LEAF;
    // Leaves of a bush keep facing outwards, whichever side shows.
    let round_n = normalize(in.normal) * select(select(-1.0, 1.0, front), 1.0, leaf);
    let blade_n = select(round_n, facet(in.world, round_n), low_poly() && leaf);
    // Mostly the ground's normal, so the field reads as one soft surface. A
    // bush is round and shows it.
    let n = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), blade_n, select(0.35, 0.8, leaf)));

    let patches = fbm(in.world.xz * 0.22);
    var tip = material.color.rgb;
    var root = material.color2.rgb;
    let warm = tip * vec3<f32>(1.35, 1.0, 0.55);
    let cool = tip * vec3<f32>(0.55, 0.85, 0.75);
    tip = mix(tip, mix(cool, warm, smoothstep(0.3, 0.7, patches)), 0.6 * material.params.z);

    // The picture of the ground, seen from above, colors what grows on it.
    let map_uv = (in.world.xz - in.origin.xz) / max(material.extra.z, 0.01) + 0.5;
    let ground = textureSample(color_texture, color_sampler, map_uv).rgb;
    let from_ground = material.params.w
        * f32(all(map_uv >= vec2<f32>(0.0)) && all(map_uv <= vec2<f32>(1.0)));
    // Only the kind of color comes from the ground. How bright blades are
    // stays what the material says, or dark soil would give dark grass.
    let gray = vec3<f32>(0.3, 0.55, 0.15);
    let ground_light = max(dot(ground, gray), 0.01);
    tip = mix(tip, ground * clamp(dot(tip, gray) / ground_light, 0.5, 6.0), from_ground);
    root = mix(root, ground * clamp(dot(root, gray) / ground_light, 0.2, 1.5), from_ground);

    // Every clump and every blade gets a hue of its own, which hides that
    // they are all the same shape.
    let clump = fbm(in.world.xz * 0.45 + 11.0) - 0.5;
    var turn = clump * 2.2 + (chance - 0.5) * 0.9;
    // Towards yellow and orange more than towards blue, which grass rarely is.
    // Never so far that green turns red or pink.
    turn = clamp(select(turn * 0.3, turn * 1.3, turn < 0.0) * material.extra.x, -0.55, 0.3);
    tip = max(turn_hue(tip, turn), vec3<f32>(0.0));
    root = max(turn_hue(root, turn * 0.6), vec3<f32>(0.0));

    tip *= mix(0.82, 1.15, chance);
    // A bush is lit from outside all around, so it is never as dark as the
    // foot of a blade.
    let low = select(0.0, 0.3, leaf);
    var base = mix(root, tip, low + (1.0 - low) * smoothstep(0.0, 0.95, height)) * in.color.rgb;
    var occlusion = mix(select(0.35, 0.6, leaf), 1.0, height);
    if bloom {
        // A third of the flowers are nearly white, a third have the
        // material's color, and a third a neighbor of it.
        var petal = material.emissive.rgb;
        petal = select(petal, vec3<f32>(1.0), dot(petal, vec3<f32>(1.0)) <= 0.0);
        let which = fract(chance * 7.31 + 0.17);
        if which < 0.34 {
            petal = mix(petal, vec3<f32>(1.0), 0.85);
        } else if which > 0.67 {
            petal = max(turn_hue(petal, 0.9), vec3<f32>(0.0));
        }
        base = select(petal, vec3<f32>(1.0, 0.56, 0.02), kind == GRASS_HEART) * in.color.rgb;
        tip = base;
        occlusion = 1.0;
    }

    // Two soft light bands give the painted look.
    let lit = shadow(in.world, vec3<f32>(0.0, 1.0, 0.0));
    let diffuse = max(dot(n, sun), 0.0) * lit;
    let band = smoothstep(0.12, 0.30, diffuse) * 0.55 + smoothstep(0.55, 0.78, diffuse) * 0.45;
    var color = base * (globals.sun_color.rgb * band * 0.36 * (1.0 + light_pattern(in.world))
        + (globals.sky.rgb + globals.horizon.rgb) * 0.5 * globals.counts.y) * occlusion;

    // Sunlight shining through thin blades, and a sheen where gusts pass.
    let through = pow(max(dot(-v, sun), 0.0), 3.0) * height * lit;
    color += tip * globals.sun_color.rgb * through * 0.35;
    color += tip * smoothstep(0.62, 0.9, in.color.a) * height * height * 0.35 * lit;
    // Blades hide each other all the time, which is not what should show.
    // Only strong shade counts, as next to a wall or a crate.
    color *= mix(1.0, smoothstep(0.0, 0.75, openness_at(in.clip.xy)), GRASS_SHADE);
    return vec4<f32>(finish(color, in.world), 1.0);
}
