//! Lists of interactions and processors, with their settings.

use egui::{DragValue, RichText, Ui};
use real_input::{Register, Setting, Step};

use crate::icons;
use crate::inspector;
use crate::theme::*;
use crate::widgets::{self, Tool};

/// "dead zone" is "Dead zone" on the screen.
pub(super) fn capital(name: &str) -> String {
    let mut letters = name.chars();
    let first = letters.next().map(char::to_uppercase);
    first.into_iter().flatten().chain(letters).collect()
}

/// The settings of one step. Those that are as usual are not written.
pub(super) fn settings(ui: &mut Ui, id: egui::Id, step: &mut Step, known: &[Setting]) {
    if known.is_empty() {
        return;
    }
    inspector::grid(ui, &format!("{id:?}"), |ui| {
        for setting in known {
            let help = setting.help.replace('`', "");
            inspector::name(ui, capital(setting.name)).on_hover_text(&help);
            let before = step.settings.get(setting.name).cloned();
            let mut now = before.clone().unwrap_or_else(|| setting.usual.into());
            if !setting.choices.is_empty() {
                widgets::combo((id, setting.name))
                    .selected_text(capital(&now))
                    .show_ui(ui, |ui| {
                        for choice in setting.choices {
                            ui.selectable_value(&mut now, choice.to_string(), capital(choice));
                        }
                    });
            } else if matches!(setting.usual, "true" | "false") {
                let mut on = now == "true";
                if widgets::check(ui, &mut on).on_hover_text(&help).changed() {
                    now = on.to_string();
                }
            } else {
                let mut number: f64 = now.parse().unwrap_or_default();
                let field = DragValue::new(&mut number).speed(0.01).max_decimals(3);
                if ui.add(field).on_hover_text(&help).changed() {
                    now = format!("{}", (number * 1000.0).round() / 1000.0);
                }
            }
            if now == setting.usual {
                step.settings.remove(setting.name);
            } else {
                step.settings.insert(setting.name.into(), now);
            }
            ui.end_row();
        }
    });
}

/// Steps one after the other, with a menu for more.
pub(super) fn list<T: ?Sized>(
    ui: &mut Ui,
    id: egui::Id,
    title: &str,
    about: &str,
    steps: &mut Vec<Step>,
    register: &Register<T>,
) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(medium(BODY)))
            .on_hover_text(about);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let button = Tool::new(icons::PLUS, about).show(ui);
            egui::Popup::menu(&button).show(|ui| {
                ui.set_min_width(220.0);
                for (name, known) in register.iter() {
                    let entry =
                        widgets::entry_with(ui, icons::PLUS_CIRCLE, GOOD, &capital(name), "", true);
                    if entry.on_hover_text(known.help).clicked() {
                        steps.push(Step {
                            name: name.into(),
                            ..Default::default()
                        });
                    }
                }
            });
        });
    });
    if steps.is_empty() {
        ui.label(RichText::new("None").color(FAINT));
    }
    let mut remove = None;
    for (index, step) in steps.iter_mut().enumerate() {
        let known = register
            .iter()
            .find(|(name, _)| *name == step.name)
            .map(|(_, known)| known);
        egui::Frame::new()
            .fill(CARD)
            .corner_radius(CORNER)
            .inner_margin(8)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let color = if known.is_some() { TEXT } else { ERROR };
                    let words = ui.label(RichText::new(capital(&step.name)).color(color));
                    words.on_hover_text(known.map_or("Nobody knows this step", |known| known.help));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if Tool::new(icons::TRASH, "Remove")
                            .color(WEAK)
                            .show(ui)
                            .clicked()
                        {
                            remove = Some(index);
                        }
                    });
                });
                settings(
                    ui,
                    id.with(index),
                    step,
                    known.map_or(&[], |known| known.settings),
                );
            });
    }
    if let Some(index) = remove {
        steps.remove(index);
    }
}
