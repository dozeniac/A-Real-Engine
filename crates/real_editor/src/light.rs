//! Finds out bounced light while the editor goes on, and puts it into the scene.

use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;

use egui::Ui;
use real_engine::render::{Bake, BounceScene, BouncedLight, Progress};
use real_runtime::bounce::{light_files, moves};

use crate::document::Id;
use crate::icons;
use crate::theme::*;
use crate::widgets::Tool as Button;
use crate::workspace::Workspace;

/// One object with bounced light, and the file that was made for it.
struct Found {
    id: Id,
    file: String,
    data: Vec<u8>,
}

/// Work on a thread of its own.
pub struct Baking {
    pub progress: Arc<Progress>,
    /// The scene that it belongs to.
    scene: String,
    found: Receiver<Vec<Found>>,
}

impl Baking {
    /// The share that is done, from 0 to 1.
    pub fn done(&self) -> f32 {
        self.progress.done()
    }
}

impl Drop for Baking {
    fn drop(&mut self) {
        self.progress.stop();
    }
}

impl Workspace {
    /// The objects of the scene that keep bounced light.
    fn bounced_lights(&self) -> Vec<Id> {
        let ids = self.document.ids().iter().copied();
        let has = |id: &Id| {
            let node = self.document.get(*id);
            node.is_some_and(|node| node.components.contains_key("BouncedLight"))
        };
        ids.filter(has).collect()
    }

    /// Starts to find out all bounced light of the scene.
    pub fn bake_light(&mut self, settings: Bake) -> Result<(), String> {
        if self.baking.is_some() {
            return Err("The light is being found out already".into());
        }
        if self.play.is_some() {
            return Err("Stop the game first".into());
        }
        let ids = self.bounced_lights();
        if ids.is_empty() {
            return Err("The scene has no object with BouncedLight".into());
        }
        let files = light_files(&self.scene_name, ids.len());
        let mut work = Vec::new();
        for (id, file) in ids.into_iter().zip(files) {
            let middle = self.document.world_matrix(id).w_axis.truncate();
            let entity = self.live.entity(id);
            let light = entity.and_then(|entity| self.live.app.world.get::<BouncedLight>(entity));
            let light = *light.ok_or("The bounced light is not in the scene yet")?;
            work.push((id, middle, light, file));
        }
        let scene = BounceScene::new(&mut self.live.app.world, moves);
        let progress = Arc::new(Progress::default());
        let (sender, found) = channel();
        let shared = progress.clone();
        std::thread::spawn(move || {
            let bake = |(id, middle, light, file)| {
                let grid = scene.bake(middle, &light, settings, &shared)?;
                let data = grid.to_bytes();
                Some(Found { id, file, data })
            };
            let all: Option<Vec<Found>> = work.into_iter().map(bake).collect();
            if let Some(all) = all {
                sender.send(all).ok();
            }
        });
        self.baking = Some(Baking {
            progress,
            scene: self.scene_name.clone(),
            found,
        });
        Ok(())
    }

    /// Puts light that was found out into the scene.
    pub fn follow_light(&mut self) {
        let Some(baking) = &self.baking else {
            return;
        };
        if baking.scene != self.scene_name {
            self.baking = None;
            return;
        }
        // Undo and files belong to the scene, not to the game that is played.
        if self.play.is_some() {
            return;
        }
        let found = match baking.found.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                self.baking = None;
                self.say("The bounced light could not be found out");
                return;
            }
            Ok(found) => found,
        };
        self.baking = None;
        for Found { file, data, .. } in &found {
            if let Err(problem) = self.project.write(file, data) {
                log::error!("{file}: {problem}");
                self.say(format!("The light could not be saved: {problem}"));
                return;
            }
        }
        self.refresh();
        for Found { id, file, .. } in &found {
            self.set_name(*id, "BouncedLight", "light", file);
        }
        self.say("The light now bounces off everything that stands still");
    }

    /// What the inspector offers below the fields of a BouncedLight.
    pub fn light_links(&mut self, ui: &mut Ui) {
        if let Some(baking) = &self.baking {
            let done = baking.done();
            ui.horizontal(|ui| {
                let bar = egui::ProgressBar::new(done).desired_width(150.0);
                ui.add(bar.show_percentage());
                let button = Button::new(icons::X, "Keep the light as it was");
                if button.show(ui).clicked() {
                    self.baking = None;
                }
            });
            ui.ctx().request_repaint_after(FOLLOW);
            return;
        }
        let mut wanted = None;
        ui.horizontal_wrapped(|ui| {
            let button = Button::new(
                icons::LIGHTBULB_FILAMENT,
                "Finds out how light bounces off everything that stands still. Do it again \
                 after you moved things or changed lights",
            );
            let button = button.text("Find out the light").color(APRICOT).raised();
            let button = button.show(ui);
            self.spots.push(("find out light".into(), button.rect));
            if button.clicked() {
                wanted = Some(Bake::default());
            }
            let quick = Button::new(icons::LIGHTNING, "A rough first look, in a moment");
            if quick.text("Quick").show(ui).clicked() {
                wanted = Some(Bake::QUICK);
            }
        });
        if let Some(settings) = wanted {
            if let Err(problem) = self.bake_light(settings) {
                self.say(problem);
            }
        }
    }
}

const FOLLOW: std::time::Duration = std::time::Duration::from_millis(100);
