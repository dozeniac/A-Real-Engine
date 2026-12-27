//! Trying a game out with several players on one computer: more windows that play
//! the same scene, and a network that is as bad as one likes.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

use egui::{RichText, Ui};
use real_runtime::NetTrouble;

use crate::export;
use crate::icons;
use crate::theme::*;
use crate::widgets::Tool;
use crate::workspace::Workspace;

pub const MOST_PLAYERS: usize = 4;
/// What the other windows play, as it is now and not as it was saved.
const SCENE: &str = ".editor/playing.scene.ron";

pub struct Network {
    pub name: &'static str,
    icon: &'static str,
    pub about: &'static str,
    /// How many seconds a message takes, by how much that changes, and how
    /// many of all messages get lost.
    pub delay: f32,
    pub jitter: f32,
    pub loss: f32,
}

pub const NETWORKS: [Network; 4] = [
    Network {
        name: "This computer",
        icon: icons::DESKTOP,
        about: "Messages arrive at once",
        delay: 0.0,
        jitter: 0.0,
        loss: 0.0,
    },
    Network {
        name: "Usual internet",
        icon: icons::WIFI_HIGH,
        about: "40 ms each way, 1% gets lost",
        delay: 0.04,
        jitter: 0.01,
        loss: 0.01,
    },
    Network {
        name: "Far away",
        icon: icons::GLOBE_HEMISPHERE_WEST,
        about: "120 ms each way, 2% gets lost",
        delay: 0.12,
        jitter: 0.03,
        loss: 0.02,
    },
    Network {
        name: "Bad reception",
        icon: icons::WIFI_LOW,
        about: "200 ms each way, 10% gets lost",
        delay: 0.2,
        jitter: 0.08,
        loss: 0.1,
    },
];

/// The other players, and how their messages travel.
pub struct Company {
    /// Together with the one in the editor.
    pub players: usize,
    pub delay: f32,
    pub jitter: f32,
    pub loss: f32,
    windows: Vec<Child>,
}

impl Default for Company {
    fn default() -> Self {
        Self {
            players: 1,
            delay: 0.0,
            jitter: 0.0,
            loss: 0.0,
            windows: Vec::new(),
        }
    }
}

impl Company {
    pub fn choose(&mut self, network: &Network) {
        (self.delay, self.jitter, self.loss) = (network.delay, network.jitter, network.loss);
    }

    fn has(&self, network: &Network) -> bool {
        (self.delay, self.jitter, self.loss) == (network.delay, network.jitter, network.loss)
    }

    pub fn trouble(&self) -> Option<NetTrouble> {
        let any = self.delay + self.jitter + self.loss > 0.0;
        any.then(|| NetTrouble::of(self.delay, self.jitter, self.loss))
    }

    /// Those that are open, without the ones that were closed by hand.
    pub fn windows(&mut self) -> usize {
        let open = |window: &mut Child| matches!(window.try_wait(), Ok(None));
        self.windows.retain_mut(open);
        self.windows.len()
    }

    pub fn close(&mut self) {
        for mut window in self.windows.drain(..) {
            // It may have been closed already.
            window.kill().ok();
            window.wait().ok();
        }
    }
}

impl Drop for Company {
    fn drop(&mut self) {
        self.close();
    }
}

/// What a window says, in the console of the editor.
fn listen(window: &mut Child, player: usize) {
    let Some(words) = window.stderr.take() else {
        return;
    };
    std::thread::spawn(move || {
        for line in BufReader::new(words).lines().map_while(Result::ok) {
            match line.split_once(": ") {
                Some(("ERROR", text)) => log::error!("Player {player}: {text}"),
                Some(("WARN", text)) => log::warn!("Player {player}: {text}"),
                Some(("INFO", text)) => log::info!("Player {player}: {text}"),
                _ => log::info!("Player {player}: {line}"),
            }
        }
    });
}

impl Workspace {
    /// Opens the windows of the other players.
    pub(crate) fn invite(&mut self) -> Result<(), String> {
        self.company.close();
        if self.company.players < 2 {
            return Ok(());
        }
        let program = export::player_here()?;
        let scene = self.document.to_scene(None).to_ron();
        let scene = scene.map_err(|error| error.to_string())?;
        self.project.write(SCENE, &scene)?;
        for player in 2..=self.company.players {
            let mut command = Command::new(&program);
            command
                .arg(self.project.path(""))
                .args(["--player", &player.to_string(), &self.scene_name])
                .arg(self.project.path(SCENE))
                // It ends when this closes.
                .stdin(Stdio::piped())
                .stderr(Stdio::piped())
                .stdout(Stdio::null());
            if let Some(trouble) = self.company.trouble() {
                command.env(real_runtime::TROUBLE, trouble.to_string());
            }
            let window = command.spawn();
            let mut window =
                window.map_err(|error| format!("{} does not start: {error}", program.display()))?;
            listen(&mut window, player);
            self.company.windows.push(window);
        }
        Ok(())
    }

    /// The button next to Play, and its menu.
    pub(crate) fn company_button(&mut self, ui: &mut Ui) {
        let running = self.play.is_some();
        let players = self.company.players;
        let count = players.to_string();
        let words = if players > 1 { &*count } else { "" };
        let button = Tool::new(icons::USERS, "Play with several players on this computer")
            .large()
            .text(words)
            .color(if players > 1 { CYAN } else { TEXT });
        let spots = &mut self.spots;
        let company = &mut self.company;
        let response = button.arrow().show(ui);
        let menu = egui::Popup::menu(&response);
        let menu = menu.close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
        menu.show(|ui| {
            ui.set_min_width(312.0);
            ui.label(RichText::new("Players").font(medium(BODY)));
            ui.horizontal(|ui| {
                for players in 1..=MOST_PLAYERS {
                    let count = players.to_string();
                    let hint = match players {
                        1 => "Only the game in the editor".into(),
                        _ => format!("{} more windows play the same scene", players - 1)
                            .replace("1 more windows play", "1 more window plays"),
                    };
                    let one = Tool::new("", &hint).text(&count).wide(46.0).raised();
                    let one = one.on(company.players == players).show(ui);
                    spots.push((format!("players {players}"), one.rect));
                    if one.clicked() {
                        company.players = players;
                    }
                }
            });
            ui.add_space(6.0);
            ui.label(RichText::new("Network between them").font(medium(BODY)));
            egui::Grid::new("networks")
                .spacing([6.0, 6.0])
                .show(ui, |ui| {
                    for (index, network) in NETWORKS.iter().enumerate() {
                        let one = Tool::new(network.icon, network.about).text(network.name);
                        let one = one.wide(150.0).raised().on(company.has(network)).show(ui);
                        spots.push((format!("network {}", network.name), one.rect));
                        if one.clicked() {
                            company.choose(network);
                        }
                        if index % 2 == 1 {
                            ui.end_row();
                        }
                    }
                });
            let own = format!(
                "{} ms each way, {}% gets lost",
                (company.delay * 1000.0).round(),
                (company.loss * 100.0).round()
            );
            let chosen = NETWORKS.iter().find(|network| company.has(network));
            let about = chosen.map_or(&*own, |network| network.about);
            ui.label(RichText::new(format!("{about}.")).size(12.0).color(WEAK));
            if running {
                let words = "Counts from the next time you press Play.";
                ui.label(RichText::new(words).size(12.0).color(WARN));
            }
        });
        self.spots.push(("company".into(), response.rect));
    }
}
