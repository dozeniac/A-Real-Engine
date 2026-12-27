// The lamps that can shine on a place.

// The lamps that can shine on a place, given out one after the other.
struct NearLamps {
    slices: vec3<i32>, // where the slices of the place begin
    words: i32,        // how many groups of 32 lamps there are
    word: i32,         // the group that is looked at
    left: u32,         // those of the group that were not given out yet
};

const LAMP_SLICES: f32 = 40.0;
const LAMPS_NEAR: f32 = 30.0; // meters, see NEAR in lamps.rs

fn lamps_near(world: vec3<f32>) -> NearLamps {
    let offset = world - globals.camera.xyz;
    let share = offset / (abs(offset) + LAMPS_NEAR) * 0.5 + 0.5;
    let slice = vec3<i32>(clamp(share * LAMP_SLICES, vec3<f32>(0.0), vec3<f32>(LAMP_SLICES - 1.0)));
    let words = (i32(globals.counts.x) + 31) / 32;
    return NearLamps((slice + vec3<i32>(0, 40, 80)) * 2, words, -1, 0u);
}

// The number of the next lamp, or -1 after the last one.
fn next_lamp(near: ptr<function, NearLamps>) -> i32 {
    while (*near).left == 0u {
        (*near).word += 1;
        let word = (*near).word;
        if word >= (*near).words {
            return -1;
        }
        let at = (*near).slices + word / 4;
        let part = word % 4;
        (*near).left = lamps.slices[at.x][part] & lamps.slices[at.y][part] & lamps.slices[at.z][part];
    }
    let left = (*near).left;
    (*near).left = left & (left - 1u);
    // WebGL2 cannot look for a bit, but the exponent of a number tells it.
    let lowest = left & (~left + 1u);
    return (*near).word * 32 + i32(bitcast<u32>(f32(lowest)) >> 23u) - 127;
}

// How much of a lamp's light goes this way: all of it, or what is inside the
// cone of a spotlight.
fn lamp_cone(lamp: PointLight, offset: vec3<f32>) -> f32 {
    return smoothstep(lamp.aim.w, lamp.color.w, -dot(normalize(offset), lamp.aim.xyz));
}
