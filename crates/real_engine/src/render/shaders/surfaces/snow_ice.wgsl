// Snow with trails, and ice with cracks.

fn cell_point(cell: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(hash2(cell), hash2(cell + 57.3)) * 0.8 + 0.1;
}

// Distance to the nearest border between random cells, which looks like cracks.
fn cracks(p: vec2<f32>) -> f32 {
    let cell = floor(p);
    var nearest = 8.0;
    var second = 8.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let c = cell + vec2<f32>(f32(x), f32(y));
            let d = distance(p, c + cell_point(c));
            if d < nearest {
                second = nearest;
                nearest = d;
            } else if d < second {
                second = d;
            }
        }
    }
    return second - nearest;
}

// Flat coordinates for a surface facing in any direction.
fn surface_uv(world: vec3<f32>, n: vec3<f32>) -> vec2<f32> {
    let a = abs(n);
    if a.y >= a.x && a.y >= a.z {
        return world.xz;
    }
    if a.x >= a.z {
        return world.zy;
    }
    return world.xy;
}

struct IcePattern {
    drift: f32,
    clouds: f32,
    surface_crack: f32,
    deep_crack: f32,
    bump: vec2<f32>,
};

fn ice_pattern(p: vec2<f32>, view: vec2<f32>, facing: f32) -> IcePattern {
    var out: IcePattern;
    let e = 0.06;
    let center = fbm(p * 2.4);
    // Looking at an angle shifts the deeper layer, which gives it depth.
    let deep = p - view / max(abs(facing), 0.35) * 0.10;
    out.drift = fbm(p * 1.3);
    out.clouds = 0.5;
    out.surface_crack = 1.0 - smoothstep(0.0, 0.035, cracks(p * 1.1 + fbm(p * 3.0) * 0.35));
    if globals.detail.y > 0.5 {
        out.clouds = fbm(deep * 1.7 + 5.0);
        out.bump = vec2<f32>(
            fbm((p + vec2<f32>(e, 0.0)) * 2.4) - center,
            fbm((p + vec2<f32>(0.0, e)) * 2.4) - center) / e;
    }
    if globals.detail.y > 1.5 {
        out.deep_crack = 1.0 - smoothstep(0.0, 0.10, cracks(deep * 2.1 + 9.0));
    }
    return out;
}

struct Trail {
    pressed: f32,
    piled: f32,
    // Added to the normal: towards the middle of a groove, away from a pile.
    slope: vec3<f32>,
};

// What moving things left in the snow at this place.
fn trail_at(world: vec3<f32>, n: vec3<f32>) -> Trail {
    var out: Trail;
    let area = globals.trails;
    let uv = (world.xz - area.xy) / area.z + 0.5;
    let inside = all(uv > vec2<f32>(0.0)) && all(uv < vec2<f32>(1.0));
    if area.w < 0.5 || !inside {
        return out;
    }
    // From afar single pixels would flicker, so trails fade out there.
    let near = 1.0 - smoothstep(35.0, 70.0, distance(globals.camera.xyz, world));
    // A smooth curve through the 16 pixels around, and its slope. Blending
    // only the nearest four shows every pixel as a step along a line.
    let size = vec2<i32>(textureDimensions(trail_map));
    let spot = uv * vec2<f32>(size) - 0.5;
    let first = floor(spot);
    let f = spot - first;
    let r = 1.0 - f;
    let weights = array<vec2<f32>, 4>(
        r * r * r / 6.0,
        (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0,
        (4.0 - 6.0 * r * r + 3.0 * r * r * r) / 6.0,
        f * f * f / 6.0);
    let slopes = array<vec2<f32>, 4>(
        -r * r * 0.5, (1.5 * f - 2.0) * f, (2.0 - 1.5 * r) * r, f * f * 0.5);
    var here = vec2<f32>(0.0);
    var along_x = vec2<f32>(0.0);
    var along_z = vec2<f32>(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let at = clamp(vec2<i32>(first) + vec2<i32>(x - 1, y - 1), vec2<i32>(0), size - 1);
            let value = textureLoad(trail_map, at, 0).rg;
            here += value * weights[x].x * weights[y].y;
            along_x += value * slopes[x].x * weights[y].y;
            along_z += value * weights[x].x * slopes[y].y;
        }
    }
    // For each pixel of a map with 1024 of them, which the strength is made for.
    let per_pixel = 2.0 * f32(size.x) / 1024.0;
    // Only on ground that faces up; walls keep no footprints.
    let flat = smoothstep(0.45, 0.8, n.y) * near;
    let height_x = (along_x.g - along_x.r) * per_pixel;
    let height_z = (along_z.g - along_z.r) * per_pixel;
    out.pressed = here.r * flat;
    out.piled = here.g * flat;
    out.slope = vec3<f32>(-height_x, 0.0, -height_z) * 1.6 * flat;
    return out;
}

@fragment
fn fs_snow_ice(in: Varyings) -> @location(0) vec4<f32> {
    let smooth_n = normalize(in.normal);
    let flat_n = facet(in.world, smooth_n);
    let geometric = select(smooth_n, flat_n, low_poly());
    let v = normalize(globals.camera.xyz - in.world);
    if low_poly() {
        // Every facet is either snow or ice, in one color. Trails still show.
        let trail = trail_at(in.world, geometric);
        let pressed = clamp(trail.pressed * material.extra.x, 0.0, 1.0);
        let is_snow = geometric.y > 1.0 - material.params.x;
        let white = material.color.rgb * mix(vec3<f32>(0.95, 0.98, 1.0), vec3<f32>(0.6, 0.7, 0.88), pressed);
        let ice = mix(material.color2.rgb, vec3<f32>(0.8, 0.93, 1.0), 0.2 + 0.3 * abs(geometric.x));
        let base = select(ice, white, is_snow) * in.color.rgb;
        let color = shade(in.world, geometric, geometric, base, 0.0,
            select(0.35, 0.9, is_snow), openness_at(in.clip.xy));
        return vec4<f32>(finish(color, in.world), 1.0);
    }
    let q = in.world * material.params.w;
    let p = surface_uv(q, geometric);

    // Blend the pattern from three sides, so curved shapes have no seams. Most
    // pixels face one way and only pay for a single side.
    var weights = pow(abs(geometric), vec3<f32>(6.0));
    weights = max(weights / (weights.x + weights.y + weights.z) - 0.03, vec3<f32>(0.0));
    weights /= weights.x + weights.y + weights.z;
    var drift = 0.0;
    var clouds = 0.0;
    var surface_crack = 0.0;
    var deep_crack = 0.0;
    var bump = vec3<f32>(0.0);
    if weights.x > 0.0 {
        let s = ice_pattern(q.zy, v.zy, geometric.x);
        drift += s.drift * weights.x;
        clouds += s.clouds * weights.x;
        surface_crack += s.surface_crack * weights.x;
        deep_crack += s.deep_crack * weights.x;
        bump += vec3<f32>(0.0, s.bump.y, s.bump.x) * weights.x;
    }
    if weights.y > 0.0 {
        let s = ice_pattern(q.xz, v.xz, geometric.y);
        drift += s.drift * weights.y;
        clouds += s.clouds * weights.y;
        surface_crack += s.surface_crack * weights.y;
        deep_crack += s.deep_crack * weights.y;
        bump += vec3<f32>(s.bump.x, 0.0, s.bump.y) * weights.y;
    }
    if weights.z > 0.0 {
        let s = ice_pattern(q.xy, v.xy, geometric.z);
        drift += s.drift * weights.z;
        clouds += s.clouds * weights.z;
        surface_crack += s.surface_crack * weights.z;
        deep_crack += s.deep_crack * weights.z;
        bump += vec3<f32>(s.bump, 0.0) * weights.z;
    }

    let facing_up = geometric.y + (drift - 0.5) * 0.55;
    let limit = 1.0 - material.params.x;
    let snow = smoothstep(limit - 0.07, limit + 0.07, facing_up);
    let open = openness_at(in.clip.xy);

    // Snow: soft bumps, bluish shade, and grains that glint as the view moves.
    let trail = trail_at(in.world, geometric);
    let snow_n = normalize(geometric - bump * 0.10 + trail.slope * material.extra.x);
    var snow_base = material.color.rgb * mix(vec3<f32>(0.80, 0.88, 1.0), vec3<f32>(1.0), drift);
    // Pressed snow is denser and darker, and piles catch more light.
    let pressed = trail.pressed * material.extra.x;
    snow_base *= mix(vec3<f32>(1.0), vec3<f32>(0.56, 0.66, 0.86), clamp(pressed, 0.0, 1.0));
    snow_base *= 1.0 + trail.piled * 0.12 * material.extra.x;
    var snow_color = shade(in.world, snow_n, geometric, snow_base, 0.0, 0.85,
        open * (1.0 - 0.45 * clamp(pressed, 0.0, 1.0)));

    let grain_cell = floor(p * 70.0);
    let grain = hash2(grain_cell);
    let tilt = vec3<f32>(
        hash2(grain_cell + 11.0), hash2(grain_cell + 23.0), hash2(grain_cell + 37.0)) - 0.5;
    let grain_n = normalize(geometric + tilt * 1.4);
    let glint = pow(max(dot(grain_n, normalize(v + globals.sun_direction.xyz)), 0.0), 180.0);
    let near = 1.0 - smoothstep(6.0, 28.0, distance(globals.camera.xyz, in.world));
    snow_color += globals.sun_color.rgb * glint * step(0.82, grain) * 1.6
        * near * material.params.y * shadow(in.world, geometric) * (1.0 - clamp(pressed, 0.0, 1.0))
        * step(1.5, globals.detail.y);

    // Ice: glossy, with cracks at two depths and a pale rim.

    var ice_base = mix(material.color2.rgb * 0.55, material.color2.rgb, clouds);
    ice_base = mix(ice_base, vec3<f32>(0.80, 0.93, 1.0),
        clamp(surface_crack * 0.75 + deep_crack * 0.28, 0.0, 1.0) * material.params.z);
    let ice_n = normalize(geometric + bump * 0.03);
    var ice_color = shade(in.world, ice_n, geometric, ice_base, 0.0,
        mix(0.10, 0.45, surface_crack), open);
    let rim = pow(1.0 - max(dot(ice_n, v), 0.0), 3.0);
    ice_color += material.color2.rgb * rim * globals.horizon.rgb * 0.45;

    let color = mix(ice_color, snow_color, snow) * in.color.rgb;
    return vec4<f32>(finish(color, in.world), 1.0);
}
