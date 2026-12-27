// Water: waves, rings, foam, and what lies below.

// How much of a pattern can still be drawn when this many of its waves fall into
// one pixel. Half a wave is the finest a screen can show. Finer ones would
// turn into stripes and sparkles.
fn drawable(waves_per_pixel: f32) -> f32 {
    return 1.0 - smoothstep(0.2, 0.5, waves_per_pixel);
}

// Height and slope of the surface: x = height, yz = d/dx and d/dz. Waves that
// are finer than `pixel`, the size of a pixel in units of `p`, are left out. w is
// how much of the slope is left.
fn waves(p: vec2<f32>, t: f32, pixel: f32) -> vec4<f32> {
    var directions = array<vec2<f32>, 5>(
        vec2<f32>(0.80, 0.60), vec2<f32>(-0.45, 0.89), vec2<f32>(0.98, -0.20),
        vec2<f32>(0.24, -0.97), vec2<f32>(-0.83, -0.56));
    var sum = vec3<f32>(0.0);
    var kept = 0.0;
    var total = 0.0;
    var frequency = 0.55;
    var amplitude = 0.5;
    for (var i = 0; i < 5; i++) {
        let d = directions[i];
        // Longer waves travel faster, as they do in deep water.
        let phase = dot(d, p) * frequency + t * sqrt(9.8 * frequency) * 0.5;
        let part = drawable(pixel * frequency / 6.2831853);
        sum += vec3<f32>(sin(phase), d * cos(phase) * frequency) * amplitude * part;
        kept += amplitude * frequency * part;
        total += amplitude * frequency;
        frequency *= 1.83;
        amplitude *= 0.52;
    }
    return vec4<f32>(sum, kept / total);
}

@vertex
fn vs_water(v: VertexIn, i: InstanceIn) -> Varyings {
    var out: Varyings;
    var world = (model_matrix(i) * vec4<f32>(v.position, 1.0)).xyz;
    let size = max(material.params.z, 0.01);
    // Far away the surface is flat, or its crests would flicker over each other.
    let wave = waves(world.xz / size, globals.camera.w * material.params.y, 0.0).xyz
        * (1.0 - smoothstep(60.0, 180.0, distance(world, globals.camera.xyz)));
    // Crest height, used for foam.
    out.uv = vec2<f32>(wave.x, 0.0);
    world.y += wave.x * material.params.x;
    out.clip = globals.view_proj * vec4<f32>(world, 1.0);
    out.world = world;
    out.normal = vec3<f32>(0.0, 1.0, 0.0);
    out.color = i.color;
    out.origin = i.m3.xyz;
    return out;
}

// Rings that spread from everything that stands in the water: x and y are the
// slope they add, z is foam right around the thing.
fn rings(world: vec3<f32>, t: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var k = 0; k < i32(globals.counts.z); k++) {
        let presence = globals.presences[k];
        let radius = presence.w;
        // Only things that reach through the surface.
        if abs(presence.y - world.y) > radius + 0.6 {
            continue;
        }
        let offset = world.xz - presence.xz;
        let distance = length(offset);
        let reach = radius * 5.0;
        if distance > reach || distance < 0.0001 {
            continue;
        }
        let fade = (1.0 - distance / reach) * (1.0 - distance / reach);
        let ring = cos(distance * 9.0 - t * 5.0);
        sum += vec3<f32>(offset / distance * ring * fade * 0.22,
            (1.0 - smoothstep(radius * 0.7, radius * 1.25, distance)) * 0.8
            + smoothstep(0.86, 1.0, ring) * fade * 0.5);
    }
    return sum;
}

// What lies behind the water at a pixel: its place in the picture, and its
// distance. Where a blade of grass in front covers part of the pixel, the
// stored depth is that of the blade. The water next to it knows better, so the
// nearest places around are asked. `z` is negative when none of them does.
fn behind_water(pixel: vec2<f32>, surface: f32) -> vec3<f32> {
    let here = scene_distance(pixel);
    // Waves reach a little below the ground at the shore, which is no blade.
    if here > surface - 0.05 {
        return vec3<f32>(pixel, here);
    }
    for (var ring = 1; ring <= 3; ring++) {
        var best = vec3<f32>(pixel, -1.0);
        for (var side = 0; side < 8; side++) {
            let angle = f32(side) * 0.785398;
            let at = pixel + round(vec2<f32>(cos(angle), sin(angle)) * f32(ring));
            let distance = scene_distance(at);
            if distance > surface - 0.05 && distance > best.z {
                best = vec3<f32>(at, distance);
            }
        }
        if best.z > 0.0 {
            return best;
        }
    }
    return vec3<f32>(pixel, -1.0);
}

@fragment
fn fs_water(in: Varyings, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let t = globals.camera.w * material.params.y;
    let size = max(material.params.z, 0.01);
    let p = in.world.xz / size;
    let to_camera = globals.camera.xyz - in.world;
    let v = normalize(to_camera);
    // The underside of the surface is what one sees from below, whatever the
    // waves do.
    let from_below = !front;

    // Fine ripples fade out with distance so they do not shimmer.
    let plain = low_poly();
    let pixel = max(length(dpdx(p)), length(dpdy(p)));
    // The noise of the ripples has three layers, the finest 4.3 times as fine.
    let detail = select(drawable(pixel * 2.6 * 2.1) / (1.0 + length(to_camera) * 0.05), 0.0, plain);
    let wave = waves(p, t, pixel);
    let calm = 1.0 - wave.w;
    let flat_n = facet(in.world, vec3<f32>(0.0, 1.0, 0.0));
    let e = 0.08;
    let ripple_p = p * 2.6 + vec2<f32>(t * 0.45, t * 0.3);
    let detailed = globals.detail.x > 0.5;
    var ripple = vec2<f32>(0.0);
    if detailed && detail > 0.0 {
        let r0 = fbm(ripple_p);
        ripple = vec2<f32>(
            fbm(ripple_p + vec2<f32>(e, 0.0)) - r0,
            fbm(ripple_p + vec2<f32>(0.0, e)) - r0) / e;
    }
    let ring = rings(in.world, t) * material.extra.w;
    let slope = wave.yz * material.params.x / size + ripple * 0.10 * detail + ring.xy;
    // Low waves would hardly show their facets, so those lean more than they do.
    let n = select(normalize(vec3<f32>(-slope.x, 1.0, -slope.y)),
        normalize(flat_n * vec3<f32>(3.0, 1.0, 3.0)), plain);

    let sun = globals.sun_direction.xyz;
    let lit = shadow(in.world, n);
    let daylight = water_light() * mix(0.45, 1.0, lit);

    if from_below {
        // Straight up one sees the sky through a round window. Further out the
        // surface is a mirror that shows the water below.
        let down = -n;
        let bent = refract(-v, down, 1.33);
        let mirror = dot(bent, bent) < 0.0001;
        let window = smoothstep(0.62, 0.78, dot(v, down));
        let above = sky_color(normalize(select(bent, vec3<f32>(0.0, 1.0, 0.0), mirror))) * 0.9
            + globals.sun_color.rgb * pow(max(dot(bent, sun), 0.0), 60.0) * 0.6;
        let below = water_haze(reflect(-v, down)) * 0.8;
        let seen = mix(below, above, window * f32(!mirror));
        return vec4<f32>(finish(seen, in.world), 0.92);
    }

    let nv = max(dot(n, v), 0.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - nv, 5.0);

    // How much water lies between the surface and the ground behind it.
    let surface = view_depth(in.clip.z);
    let behind = behind_water(in.clip.xy, surface);
    // Between two blades there may be no water around to ask. It is deep then,
    // which draws no foam.
    let thickness = select(max(behind.z - surface, 0.0), max(material.extra.x, 0.0) * 4.0 + 1.0,
        behind.z < 0.0);
    // Waves bend the view of what lies below, more where the water is deeper.
    let size_px = vec2<f32>(textureDimensions(scene_color));
    var below_px = behind.xy + n.xz * vec2<f32>(1.0, -1.0) * size_px.y * 0.06
        * clamp(thickness, 0.0, 1.5) / (1.0 + surface * 0.15);
    below_px = clamp(below_px, vec2<f32>(0.5), size_px - 0.5);
    // Not when that would show something in front of the water.
    var seen_through = scene_distance(below_px) - surface;
    if seen_through <= 0.0 {
        below_px = behind.xy;
        seen_through = thickness;
    }
    let reach = max(material.extra.y, 0.05);
    // From afar water only mirrors the sky.
    let murk = mix(1.0 - exp(-seen_through / reach), 1.0,
        smoothstep(60.0, 200.0, length(to_camera)));

    // Looking straight down shows the deep color, and crests let light through.
    let crest = smoothstep(-0.4, 1.0, in.uv.x);
    let depth_mix = clamp(0.25 + crest * 0.45 + (1.0 - nv) * 0.3, 0.0, 1.0);
    var body = mix(material.color2.rgb, material.color.rgb, depth_mix);
    // Shallow water takes the bright color.
    body = mix(material.color.rgb * 1.25, body, smoothstep(0.0, 1.0, murk)) * in.color.rgb;
    body *= daylight;

    var reflection_direction = reflect(-v, n);
    reflection_direction.y = abs(reflection_direction.y);
    var color = mix(body, sky_color(reflection_direction), fresnel);

    let h = normalize(v + sun);
    // Smoothed waves still scatter the sun, as a wide and weaker shine.
    color += globals.sun_color.rgb * pow(max(dot(n, h), 0.0), mix(420.0, 60.0, calm)) * mix(2.2, 0.35, calm) * lit;

    // Foam is a thin lace that only gathers on the highest crests.
    let foam_p = p * 1.9 - vec2<f32>(t * 0.12, t * 0.08);
    let foam_noise = fbm(foam_p * 1.6);
    var lace = 0.0;
    if detailed {
        lace = 1.0 - smoothstep(0.03, 0.22, cracks(foam_p * 1.7 + foam_noise * 1.3));
    }
    let gather = smoothstep(0.72, 1.15, crest * 0.8 + foam_noise * 0.5);
    let fine = drawable(pixel * 3.2);
    // Without the lace it would be a white smear.
    var foam = gather * mix(lace, 1.0, gather * 0.35) * material.params.w * fine
        * select(0.4, 1.0, detailed);

    // Along the shore: a solid edge, and lines that wander towards the land.
    let shore = max(material.extra.x, 0.0001);
    let near = thickness / shore + (foam_noise - 0.5) * 0.7;
    let edge = 1.0 - smoothstep(0.10, 0.32, near);
    let lines = smoothstep(0.55, 0.9, sin(near * 9.0 + t * 1.6 + foam_noise * 4.0))
        * (1.0 - smoothstep(0.3, 1.0, near)) * mix(0.35, 1.0, lace) * fine;
    foam += max(edge, lines) * step(0.0001, material.extra.x) * step(thickness, shore * 4.0);
    // The low-poly style has one clean band along the shore.
    foam = select(foam, 0.9 * step(thickness, shore * 0.35 * (1.0 + 0.3 * sin(t * 1.4)))
        * step(0.0001, material.extra.x), plain);
    // What the player holds would turn white in it.
    foam *= smoothstep(0.7, 1.6, surface);
    foam = clamp(foam + ring.z * mix(0.4, 1.0, lace), 0.0, 1.0);
    color = mix(color, vec3<f32>(0.92, 0.97, 1.0) * daylight * 1.3, foam);

    // Clear where it is shallow, so the ground shows through.
    let alpha = clamp(mix(mix(0.10, 0.94, murk), 1.0, fresnel) + foam, 0.0, 1.0);
    var shown = finish(color, in.world);
    if !mirrors() {
        return vec4<f32>(shown, alpha);
    }
    // The bent picture of what lies below, with the water over it, and the
    // mirror image of what stands around the water on top.
    let below = textureSampleLevel(scene_color, trail_sampler, below_px / size_px, 0.0).rgb;
    shown = mix(below, shown, alpha);
    // Calmer than the waves are, or the image would break into shreds.
    let mirror_n = normalize(mix(vec3<f32>(0.0, 1.0, 0.0), n, 0.35));
    let image = mirror_image(in.world, mirror_n, 0.25);
    shown = mix(shown, image.rgb, fresnel * image.a * (1.0 - foam));
    return vec4<f32>(shown, 1.0);
}
