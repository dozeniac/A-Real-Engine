// Soft edges: colors of things run into each other where they touch.

// Where two things touch, their colors run into each other: at the seam both
// sides are an even mix, and further away each side is itself again. The color
// that comes over is the one as far on the other side of the seam, like a
// mirror image, so that its pattern goes on instead of being smeared. It is
// the finished color with its light and shadow, so those run over too.
//
// What stands takes on more of what lies flat than the other way round: sand
// climbs up a rock, and the rock leaves only a little color in the sand. Both
// sides work out the same share, so they still meet in one color.

fn object_at(pixel: vec2<f32>) -> vec3<f32> {
    let size = vec2<i32>(textureDimensions(object_map));
    let at = clamp(vec2<i32>(floor(pixel)), vec2<i32>(0), size - 1);
    return textureLoad(object_map, at, 0).rgb;
}

fn is_other(here: vec2<f32>, there: vec2<f32>) -> bool {
    let apart = abs(here - there);
    return max(there.x, there.y) > 0.001 && max(apart.x, apart.y) > 0.001;
}

// How many pixels a meter takes up this far away.
fn pixels_per_meter(distance: f32) -> f32 {
    return select(globals.seams.w / max(distance, 0.01), globals.seams.w, globals.depth.w == 0.0);
}

// How steeply a thing leaves a seam: 0 for level ground, 1 for a wall.
fn steepness(seam: vec3<f32>, place: vec3<f32>) -> f32 {
    return abs(place.y - seam.y) / max(distance(place, seam), 0.0001);
}

// How many pixels away from a seam steepness is measured at least.
const SEAM_PROBE: f32 = 5.0;

@fragment
fn fs_seams(in: SkyVaryings) -> @location(0) vec4<f32> {
    let pixel = in.clip.xy;
    let own = object_at(pixel);
    if own.z <= 0.0 {
        discard;
    }
    let size = vec2<f32>(textureDimensions(object_map));
    let here = scene_place(pixel / size);
    let scale = pixels_per_meter(here.distance);
    // Right in front of the camera a seam would fill the screen.
    let reach = min(globals.seams.x * scale, size.y * 0.07);
    if reach < 1.5 {
        discard;
    }
    let meters = reach / scale;
    // An uneven rim, fixed in the world, hides that there is a line at all.
    let place = here.world / globals.seams.x;
    let rough = noise(place.xz * 0.9 + place.y * vec2<f32>(0.7, 0.5)) * 0.6
        + noise(place.xz * 2.7 - place.y * vec2<f32>(1.9, 2.3)) * 0.4;
    let limit = meters * mix(0.55, 1.0, rough);

    let directions = i32(globals.seams.y);
    // Steps shorter than two pixels find nothing new.
    let steps = i32(clamp(ceil(reach * 0.5), 1.0, globals.seams.z));
    var color = vec3<f32>(0.0);
    var weight = 0.0;
    var shares = 0.0;
    var lean = 0.0;
    var measured = 0.0;
    var closest = 100.0;
    var closest_way = vec2<f32>(0.0);
    for (var k = 0; k < directions; k++) {
        let angle = (f32(k) + 0.5) / f32(directions) * 6.2832;
        let way = vec2<f32>(cos(angle), sin(angle));
        var near = 0.0;
        var far = -1.0;
        for (var s = 1; s <= steps; s++) {
            // Short steps first: what is near counts most, and must not be
            // stepped over.
            let along = reach * pow(f32(s) / f32(steps), 1.6);
            let at = pixel + way * along;
            if any(at < vec2<f32>(0.0)) || any(at >= size) {
                break;
            }
            let there = object_at(at).xy;
            if is_other(own.xy, there) {
                far = along;
                break;
            }
            // Blades in front of either side are looked past.
            if all(there == own.xy) {
                near = along;
            }
        }
        if far < 0.0 {
            continue;
        }
        // Halve the last step until the seam is known to a pixel.
        for (var s = 0; s < 5; s++) {
            if far - near < 0.4 {
                break;
            }
            let middle = (near + far) * 0.5;
            let there = object_at(pixel + way * middle).xy;
            if all(there == own.xy) {
                near = middle;
            } else if is_other(own.xy, there) {
                far = middle;
            } else {
                break;
            }
        }
        let other = object_at(pixel + way * far);
        let inside = scene_place((pixel + way * near) / size);
        let outside = scene_place((pixel + way * far) / size);
        // Only where they touch. Something far behind has no seam with this.
        let slack = meters * 0.4 + 5.0 / scale;
        let touching = 1.0 - smoothstep(slack, slack * 2.0, distance(inside.world, outside.world));
        let apart = distance(here.world, outside.world);
        let share = (1.0 - smoothstep(0.0, limit, apart)) * touching * other.z;
        if share <= 0.0 {
            continue;
        }
        // The mirror image, or something nearer to the seam where a blade or
        // another thing is in the way.
        var source = vec2<f32>(-1.0);
        for (var s = 0; s < 4; s++) {
            let at = pixel + way * mix(max(far * 2.0, far + 1.5), far + 0.5, f32(s) / 3.0);
            if all(object_at(at).xy == other.xy) {
                source = at;
                break;
            }
        }
        if source.x < 0.0 {
            continue;
        }
        let w = share * share * share;
        // How the two sides leave the seam, measured equally far from it.
        // Narrow things only have room for the shorter try.
        for (var s = 0; s < 2; s++) {
            let probe = max(far, SEAM_PROBE) / f32(1 + s);
            let mine = pixel + way * (far - probe);
            let theirs = pixel + way * (far + probe);
            if all(object_at(mine).xy == own.xy) && all(object_at(theirs).xy == other.xy) {
                let seam = (inside.world + outside.world) * 0.5;
                measured += w;
                lean += w * (steepness(seam, scene_place(mine / size).world)
                    - steepness(seam, scene_place(theirs / size).world));
                break;
            }
        }
        color += textureSampleLevel(scene_color, depth_sampler, source / size, 0.0).rgb * w;
        weight += w;
        shares += share * w;
        if far < closest {
            closest = far;
            closest_way = way;
        }
    }
    if weight <= 0.0 {
        discard;
    }
    // Far away it would only flicker.
    let visible = smoothstep(1.5, 4.0, reach);
    let most = 0.5 + 0.4 * clamp(lean / max(measured, 0.0001), -1.0, 1.0);
    // An average is calmer than the strongest share, which can change from
    // one pixel to the next.
    let shown = shares / weight * own.z * visible;
    let there = color / weight;
    if closest < 1.5 {
        // Right at the seam a pixel shows a bit of both already, which would
        // stay behind as a thin line. It gets its own color from further in.
        let further = pixel - closest_way * 1.5;
        if all(object_at(further).xy == own.xy) {
            let clean = textureSampleLevel(scene_color, depth_sampler, further / size, 0.0).rgb;
            return vec4<f32>(mix(clean, there, most), shown);
        }
    }
    return vec4<f32>(there, most * shown);
}
