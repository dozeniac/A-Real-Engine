//! The server where players find each other. The games themselves do not go
//! through it, and it keeps nothing.

use std::net::SocketAddr;
use std::process::ExitCode;

use real_net::lobby::{Lobby, LobbySettings, USUAL_PORT};

const HELP: &str = "\
Players of a game find each other here with a code. The game itself goes
directly from player to player, and nothing is kept.

real_lobby [options]

  --address 0.0.0.0:7780   where it listens
  --stun stun:HOST:PORT    a server that tells players their address outside,
                           needed for players in different homes. Can be repeated
  --game NAME              only for this game. Can be repeated
  --behind-proxy           believe X-Forwarded-For. Only behind your own proxy
";

fn settings(mut words: impl Iterator<Item = String>) -> Result<LobbySettings, String> {
    let usual = SocketAddr::from(([0, 0, 0, 0], USUAL_PORT));
    let mut settings = LobbySettings::new(usual);
    while let Some(word) = words.next() {
        let mut value = || words.next().ok_or(format!("{word} needs a value"));
        match word.as_str() {
            "--address" => {
                let text = value()?;
                settings.address = text.parse().map_err(|_| format!("{text} is no address"))?;
            }
            "--stun" => settings.servers.push(value()?),
            "--game" => settings.games.push(value()?),
            "--behind-proxy" => settings.behind_proxy = true,
            _ => return Err(format!("{word} is unknown")),
        }
    }
    Ok(settings)
}

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().skip(1).collect();
    if words.iter().any(|word| word == "--help" || word == "-h") {
        print!("{HELP}");
        return ExitCode::SUCCESS;
    }
    let started = settings(words.into_iter())
        .and_then(|settings| Lobby::start(settings).map_err(|problem| problem.to_string()));
    match started {
        Ok(lobby) => {
            println!("Listening on {}", lobby.address());
            lobby.wait();
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}\n\n{HELP}");
            ExitCode::FAILURE
        }
    }
}
