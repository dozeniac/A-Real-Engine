//! The window of the texture generator: the kinds on the left, the texture in the middle, and
//! what makes it on the right.

use std::sync::Arc;

use egui::{
    pos2, vec2, Align, Align2, Color32, ColorImage, DragValue, Key, KeyboardShortcut, Layout,
    Modifiers, Rect, RichText, ScrollArea, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, TextureWrapMode, Ui,
};
use real_engine::prelude::{Vec2, Vec3};
use real_runtime::{AssetKind, TEXTURE_END};
use real_textures::{Ball, Cover, Drawn, Look, TextureGroup, TextureKind, TextureRecipe};

use super::files::Refused;
use super::worker::{Finished, News, Preview, Worker, SMALL};
use crate::document::Id;
use crate::icons;
use crate::inspector::{grid, name, number, slider};
use crate::theme::*;
use crate::widgets::{self, Tool};
use crate::workspace::Workspace;

const LARGEST: egui::Vec2 = vec2(1460.0, 940.0);
/// Of the screen, around the window.
const AROUND: egui::Vec2 = vec2(72.0, 84.0);
/// From this width on, the kinds have a column of their own.
const WITH_KINDS: f32 = 1000.0;
/// Below this width, the settings are below the texture.
const SIDE_BY_SIDE: f32 = 700.0;
const KINDS: f32 = 292.0;
const SETTINGS: f32 = 324.0;
const TILE: egui::Vec2 = vec2(86.0, 106.0);
/// The tiles of a strip above the texture.
const LOW_TILE: egui::Vec2 = vec2(72.0, 90.0);
const VARIATION: f32 = 74.0;
const VARIATIONS: u32 = 8;
const FOOT: f32 = 48.0;
const UNDO_STEPS: usize = 200;
/// The ball is drawn in steps of this many pixels, so that resizing does not draw all sizes.
const BALL_STEP: f32 = 64.0;
const LARGEST_BALL: f32 = 832.0;
const FIRST_LIGHT: Vec3 = Vec3::new(-0.55, 0.70, 0.62);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    Ball,
    Tiled,
    Maps,
}

/// What follows when the images are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum After {
    Stay,
    Put(Id),
    Close,
}

struct Shown {
    recipe: TextureRecipe,
    ball: TextureHandle,
    drawn: Arc<Drawn>,
    /// The images themselves, loaded when a view needs them.
    maps: Option<Vec<(&'static str, &'static str, TextureHandle)>>,
}

pub(super) struct Open {
    /// Once it is saved, its name stays.
    saved: Option<String>,
    name: String,
    /// The name is that of the kind until somebody types another one.
    named: bool,
    recipe: TextureRecipe,
    /// What is in the file, or what the window began with.
    kept: TextureRecipe,
    /// What the newest undo step ends with.
    settled: TextureRecipe,
    undo: Vec<TextureRecipe>,
    redo: Vec<TextureRecipe>,

    shown: Option<Shown>,
    asked: Option<(TextureRecipe, Ball)>,
    variations: Vec<(u32, Option<TextureHandle>)>,
    varied: Option<TextureRecipe>,
    order: u64,

    view: View,
    repeat: u32,
    light: Vec3,
    ball_size: u32,

    after: Option<After>,
    finished: Option<Box<Finished>>,
    in_the_way: Vec<String>,
    news: Option<Result<String, String>>,
    asks: bool,
    /// The list of kinds has to move to the chosen one.
    seek: bool,
    /// Whether that list is a column.
    column: bool,
}

impl Open {
    pub fn new(saved: Option<String>, recipe: TextureRecipe) -> Self {
        let name = saved.clone();
        Self {
            name: name.unwrap_or_else(|| recipe.kind.name().into()),
            named: saved.is_some(),
            saved,
            kept: recipe.clone(),
            settled: recipe.clone(),
            recipe,
            undo: Vec::new(),
            redo: Vec::new(),
            shown: None,
            asked: None,
            variations: Vec::new(),
            varied: None,
            order: 0,
            view: View::Ball,
            repeat: 2,
            light: FIRST_LIGHT,
            ball_size: 512,
            after: None,
            finished: None,
            in_the_way: Vec::new(),
            news: None,
            asks: false,
            seek: true,
            column: true,
        }
    }

    pub fn is_saving(&self) -> bool {
        self.after.is_some() && self.in_the_way.is_empty()
    }

    fn is_changed(&self) -> bool {
        self.recipe != self.kept
    }

    /// Somebody wants to close the window. Whether it has to ask first.
    pub fn asks(&mut self) -> bool {
        self.asks = self.is_changed();
        self.asks
    }

    fn step(&mut self, back: bool) {
        self.settle();
        let (from, to) = match back {
            true => (&mut self.undo, &mut self.redo),
            false => (&mut self.redo, &mut self.undo),
        };
        if let Some(recipe) = from.pop() {
            to.push(std::mem::replace(&mut self.recipe, recipe));
            self.settled = self.recipe.clone();
            self.seek = true;
        }
    }

    /// Makes everything since the last time one step.
    fn settle(&mut self) {
        if self.recipe == self.settled {
            return;
        }
        let before = std::mem::replace(&mut self.settled, self.recipe.clone());
        self.undo.push(before);
        self.redo.clear();
        if self.undo.len() > UNDO_STEPS {
            self.undo.remove(0);
        }
    }

    /// Another kind keeps the look and the size, and starts with its own usual numbers.
    fn choose(&mut self, kind: TextureKind) {
        let size = self.recipe.size;
        self.recipe = TextureRecipe {
            size,
            ..TextureRecipe::new(kind, self.recipe.look)
        };
        if !self.named {
            self.name = kind.name().into();
        }
    }
}

/// Things that a click asks for, done after everything was drawn.
#[derive(Default)]
struct Clicked {
    close: bool,
    leave: bool,
    undo: bool,
    redo: bool,
    save: Option<After>,
    replace: bool,
}

/// Returns whether to keep the window open.
pub fn show(ui: &mut Ui, workspace: &mut Workspace) -> bool {
    workspace.take_drawn(ui);
    let room = ui.ctx().content_rect().size() - AROUND;
    let size = room.min(LARGEST).max(vec2(260.0, 200.0));
    ui.set_width(size.x);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let Some(mut open) = workspace.textures.open.take() else {
        return false;
    };
    let mut clicked = Clicked::default();
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        ui.set_clip_rect(rect.expand(4.0));
        page(ui, workspace, &mut open, &mut clicked);
    });
    workspace.textures.open = Some(open);
    workspace.follow_texture(ui, clicked)
}

impl Workspace {
    /// Shows what the worker has drawn since the last time.
    fn take_drawn(&mut self, ui: &Ui) {
        let textures = &mut self.textures;
        let worker = textures.worker.get_or_insert_with(Worker::start);
        while let Some(news) = worker.news() {
            let load = |pixels: &[u8], size: u32| {
                let size = [size as usize; 2];
                let image = ColorImage::from_rgba_unmultiplied(size, pixels);
                let context = ui.ctx();
                context.load_texture("texture ball", image, TextureOptions::LINEAR)
            };
            if let News::Kind(kind, look, pixels) = news {
                textures.kinds.insert((kind, look), load(&pixels, SMALL));
                continue;
            }
            let Some(open) = &mut textures.open else {
                continue;
            };
            match news {
                News::Preview(preview) => {
                    let Preview {
                        recipe,
                        drawn,
                        ball,
                        ball_size,
                    } = *preview;
                    let ball = load(&ball, ball_size);
                    open.shown = Some(Shown {
                        recipe,
                        ball,
                        drawn,
                        maps: None,
                    });
                }
                News::Seed(order, seed, pixels) if order == open.order => {
                    let mut all = open.variations.iter_mut();
                    if let Some((_, place)) = all.find(|(known, _)| *known == seed) {
                        *place = Some(load(&pixels, SMALL));
                    }
                }
                News::Whole(Ok(finished)) => open.finished = Some(finished),
                News::Whole(Err(problem)) => {
                    open.after = None;
                    open.news = Some(Err(problem));
                }
                News::Seed(..) | News::Kind(..) => {}
            }
        }
    }

    /// Orders what the window needs, and does what was clicked. Returns whether it stays open.
    fn follow_texture(&mut self, ui: &Ui, clicked: Clicked) -> bool {
        let textures = &mut self.textures;
        let (Some(open), Some(worker)) = (&mut textures.open, &textures.worker) else {
            return false;
        };
        let typing = ui.ctx().text_edit_focused();
        let pressed = |shortcut: KeyboardShortcut| {
            !typing && ui.input_mut(|input| input.consume_shortcut(&shortcut))
        };
        let both = Modifiers::COMMAND | Modifiers::SHIFT;
        let redo = pressed(KeyboardShortcut::new(both, Key::Z))
            || pressed(KeyboardShortcut::new(Modifiers::COMMAND, Key::Y));
        let undo = pressed(KeyboardShortcut::new(Modifiers::COMMAND, Key::Z));
        let saves = pressed(KeyboardShortcut::new(Modifiers::COMMAND, Key::S));
        if undo || clicked.undo {
            open.step(true);
        } else if redo || clicked.redo {
            open.step(false);
        }
        if clicked.leave || (clicked.close && !open.asks()) {
            return false;
        }

        let still = !ui.ctx().egui_is_using_pointer();
        if still && !typing {
            open.settle();
        }
        let how = Ball {
            size: open.ball_size,
            light: open.light,
            relief: Ball::relief_of(open.recipe.look),
            ..Ball::default()
        };
        let wanted = (open.recipe.clone(), how);
        if open.asked.as_ref() != Some(&wanted) {
            worker.preview(wanted.0.clone(), how);
            open.asked = Some(wanted);
        }
        // Another seed is another variation of the same.
        let varied = TextureRecipe {
            seed: 0,
            size: 0,
            ..open.recipe.clone()
        };
        let shows_seed = open.variations.iter().any(|(s, _)| *s == open.recipe.seed);
        if still && (open.varied.as_ref() != Some(&varied) || !shows_seed) {
            let seed = open.recipe.seed.max(1);
            let first = (seed - 1) / VARIATIONS * VARIATIONS + 1;
            let seeds = first..first.saturating_add(VARIATIONS);
            let old = |seed: u32| {
                let known = open.variations.iter().find(|(known, _)| *known == seed);
                known.and_then(|(_, ball)| ball.clone())
            };
            open.variations = seeds.map(|seed| (seed, old(seed))).collect();
            open.order += 1;
            let recipes = open.variations.iter().map(|(seed, _)| TextureRecipe {
                seed: *seed,
                ..open.recipe.clone()
            });
            worker.seeds(open.order, recipes.collect());
            open.varied = Some(varied);
        }
        let look = open.recipe.look;
        if textures.ordered != Some(look) {
            let all = TextureKind::ALL.into_iter();
            let missing = all.filter(|kind| !textures.kinds.contains_key(&(*kind, look)));
            worker.kinds(missing.collect(), look);
            textures.ordered = Some(look);
        }

        let save = clicked.save.or(saves.then_some(After::Stay));
        if let (Some(after), None) = (save, open.after) {
            open.asks = false;
            open.news = None;
            open.after = Some(after);
            worker.whole(open.recipe.clone());
        }
        if worker.is_busy() || open.after.is_some() {
            ui.ctx().request_repaint();
        }
        if !self.write_open_texture(clicked.replace) {
            return true;
        }
        self.textures.open.is_some()
    }

    /// Writes the images when they are finished. Returns whether anything was tried.
    fn write_open_texture(&mut self, force: bool) -> bool {
        let Some(open) = &mut self.textures.open else {
            return false;
        };
        let waits = !open.in_the_way.is_empty() && !force;
        let (false, Some(after)) = (waits, open.after) else {
            return false;
        };
        let Some(finished) = open.finished.take() else {
            return false;
        };
        let (saved, wanted) = (open.saved.clone(), open.name.clone());
        let name = saved.unwrap_or_else(|| self.free_texture(&wanted));
        let written = self.write_texture(&name, &finished, force);
        let put = match (&written, after) {
            (Ok(_), After::Put(id)) => Some(self.put_texture(&name, finished.recipe.meters, id)),
            _ => None,
        };
        let Some(open) = &mut self.textures.open else {
            return true;
        };
        open.in_the_way.clear();
        match written {
            Ok(said) => {
                open.after = None;
                open.saved = Some(name.clone());
                open.name = name;
                open.named = true;
                open.kept = finished.recipe.clone();
                if finished.recipe.tidy() == open.recipe.tidy() {
                    // Numbers outside their range are in range now.
                    open.recipe = finished.recipe;
                }
                open.news = Some(put.unwrap_or(Ok(said)));
                if after == After::Close {
                    self.textures.open = None;
                }
            }
            Err(Refused::InTheWay(files)) => {
                open.finished = Some(finished);
                open.in_the_way = files;
            }
            Err(Refused::Problem(problem)) => {
                open.after = None;
                open.news = Some(Err(problem));
            }
        }
        true
    }
}

// ---------------------------------------------------------------------- the layout

fn page(ui: &mut Ui, workspace: &mut Workspace, open: &mut Open, clicked: &mut Clicked) {
    let all = ui.max_rect();
    head(ui, workspace, open, clicked);
    ui.add_space(8.0);
    let narrow = all.width() < SIDE_BY_SIDE;
    let foot_height = if narrow { FOOT * 2.0 } else { FOOT };
    let top = ui.cursor().top();
    let mut middle = Rect::from_min_max(pos2(all.left(), top), all.max);
    middle.max.y -= foot_height;
    let gap = 12.0;
    let inside = |ui: &mut Ui, rect: Rect, id: &str, content: &mut dyn FnMut(&mut Ui)| {
        let place = egui::UiBuilder::new().max_rect(rect).id_salt(id);
        ui.scope_builder(place, |ui| {
            ui.set_clip_rect(rect.expand(2.0).intersect(ui.clip_rect()));
            content(ui);
        });
    };

    let column = all.width() >= WITH_KINDS;
    open.seek |= open.column != column;
    open.column = column;
    if column {
        let kinds = middle.with_max_x(middle.left() + KINDS);
        inside(ui, kinds, "kinds", &mut |ui| {
            kinds_column(ui, workspace, open)
        });
        middle.min.x = kinds.right() + gap;
    } else {
        let strip = middle.with_max_y(middle.top() + LOW_TILE.y + 12.0);
        inside(ui, strip, "kinds", &mut |ui| {
            kinds_strip(ui, workspace, open)
        });
        middle.min.y = strip.bottom() + 6.0;
    }
    let spots = &mut workspace.spots;
    if narrow {
        // Everything below each other, moved together.
        inside(ui, middle, "all", &mut |ui| {
            ScrollArea::vertical()
                .id_salt("texture all")
                .auto_shrink(false)
                .show(ui, |ui| {
                    let width = ui.available_width();
                    let high = (width * 0.82).min(middle.height() * 0.72).max(170.0);
                    let (rect, _) = ui.allocate_exact_size(vec2(width, high), Sense::hover());
                    stage(ui, rect, open, spots);
                    ui.add_space(8.0);
                    variations(ui, open, spots);
                    ui.add_space(8.0);
                    settings(ui, open, spots);
                });
        });
    } else {
        let right = middle.with_min_x(middle.right() - SETTINGS);
        inside(ui, right, "settings", &mut |ui| {
            ScrollArea::vertical()
                .id_salt("texture settings")
                .auto_shrink(false)
                .show(ui, |ui| settings(ui, open, spots));
        });
        middle.max.x = right.left() - gap;
        let low = middle.with_min_y(middle.bottom() - VARIATION - 28.0);
        inside(ui, low, "variations", &mut |ui| variations(ui, open, spots));
        middle.max.y = low.top() - 8.0;
        stage(ui, middle, open, spots);
    }
    let below = all.with_min_y(all.bottom() - foot_height + 8.0);
    inside(ui, below, "foot", &mut |ui| {
        foot(ui, workspace, open, clicked, narrow);
    });
}

fn head(ui: &mut Ui, workspace: &mut Workspace, open: &mut Open, clicked: &mut Clicked) {
    ui.horizontal(|ui| {
        let icon = icons::of_asset(AssetKind::Texture);
        widgets::badge(ui, icon, icons::asset_color(AssetKind::Texture), 34.0);
        let width = ui.available_width() - 118.0;
        ui.vertical(|ui| {
            ui.set_max_width(width);
            ui.spacing_mut().item_spacing.y = 1.0;
            match &open.saved {
                Some(name) => {
                    let title = widgets::line(ui, name, medium(18.0), width);
                    ui.label(title);
                    let file = format!("textures/{name}{TEXTURE_END}");
                    let file = RichText::new(file).size(11.5).color(WEAK);
                    ui.add(egui::Label::new(file).truncate().selectable(false));
                }
                None => {
                    ui.label(RichText::new("Texture generator").font(medium(18.0)));
                    let about = "Pick a kind, change it, and save it as images and a material";
                    let about = RichText::new(about).size(11.5).color(WEAK);
                    ui.add(egui::Label::new(about).truncate().selectable(false));
                }
            }
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let close = Tool::new(icons::X, "Close").color(WEAK).show(ui);
            workspace.spots.push(("close texture".into(), close.rect));
            clicked.close |= close.clicked();
            widgets::divider(ui, widgets::SMALLER);
            let changed = open.recipe != open.settled;
            let redo = Tool::new(icons::ARROW_U_UP_RIGHT, "Redo (Ctrl+Y)");
            clicked.redo |= redo.enabled(!open.redo.is_empty()).show(ui).clicked();
            let undo = Tool::new(icons::ARROW_U_UP_LEFT, "Undo (Ctrl+Z)");
            let undo = undo.enabled(changed || !open.undo.is_empty()).show(ui);
            workspace.spots.push(("undo texture".into(), undo.rect));
            clicked.undo |= undo.clicked();
        });
    });
}

// ----------------------------------------------------------------------- the kinds

fn kinds_column(ui: &mut Ui, workspace: &mut Workspace, open: &mut Open) {
    let gap = 6.0;
    ScrollArea::vertical()
        .id_salt("texture kinds")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(gap, gap);
            for group in TextureGroup::ALL {
                let words = RichText::new(group.name()).font(medium(13.0)).color(WEAK);
                ui.label(words);
                let of_group: Vec<TextureKind> = TextureKind::ALL
                    .into_iter()
                    .filter(|kind| kind.group() == group)
                    .collect();
                for row in of_group.chunks(3) {
                    ui.horizontal(|ui| {
                        for kind in row {
                            kind_tile(ui, workspace, open, *kind, TILE);
                        }
                    });
                }
                ui.add_space(6.0);
            }
        });
}

fn kinds_strip(ui: &mut Ui, workspace: &mut Workspace, open: &mut Open) {
    ScrollArea::horizontal()
        .id_salt("texture kinds")
        .auto_shrink(false)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for kind in TextureKind::ALL {
                    kind_tile(ui, workspace, open, kind, LOW_TILE);
                }
            });
        });
}

fn kind_tile(
    ui: &mut Ui,
    workspace: &mut Workspace,
    open: &mut Open,
    kind: TextureKind,
    size: egui::Vec2,
) {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    workspace
        .spots
        .push((format!("kind {}", kind.name()), rect));
    if open.seek && open.recipe.kind == kind {
        ui.scroll_to_rect(rect, None);
        open.seek = false;
    }
    if ui.is_rect_visible(rect) {
        let chosen = open.recipe.kind == kind;
        let over = response.hovered() || response.has_focus();
        let fill = match (chosen, over) {
            (true, _) => CHOSEN,
            (false, true) => CARD_HOVER,
            (false, false) => CARD,
        };
        ui.painter().rect_filled(rect, 6.0, fill);
        let ball = Rect::from_min_size(rect.min, vec2(size.x, size.x)).shrink(5.0);
        // The ball of another look is better than none.
        let mut looks = std::iter::once(open.recipe.look).chain(Look::ALL);
        let known = looks.find_map(|look| workspace.textures.kinds.get(&(kind, look)));
        picture_or_place(ui, known, ball);
        let words = widgets::line(ui, kind.name(), font(12.0), size.x - 6.0);
        let at = pos2(rect.center().x - words.size().x * 0.5, ball.bottom() + 3.0);
        ui.painter().galley(at, words, TEXT);
        outline(ui, rect, chosen, over);
    }
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.on_hover_text(kind.name()).clicked() && open.recipe.kind != kind {
        open.choose(kind);
    }
}

fn picture_or_place(ui: &Ui, texture: Option<&TextureHandle>, rect: Rect) {
    match texture {
        Some(texture) => {
            let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter()
                .image(texture.id(), rect, whole, Color32::WHITE);
        }
        None => {
            let half = rect.width() * 0.5 - 1.0;
            ui.painter().circle_filled(rect.center(), half, INPUT);
        }
    }
}

fn outline(ui: &Ui, rect: Rect, chosen: bool, over: bool) {
    if chosen || over {
        let color = if chosen { ACCENT } else { LINE };
        let line = Stroke::new(1.5, color);
        ui.painter()
            .rect_stroke(rect, 6.0, line, StrokeKind::Inside);
    }
}

// --------------------------------------------------------------------- the texture

fn stage(ui: &mut Ui, rect: Rect, open: &mut Open, spots: &mut Vec<(String, Rect)>) {
    spots.push(("texture stage".into(), rect));
    ui.painter().rect_filled(rect, RADIUS, INPUT);
    match open.view {
        View::Ball => ball_view(ui, rect, open),
        View::Tiled => tiled_view(ui, rect, open),
        View::Maps => maps_view(ui, rect, open),
    }
    if open.shown.is_none() {
        let painter = ui.painter();
        let words = "Drawing the texture";
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            words,
            font(BODY),
            WEAK,
        );
    }
    let place = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(rect.width() - 16.0, 34.0));
    // On top of the texture, so it takes no room of its own.
    let over = &mut ui.new_child(egui::UiBuilder::new().max_rect(place));
    over.horizontal(|ui| {
        widgets::group(ui, |ui| {
            for (view, icon, text, hint) in [
                (View::Ball, icons::SPHERE, "Ball", "On a ball with light"),
                (
                    View::Tiled,
                    icons::GRID_FOUR,
                    "Tiled",
                    "Repeated side by side, to look for patterns",
                ),
                (
                    View::Maps,
                    icons::STACK,
                    "Maps",
                    "The images: color, normal map, surface, height",
                ),
            ] {
                let on = open.view == view;
                let button = Tool::new(icon, hint).text(text).on(on).show(ui);
                spots.push((format!("texture view {text}"), button.rect));
                if button.clicked() {
                    open.view = view;
                }
            }
        });
        if open.view == View::Tiled {
            widgets::group(ui, |ui| {
                for (count, text) in [(1, "1×"), (2, "2×"), (4, "4×")] {
                    let tool = Tool::new("", "How often it is repeated").text(text);
                    if tool.on(open.repeat == count).show(ui).clicked() {
                        open.repeat = count;
                    }
                }
            });
        }
    });
    // A thin line while the newest changes are being drawn.
    let is_new = open.shown.as_ref().map(|shown| &shown.recipe) == Some(&open.recipe);
    if !is_new || open.is_saving() {
        let time = ui.input(|input| input.time) as f32;
        let line = rect.with_min_y(rect.bottom() - 3.0).shrink2(vec2(6.0, 0.0));
        let from = line.left() + (time * 0.9).fract() * line.width();
        let lit = line
            .with_min_x(from)
            .with_max_x((from + 90.0).min(line.right()));
        ui.painter().rect_filled(lit, 1.5, ACCENT);
        ui.ctx().request_repaint();
    }
}

fn ball_view(ui: &mut Ui, rect: Rect, open: &mut Open) {
    let room = rect.shrink2(vec2(16.0, 16.0)).with_min_y(rect.top() + 48.0);
    let side = room.width().min(room.height()).max(40.0);
    let place = Rect::from_center_size(room.center(), vec2(side, side));
    let pixels = side * ui.ctx().pixels_per_point();
    let pixels = (pixels / BALL_STEP).ceil() * BALL_STEP;
    open.ball_size = pixels.clamp(BALL_STEP * 2.0, LARGEST_BALL) as u32;
    if let Some(shown) = &open.shown {
        picture_or_place(ui, Some(&shown.ball), place);
    }
    let id = ui.scope_id().with("ball");
    let response = ui.interact(place, id, Sense::click_and_drag());
    if let (true, Some(at)) = (response.dragged(), response.interact_pointer_pos()) {
        let toward = (at - place.center()) / (side * 0.5);
        let flat = Vec2::new(toward.x, -toward.y).clamp_length_max(0.95);
        open.light = flat.extend((1.0 - flat.length_squared()).sqrt().max(0.25));
    }
    if response.double_clicked() {
        open.light = FIRST_LIGHT;
    }
    response
        .on_hover_cursor(egui::CursorIcon::Grab)
        .on_hover_text_at_pointer("Drag to turn the light. Double-click puts it back");
}

/// The images of the shown texture on the graphics card.
fn maps<'a>(ui: &Ui, open: &'a mut Open) -> &'a [(&'static str, &'static str, TextureHandle)] {
    let Some(shown) = &mut open.shown else {
        return &[];
    };
    let drawn = shown.drawn.clone();
    let hard = shown.recipe.look == Look::PixelArt;
    shown.maps.get_or_insert_with(|| {
        let mut options = match hard {
            true => TextureOptions::NEAREST,
            false => TextureOptions::LINEAR,
        };
        options.wrap_mode = TextureWrapMode::Repeat;
        let load = |name: &'static str, about: &'static str, pixels: &[u8]| {
            let size = [drawn.size as usize; 2];
            let image = ColorImage::from_rgba_unmultiplied(size, pixels);
            (name, about, ui.ctx().load_texture(name, image, options))
        };
        let mut all = vec![
            load("Color", "The color without any light in it", &drawn.color),
            load(
                "Normal map",
                "Which way each bump faces, so that light falls on it as on real bumps",
                &drawn.normal,
            ),
            load(
                "Surface",
                "Three in one: ambient occlusion in red, roughness in green, metallic in blue",
                &drawn.surface,
            ),
            load(
                "Height",
                "White is high. Gives the surface depth when seen from the side (parallax)",
                &drawn.height,
            ),
        ];
        if hard {
            // Pixel art is saved without it.
            all.pop();
        }
        if let Some(glow) = &drawn.glow {
            all.push(load("Emission", "What shines by itself", glow));
        }
        all
    })
}

fn tiled_view(ui: &mut Ui, rect: Rect, open: &mut Open) {
    let times = open.repeat as f32;
    if let Some((_, _, color)) = maps(ui, open).first() {
        let inner = rect.shrink(1.0);
        let step = inner.height() / times;
        let shown = Rect::from_min_size(pos2(0.0, 0.0), inner.size() / step);
        egui::Image::new(egui::load::SizedTexture::new(color.id(), inner.size()))
            .uv(shown)
            .corner_radius(RADIUS)
            .paint_at(ui, inner);
    }
}

fn maps_view(ui: &mut Ui, rect: Rect, open: &mut Open) {
    let room = rect.shrink(12.0).with_min_y(rect.top() + 50.0);
    let all = maps(ui, open);
    let count = all.len().max(1);
    let (gap, label) = (10.0, 20.0);
    // As many columns as make the images largest.
    let side_of = |columns: usize| {
        let rows = count.div_ceil(columns);
        let wide = (room.width() - gap * (columns - 1) as f32) / columns as f32;
        let high = (room.height() - gap * (rows - 1) as f32) / rows as f32 - label;
        wide.min(high)
    };
    let best = (1..=count)
        .rev()
        .max_by(|a, b| side_of(*a).total_cmp(&side_of(*b)));
    let columns = best.unwrap_or(1);
    let side = side_of(columns).max(20.0);
    let rows = count.div_ceil(columns);
    let whole = vec2(
        columns as f32 * (side + gap) - gap,
        rows as f32 * (side + label + gap) - gap,
    );
    let start = room.center() - whole * 0.5;
    for (index, (name, about, texture)) in all.iter().enumerate() {
        let (column, row) = ((index % columns) as f32, (index / columns) as f32);
        let at = start + vec2(column * (side + gap), row * (side + label + gap));
        let words = widgets::line(ui, name, font(12.5), side);
        ui.painter().galley(at, words, TEXT);
        let place = Rect::from_min_size(at + vec2(0.0, label), vec2(side, side));
        picture_or_place(ui, Some(texture), place);
        let id = ui.scope_id().with(("map", index));
        ui.interact(place, id, Sense::hover()).on_hover_text(*about);
    }
}

/// The same texture with other random numbers.
fn variations(ui: &mut Ui, open: &mut Open, spots: &mut Vec<(String, Rect)>) {
    ui.horizontal(|ui| {
        let words = RichText::new("Variations").font(medium(13.0)).color(WEAK);
        let hint = "The same settings with another random start (seed)";
        ui.label(words).on_hover_text(hint);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let more = Tool::new(icons::DICE_FIVE, "Show others")
                .text("More")
                .slim();
            let more = more.color(YELLOW).show(ui);
            spots.push(("more variations".into(), more.rect));
            if more.clicked() {
                let first = open.variations.first().map_or(1, |(seed, _)| *seed);
                open.recipe.seed = first.saturating_add(VARIATIONS);
            }
            let first = open.variations.first().is_some_and(|(seed, _)| *seed > 1);
            if first && Tool::new("", "").text("Back").slim().show(ui).clicked() {
                let first = open.variations.first().map_or(1, |(seed, _)| *seed);
                open.recipe.seed = first.saturating_sub(VARIATIONS).max(1);
            }
        });
    });
    let gap = 6.0;
    let count = open.variations.len().max(1) as f32;
    let fits = ((ui.available_width() + gap) / (56.0 + gap))
        .floor()
        .min(count);
    let side = ((ui.available_width() + gap) / fits - gap).min(VARIATION);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (seed, ball) in open.variations.iter().take(fits as usize) {
            let (rect, response) = ui.allocate_exact_size(vec2(side, side), Sense::click());
            spots.push((format!("variation {seed}"), rect));
            let (chosen, over) = (open.recipe.seed == *seed, response.hovered());
            let fill = if chosen { CHOSEN } else { CARD };
            ui.painter().rect_filled(rect, 6.0, fill);
            picture_or_place(ui, ball.as_ref(), rect.shrink(4.0));
            outline(ui, rect, chosen, over);
            let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
            if response.on_hover_text(format!("Seed {seed}")).clicked() {
                open.recipe.seed = *seed;
            }
        }
    });
}

// -------------------------------------------------------------------- the settings

fn part(ui: &mut Ui, icon: &str, color: Color32, title: &str, content: impl FnOnce(&mut Ui)) {
    let id = egui::Id::unique(("texture", title));
    if widgets::section(ui, id, icon, color, title, false).0 {
        widgets::settings(ui, content);
    }
}

fn row(ui: &mut Ui, label: &str, help: &str, content: impl FnOnce(&mut Ui)) {
    name(ui, label).on_hover_text(help);
    content(ui);
    ui.end_row();
}

fn share(ui: &mut Ui, label: &str, help: &str, value: &mut f32, low: f32, high: f32) {
    row(ui, label, help, |ui| {
        ui.add(slider(value, low..=high).max_decimals(2));
    });
}

fn color_button(ui: &mut Ui, color: &mut Vec3) -> bool {
    let mut shown = color
        .to_array()
        .map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
    let changed = ui.color_edit_button_srgb(&mut shown).changed();
    if changed {
        *color = Vec3::from(shown.map(|part| part as f32 / 255.0));
    }
    changed
}

fn settings(ui: &mut Ui, open: &mut Open, spots: &mut Vec<(String, Rect)>) {
    let kind = open.recipe.kind;
    let usual = TextureRecipe {
        seed: open.recipe.seed,
        size: open.recipe.size,
        ..TextureRecipe::new(kind, open.recipe.look)
    };
    part(ui, icons::SWATCHES, PINK, "Look", |ui| {
        let width = (ui.available_width() - 4.0) / 2.0 - 2.0;
        for pair in Look::ALL.chunks(2) {
            widgets::group(ui, |ui| {
                for look in pair {
                    let hint = match look {
                        Look::Realistic => "Fine detail, as in a photo",
                        Look::Stylized => "Painted, with larger shapes",
                        Look::LowPoly => "Flat faces and few colors",
                        Look::PixelArt => "A small image with hard pixels",
                    };
                    let on = open.recipe.look == *look;
                    let button = Tool::new("", hint).text(look.name()).wide(width);
                    let button = button.on(on).show(ui);
                    spots.push((format!("look {}", look.name()), button.rect));
                    if button.clicked() && !on {
                        open.recipe.set_look(*look);
                    }
                }
            });
        }
    });
    let recipe = &mut open.recipe;
    part(ui, icons::GRID_NINE, APRICOT, "Pattern", |ui| {
        grid(ui, "texture pattern", |ui| {
            let most = TextureRecipe::MOST_ACROSS;
            row(
                ui,
                "Density",
                "How many parts lie side by side in the image: bricks, stones, planks, waves",
                |ui| {
                    let field = slider(&mut recipe.across, 1..=most.min(usual.across.max(8) * 3));
                    ui.add(field);
                },
            );
            if kind.has_gaps() {
                let help = "The width of the gaps between the parts";
                share(ui, "Gaps", help, &mut recipe.gaps, 0.0, 1.0);
            }
            let help = "How high and low the surface is: the strength of the normal map and the \
                        depth of the height map";
            share(ui, "Relief", help, &mut recipe.relief, 0.0, 3.0);
            let help = "Cracks, chips and stains";
            share(ui, "Wear", help, &mut recipe.wear, 0.0, 1.0);
            let help = "Above 0 it is smoother and shinier, as if polished or wet. Below 0 it is \
                        rougher and duller (roughness)";
            share(ui, "Gloss", help, &mut recipe.polish, -1.0, 1.0);
            if kind == TextureKind::Lava {
                let help = "How bright the lava shines (emission)";
                share(ui, "Emission", help, &mut recipe.glow, 0.0, 5.0);
            }
        });
    });
    part(ui, icons::PALETTE, PURPLE, "Colors", |ui| {
        grid(ui, "texture colors", |ui| {
            let mut colors = recipe.palette();
            let mut changed = false;
            for (color, swatch) in colors.iter_mut().zip(kind.swatches()) {
                row(ui, swatch.name, "Click to change the color", |ui| {
                    changed |= color_button(ui, color);
                });
            }
            if changed {
                recipe.colors = Some(colors);
            }
            let help = "How much the color differs from part to part";
            share(ui, "Variation", help, &mut recipe.variety, 0.0, 1.0);
        });
        if recipe.colors.is_some() {
            ui.add_space(4.0);
            if widgets::secondary(ui, "", "Usual colors").clicked() {
                recipe.colors = None;
            }
        }
    });
    part(ui, icons::PLANT, GREEN, "On top", |ui| {
        grid(ui, "texture cover", |ui| {
            let help = "Something that lies on it or grows on it, first where it would in nature";
            row(ui, "Cover", help, |ui| {
                let list = widgets::combo("texture cover");
                let list = list.selected_text(recipe.cover.name());
                let list = list.width(ui.available_width());
                let shown = list.show_ui(ui, |ui| {
                    for cover in Cover::ALL {
                        let entry = ui.selectable_label(recipe.cover == cover, cover.name());
                        spots.push((format!("cover {}", cover.name()), entry.rect));
                        if entry.clicked() && recipe.cover != cover {
                            recipe.cover = cover;
                            recipe.cover_color = None;
                        }
                    }
                });
                spots.push(("texture cover".into(), shown.response.rect));
            });
            if recipe.cover != Cover::None {
                let help = "How much of the surface is covered";
                share(ui, "Amount", help, &mut recipe.cover_amount, 0.0, 1.0);
                row(ui, "Color", "Click to change the color", |ui| {
                    let mut color = recipe.cover_color.unwrap_or(recipe.cover.color());
                    if color_button(ui, &mut color) {
                        recipe.cover_color = Some(color);
                    }
                });
            }
        });
    });
    part(ui, icons::IMAGE, CYAN, "Images", |ui| {
        grid(ui, "texture images", |ui| {
            let help = "Width and height of the images. Larger ones are sharper up close and need \
                        more memory";
            row(ui, "Resolution", help, |ui| {
                let list = widgets::combo("texture size").width(ui.available_width());
                let sizes: &[u32] = match recipe.look {
                    Look::PixelArt => &TextureRecipe::PIXEL_SIZES,
                    _ => &TextureRecipe::SIZES,
                };
                let text = |size: u32| format!("{size} × {size}");
                let list = list.selected_text(text(recipe.size));
                list.show_ui(ui, |ui| {
                    for size in sizes {
                        ui.selectable_value(&mut recipe.size, *size, text(*size));
                    }
                });
            });
            let help = "How wide a piece of wall or ground the image shows. Sets the depth of the \
                        material, and how often it repeats on an object that you put it on";
            row(ui, "Real width", help, |ui| {
                let field = DragValue::new(&mut recipe.meters).range(0.05..=100.0);
                number(ui, field.speed(0.02).max_decimals(2).suffix(" m"));
            });
            let help = "The random start. The same number always gives the same texture";
            row(ui, "Seed", help, |ui| {
                number(ui, DragValue::new(&mut recipe.seed).range(1..=1_000_000));
            });
        });
    });
    if *recipe != usual {
        ui.add_space(8.0);
        let reset = widgets::secondary(ui, icons::ARROW_COUNTER_CLOCKWISE, "Reset settings");
        spots.push(("reset texture".into(), reset.rect));
        let hint = format!(
            "Back to the usual settings for {}",
            kind.name().to_lowercase()
        );
        if reset.on_hover_text(hint).clicked() {
            *recipe = usual;
        }
    }
    ui.add_space(8.0);
}

// ------------------------------------------------------------------------ the foot

fn foot(
    ui: &mut Ui,
    workspace: &mut Workspace,
    open: &mut Open,
    clicked: &mut Clicked,
    narrow: bool,
) {
    let row = vec2(ui.available_width(), 32.0);
    if narrow {
        ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Center), |ui| {
            foot_words(ui, open);
        });
    }
    ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
        foot_buttons(ui, workspace, open, clicked, narrow);
        if !narrow {
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                foot_words(ui, open)
            });
        }
    });
}

fn foot_words(ui: &mut Ui, open: &mut Open) {
    let (icon, color, words) = if !open.in_the_way.is_empty() {
        let files = open.in_the_way.join(", ");
        let words = format!("Somebody changed {files}. Replace that?");
        (icons::WARNING, WARN, words)
    } else if open.is_saving() {
        let words = "Drawing the images in full size".into();
        (icons::FLOPPY_DISK, BLUE, words)
    } else if open.asks {
        (icons::WARNING, WARN, "Save your changes?".into())
    } else if let Some(Err(problem)) = &open.news {
        (icons::WARNING, ERROR, problem.clone())
    } else if let (Some(Ok(said)), false) = (&open.news, open.is_changed()) {
        (icons::CHECK_CIRCLE, GOOD, said.clone())
    } else if open.saved.is_none() {
        name_field(ui, open);
        return;
    } else if open.is_changed() {
        (icons::PENCIL_SIMPLE, WARN, "Unsaved changes".into())
    } else {
        (icons::CHECK_CIRCLE, GOOD, "Saved".into())
    };
    ui.label(RichText::new(icon).font(solid(17.0)).color(color));
    let words = egui::Label::new(RichText::new(&words)).truncate();
    ui.add(words).on_hover_text(match &open.news {
        Some(Ok(said) | Err(said)) => said.clone(),
        None => String::new(),
    });
}

fn name_field(ui: &mut Ui, open: &mut Open) {
    ui.label(RichText::new("Name").color(WEAK));
    let width = (ui.available_width() - 8.0).clamp(60.0, 240.0);
    let field = egui::TextEdit::singleline(&mut open.name)
        .hint_text(open.recipe.kind.name())
        .desired_width(width);
    if ui.add(field).changed() {
        open.named = !open.name.trim().is_empty();
    }
}

fn foot_buttons(
    ui: &mut Ui,
    workspace: &mut Workspace,
    open: &mut Open,
    clicked: &mut Clicked,
    narrow: bool,
) {
    if !open.in_the_way.is_empty() {
        clicked.replace |= widgets::primary(ui, "", "Replace", true).clicked();
        if widgets::secondary(ui, "", "Keep them").clicked() {
            open.in_the_way.clear();
            open.after = None;
            open.finished = None;
        }
        return;
    }
    let ready = !open.is_saving();
    if open.asks {
        let save = widgets::primary(ui, icons::FLOPPY_DISK, "Save", ready);
        workspace.spots.push(("save and close".into(), save.rect));
        if save.clicked() {
            clicked.save = Some(After::Close);
        }
        clicked.leave |= widgets::secondary(ui, "", "Discard").clicked();
        open.asks &= !widgets::secondary(ui, "", "Go back").clicked();
        return;
    }
    let target = match workspace.selection[..] {
        [id] if workspace.takes_material(id) => {
            let node = workspace.document.get(id);
            node.map(|node| (id, node.name.clone()))
        }
        _ => None,
    };
    let to_save = open.saved.is_none() || open.is_changed();
    if let Some((id, object)) = target {
        let short: String = object.chars().take(18).collect();
        let text = match narrow {
            true => "Put on object".to_string(),
            false => format!("Put on {short}"),
        };
        let put = widgets::primary(ui, icons::PAINT_BUCKET, &text, ready);
        workspace.spots.push(("put texture".into(), put.rect));
        let hint = format!("Saves it and gives its material to {object}");
        if put.on_hover_text(hint).clicked() {
            clicked.save = Some(After::Put(id));
        }
        let save = ui.add_enabled_ui(to_save && ready, |ui| {
            widgets::secondary(ui, icons::FLOPPY_DISK, "Save")
        });
        workspace
            .spots
            .push(("save texture".into(), save.inner.rect));
        if save.inner.clicked() {
            clicked.save = Some(After::Stay);
        }
        return;
    }
    let save = widgets::primary(ui, icons::FLOPPY_DISK, "Save", to_save && ready);
    workspace.spots.push(("save texture".into(), save.rect));
    let hint = "Writes the images and a material. Select an object first to put it on there";
    if save.on_hover_text(hint).clicked() {
        clicked.save = Some(After::Stay);
    }
}
