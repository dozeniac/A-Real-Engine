//! The settings of the sky, the light and the picture.

use super::material::{texture_field, vec4_color};
use super::{axis_field, grid, name, part, slider, sliders};
use crate::icons;
use crate::theme::*;
use crate::widgets;
use egui::{DragValue, Ui};
use real_engine::prelude::*;

/// The sizes of the shadow picture that can be picked.
const SHADOW_DETAILS: [u32; 3] = [1024, 2048, 4096];

fn shadow_detail_name(size: u32) -> String {
    let name = match size {
        ..=1024 => "Low",
        1025..=2048 => "Medium",
        _ => "High",
    };
    // Scenes of older versions may ask for more than there is.
    format!("{name} ({})", size.min(4096))
}

/// What is in the sky besides its colors.
fn skybox(ui: &mut Ui, sky: &mut Skybox, images: &[String]) {
    grid(ui, "skybox", |ui| {
        let slider = |ui: &mut Ui, name: &str, help: &str, number: &mut f32, high: f32| {
            let label = self::name(ui, name);
            if !help.is_empty() {
                label.on_hover_text(help);
            }
            ui.add(slider(number, 0.0..=high).max_decimals(2));
            ui.end_row();
        };
        slider(
            ui,
            "Clouds",
            "How much of the sky they cover",
            &mut sky.clouds,
            1.0,
        );
        if sky.clouds > 0.0 {
            slider(
                ui,
                "Cloud softness",
                "Left for crisp heaps, right for veils",
                &mut sky.cloud_softness,
                1.0,
            );
            slider(ui, "Cloud size", "", &mut sky.cloud_size, 4.0);
            slider(ui, "Cloud speed", "", &mut sky.cloud_speed, 10.0);
            vec4_color(ui, "Clouds in the light", &mut sky.cloud_color);
            vec4_color(ui, "Clouds in the shade", &mut sky.cloud_shade);
        }
        name(ui, "Picture").on_hover_text(
            "A picture of a whole sky, twice as wide as high. It takes the place of the colors, the sun and the stars, and lights the scene",
        );
        let mut image = (!sky.image.is_empty()).then(|| sky.image.clone());
        texture_field(ui, "sky picture", images, &mut image);
        sky.image = image.unwrap_or_default();
        ui.end_row();
        if !sky.image.is_empty() {
            slider(
                ui,
                "Picture turned",
                "In degrees",
                &mut sky.image_turn,
                360.0,
            );
            slider(ui, "Picture brightness", "", &mut sky.image_brightness, 3.0);
            return;
        }
        slider(
            ui,
            "Glow at the horizon",
            "Light around a low sun, for mornings and evenings",
            &mut sky.glow_strength,
            2.0,
        );
        if sky.glow_strength > 0.0 {
            vec4_color(ui, "Glow color", &mut sky.glow);
        }
        slider(
            ui,
            "Size of the sun",
            "Zero hides it. The light stays",
            &mut sky.sun_size,
            4.0,
        );
        name(ui, "Moon instead of the sun");
        widgets::check(ui, &mut sky.moon);
        ui.end_row();
        slider(ui, "Stars", "", &mut sky.stars, 2.0);
        slider(ui, "Northern lights", "", &mut sky.aurora, 2.0);
    });
}

/// Answers with a ready-made sky if one was picked. It also changes the sun,
/// which is an object of the scene.
pub fn environment(
    ui: &mut Ui,
    environment: &mut Environment,
    images: &[String],
) -> Option<SkyPreset> {
    let mut picked = None;
    part(ui, "Sky", icons::CLOUD_SUN, BLUE, |ui| {
        grid(ui, "sky", |ui| picked = sky(ui, environment));
    });
    part(ui, "Clouds, stars and picture", icons::CLOUD, CYAN, |ui| {
        skybox(ui, &mut environment.skybox, images);
    });
    part(ui, "Shadows", icons::SUN_DIM, YELLOW, |ui| {
        grid(ui, "shadows", |ui| shadows(ui, environment));
    });
    part(ui, "Surfaces", icons::DROP_HALF, GREEN, |ui| {
        grid(ui, "surfaces", |ui| surfaces(ui, environment));
    });
    part(ui, "Post-processing", icons::APERTURE, PINK, |ui| {
        grid(ui, "look", |ui| look(ui, environment));
    });
    part(ui, "Trails in snow", icons::SNOWFLAKE, CYAN, |ui| {
        grid(ui, "trails", |ui| trails(ui, environment));
    });
    environment.trail_size = environment.trail_size.max(1.0);
    // Without any area, shadows cannot be drawn.
    environment.shadow_distance = environment.shadow_distance.max(1.0);
    picked
}

/// The colors of the sky, and a ready-made one if it was picked.
fn sky(ui: &mut Ui, environment: &mut Environment) -> Option<SkyPreset> {
    let mut picked = None;
    name(ui, "Sky preset").on_hover_text(
    "Sets the colors, clouds and light from the sky, and turns the sun of the scene to suit. Adjust it below",
);
    let chosen = SkyPreset::ALL
        .into_iter()
        .find(|sky| sky.is_in(environment));
    widgets::combo("sky")
        .selected_text(chosen.map_or("Custom", SkyPreset::name))
        .show_ui(ui, |ui| {
            for sky in SkyPreset::ALL {
                if ui
                    .selectable_label(chosen == Some(sky), sky.name())
                    .clicked()
                {
                    picked = Some(sky);
                }
            }
        });
    ui.end_row();
    vec4_color(ui, "Sky", &mut environment.sky);
    vec4_color(ui, "Horizon and fog", &mut environment.horizon);
    sliders(
    ui,
    [
        ("Ambient light", "Light from the sky that reaches everything, also in the shade", &mut environment.ambient, 0.0, 3.0),
        ("Fog density", "How quickly things fade into the color of the horizon", &mut environment.fog_density, 0.0, 0.2),
        (
            "Volumetric light",
            "Beams of the sun and of lamps that show in the air, as in a dusty hall. Zero for clear air",
            &mut environment.air_light,
            0.0,
            2.0,
        ),
    ],
);
    picked
}

/// Shadows, and dark corners.
fn shadows(ui: &mut Ui, environment: &mut Environment) {
    sliders(
    ui,
    [
        (
            "Distance",
            "How far sharp shadows reach around the camera, in meters. High quality adds softer ones up to three times as far",
            &mut environment.shadow_distance,
            0.0,
            200.0,
        ),
        (
            "Softness",
            "How blurred the edges of shadows are",
            &mut environment.shadow_softness,
            0.0,
            3.0,
        ),
        (
            "Strength",
            "How dark shadows are",
            &mut environment.shadow_strength,
            0.0,
            1.0,
        ),
    ],
);
    name(ui, "Resolution")
    .on_hover_text("Width of each shadow map. More is sharper and costs more. Above 2048 only ultra quality shows it");
    widgets::combo("shadow detail")
        .selected_text(shadow_detail_name(environment.shadow_resolution))
        .show_ui(ui, |ui| {
            for size in SHADOW_DETAILS {
                ui.selectable_value(
                    &mut environment.shadow_resolution,
                    size,
                    shadow_detail_name(size),
                );
            }
        });
    ui.end_row();
    sliders(
        ui,
        [
            (
                "Ambient occlusion",
                "How dark corners and gaps between things get. Zero turns it off",
                &mut environment.ambient_occlusion,
                0.0,
                1.0,
            ),
            (
                "Occlusion radius",
                "How far away something can be and still darken a place",
                &mut environment.ambient_occlusion_radius,
                0.0,
                3.0,
            ),
        ],
    );
}

/// Reflections, soft edges and depth in painted bumps.
fn surfaces(ui: &mut Ui, environment: &mut Environment) {
    name(ui, "Reflections").on_hover_text(
    "Smooth surfaces, puddles and water mirror what is on the screen, and water bends the view of what lies below it",
);
    widgets::check(ui, &mut environment.reflections);
    ui.end_row();
    sliders(
    ui,
    [
        (
            "Soft edges",
            "How far things melt into what they touch, in meters: a rock into the sand, a wall into the floor. Zero keeps every edge hard. Only shows when soft edges are turned on under Details in the Game tab",
            &mut environment.edge_blend,
            0.0,
            1.0,
        ),
        (
            "Parallax depth",
            "How deep painted bumps look close up: stones, grass and snow on the ground, and height textures. On High and Ultra quality",
            &mut environment.relief,
            0.0,
            2.0,
        ),
    ],
);
}

/// The mood of the finished picture.
fn look(ui: &mut Ui, environment: &mut Environment) {
    name(ui, "Look preset").on_hover_text(
        "The mood of the finished picture. Pick one, then adjust the numbers below it",
    );
    let chosen = environment.look.name();
    widgets::combo("look")
        .selected_text(chosen.map_or("Custom".to_string(), |preset| format!("{preset:?}")))
        .show_ui(ui, |ui| {
            for preset in LookPreset::ALL {
                let picked = ui.selectable_label(chosen == Some(preset), format!("{preset:?}"));
                if picked.clicked() {
                    environment.look = Look::preset(preset);
                }
            }
        });
    ui.end_row();
    let look = &mut environment.look;
    sliders(
    ui,
    [
        ("Exposure", "How bright the whole picture is", &mut look.exposure, 0.0, 2.0),
        ("Contrast", "How far apart dark and bright are", &mut look.contrast, 0.5, 1.6),
        (
            "Saturation",
            "How strong the colors are. 0 is gray, 1 unchanged",
            &mut look.saturation,
            0.0,
            2.0,
        ),
        (
            "Temperature",
            "Left is colder and bluer, right warmer",
            &mut look.temperature,
            -1.0,
            1.0,
        ),
        (
            "Bloom",
            "How much bright places glow into their surroundings",
            &mut look.bloom,
            0.0,
            2.0,
        ),
        (
            "Bloom threshold",
            "How bright a place must be to glow",
            &mut look.bloom_threshold,
            0.0,
            1.0,
        ),
        ("Vignette", "Darkens the corners of the picture", &mut look.vignette, 0.0, 1.0),
        (
            "Fade",
            "Lifts the darkest parts to a soft gray, as on old film",
            &mut look.fade,
            0.0,
            1.0,
        ),
        (
            "Film grain",
            "Fine noise over the picture",
            &mut look.grain,
            0.0,
            1.0,
        ),
        (
            "Depth of field",
            "Lens blur: how much things get blurred that are nearer or farther than the sharp ones",
            &mut look.blur,
            0.0,
            1.0,
        ),
        (
            "Focus distance",
            "How far away things are sharp, in meters. Zero looks at what is in the middle of the picture",
            &mut look.focus,
            0.0,
            50.0,
        ),
        (
            "Auto exposure",
            "Adapts the brightness as an eye does: how much it gets used to dark and bright places",
            &mut look.adaptation,
            0.0,
            1.0,
        ),
    ],
);
}

/// Where trails in snow are kept, and for how long.
fn trails(ui: &mut Ui, environment: &mut Environment) {
    sliders(
        ui,
        [
            (
                "Area",
                "Width of the square that keeps trails in snow. Smaller gives finer trails",
                &mut environment.trail_size,
                0.0,
                256.0,
            ),
            (
                "Refill",
                "Seconds until snow has filled a trail again. Zero keeps trails",
                &mut environment.trail_refill,
                0.0,
                600.0,
            ),
        ],
    );
    name(ui, "Middle").on_hover_text("The middle of the square that keeps trails, as X and Z");
    ui.horizontal(|ui| {
        let center = &mut environment.trail_center;
        // They lie on the ground, so the second one is Z.
        axis_field(ui, 0, 2, DragValue::new(&mut center.x).speed(0.1));
        axis_field(ui, 2, 3, DragValue::new(&mut center.y).speed(0.1));
    });
    ui.end_row();
}
