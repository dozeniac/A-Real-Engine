//! What an exported game shows before its first scene, and a small picture of
//! it.

use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, TextureHandle, TextureOptions, Ui};
use real_engine::prelude::Vec2;
use real_runtime::made_with::{self, MadeWith};
use real_runtime::{AssetKind, Project};

use crate::inspector;
use crate::theme::*;
use crate::widgets;
use crate::workspace::file_label;

/// How wide the picture is for its height, as on most screens.
const WIDE: f32 = 16.0 / 9.0;
/// So many units a game has on the shorter side of a screen.
const UNITS: f32 = 720.0;

const HINT: &str = "The exported game shows this for a moment before its first scene, which is loaded meanwhile. Any key, click or touch ends it early. You can change it or turn it off. It is not shown when you press Play here.";

/// The rows in the settings of the project.
pub(super) fn settings(
    ui: &mut Ui,
    look: &mut MadeWith,
    assets: &[(AssetKind, String)],
    project: &Project,
    spots: &mut Vec<(String, Rect)>,
) {
    inspector::name(ui, "Start screen");
    let check = widgets::check(ui, &mut look.show).on_hover_text(HINT);
    spots.push(("start screen".into(), check.rect));
    ui.end_row();
    if !look.show {
        return;
    }
    inspector::name(ui, "");
    preview(ui, look, project);
    ui.end_row();
    inspector::name(ui, "Start text");
    let field = egui::TextEdit::singleline(&mut look.text).hint_text("No text");
    ui.add(field.desired_width(f32::INFINITY));
    ui.end_row();
    inspector::name(ui, "Start picture");
    let label = |image: &str| match image {
        "" => "A Real Engine".to_string(),
        image => file_label(image).to_string(),
    };
    widgets::combo("picture at the start")
        .selected_text(label(&look.image))
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut look.image, String::new(), label(""));
            for (_, name) in assets.iter().filter(|asset| asset.0 == AssetKind::Image) {
                ui.selectable_value(&mut look.image, name.clone(), label(name));
            }
        })
        .response
        .on_hover_text(
            "The engine's logo, or an image of your project, such as the logo of your studio.",
        );
    ui.end_row();
    inspector::name(ui, "Start color");
    ui.color_edit_button_srgb(&mut look.background)
        .on_hover_text("Behind the text and the picture");
    ui.end_row();
    inspector::name(ui, "Start time");
    let slider = egui::Slider::new(&mut look.seconds, 0.5..=made_with::LONGEST);
    ui.add(slider.max_decimals(1).suffix(" s"))
        .on_hover_text("How long it stays. It stays longer if the first scene is not loaded yet.");
    ui.end_row();
}

/// A picture for the screen, or none if the file is not one.
fn texture(
    ui: &Ui,
    name: &str,
    read: impl FnOnce() -> Option<image::RgbaImage>,
) -> Option<TextureHandle> {
    let id = egui::Id::unique(("start screen", name));
    if let Some(known) = ui.data(|data| data.get_temp::<Option<TextureHandle>>(id)) {
        return known;
    }
    let texture = read().map(|picture| {
        let size = [picture.width() as usize, picture.height() as usize];
        let picture = egui::ColorImage::from_rgba_unmultiplied(size, &picture);
        ui.ctx().load_texture(name, picture, TextureOptions::LINEAR)
    });
    ui.data_mut(|data| data.insert_temp(id, texture.clone()));
    texture
}

fn wordmark() -> Option<image::RgbaImage> {
    let words = image::load_from_memory(made_with::WORDMARK)
        .ok()?
        .to_luma8();
    Some(image::RgbaImage::from_fn(
        words.width(),
        words.height(),
        |x, y| image::Rgba([255, 255, 255, words.get_pixel(x, y).0[0]]),
    ))
}

/// The same as the game shows, only smaller.
fn preview(ui: &mut Ui, look: &MadeWith, project: &Project) {
    let width = ui.available_width();
    let (area, response) = ui.allocate_exact_size(vec2(width, width / WIDE), Sense::hover());
    response.on_hover_text(HINT);
    let painter = ui.painter_at(area);
    let [r, g, b] = look.background;
    painter.rect_filled(area, 6.0, Color32::from_rgb(r, g, b));
    let scale = area.height() / UNITS;
    let (text_color, name_color) = look.colors();
    let own = !look.image.is_empty();
    let light = || {
        let light = made_with::glow(256, own);
        image::RgbaImage::from_raw(light.width, light.height, light.rgba)
    };
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    if let Some(light) = texture(ui, if own { "white light" } else { "light" }, light) {
        let place = Rect::from_center_size(area.center(), vec2(1.0, 1.0) * made_with::GLOW * scale);
        painter.image(light.id(), place, whole, Color32::WHITE);
    }
    let mut pictures = Vec::new();
    if look.image.is_empty() {
        let gem = || Some(crate::hub::logo_picture(256));
        pictures.push((texture(ui, "gem", gem), Vec2::splat(made_with::GEM)));
        pictures.push((texture(ui, "wordmark", wordmark), made_with::NAME));
    } else {
        let read = || {
            let bytes = project.read(&look.image).ok()?;
            Some(image::load_from_memory(&bytes).ok()?.to_rgba8())
        };
        let picture = texture(ui, &look.image, read);
        let size = picture.as_ref().map_or(Vec2::ZERO, |picture| {
            let [width, height] = picture.resolution();
            made_with::fitted(width as u32, height as u32)
        });
        pictures.push((picture, size));
    }
    let [r, g, b] = text_color;
    let font = FontId::proportional(made_with::TEXT * scale);
    let text = painter.layout_no_wrap(look.text.clone(), font, Color32::from_rgb(r, g, b));
    let has_text = !look.text.is_empty();
    let gap = made_with::GAP * scale;
    let mut height: f32 = pictures.iter().map(|(_, size)| size.y * scale).sum();
    height += gap * (pictures.len() - 1) as f32;
    if has_text {
        height += text.size().y + gap;
    }
    let mut top = area.center().y - height * 0.5;
    if has_text {
        let size = text.size();
        let corner = Align2::CENTER_TOP.anchor_size(pos2(area.center().x, top), size);
        painter.galley(corner.min, text, WEAK);
        top += size.y + gap;
    }
    for (number, (picture, size)) in pictures.into_iter().enumerate() {
        let size = vec2(size.x, size.y) * scale;
        let place = Rect::from_min_size(pos2(area.center().x - size.x * 0.5, top), size);
        if let Some(picture) = picture {
            // Only the engine's name is white and takes any color.
            let [r, g, b] = if number == 1 { name_color } else { [255; 3] };
            painter.image(picture.id(), place, whole, Color32::from_rgb(r, g, b));
        }
        top += size.y + gap;
    }
}
