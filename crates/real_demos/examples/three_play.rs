//! Plays a project whose script is a page for three.js, without a window: presses
//! keys, moves the mouse and takes pictures at the given times.
//!
//! `cargo run --release -p real_demos --example three_play -- <project folder> <picture folder> "<what to do>" [size]`
//!
//! What to do is a list of `second:action`, in the order of time. The clock only
//! begins when the page draws its first picture, because some load for long:
//! `1:+KeyW 2:-KeyW 2:+Left 2.5:-Left 3:look=200,-20 3.5:shot=after 4:end`.
//! `look` moves the mouse by so many pixels, a bit in each picture until the next
//! action. `shot` saves a picture under that name.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    // As much as the editor and the player have, because pages call deeply.
    const STACK: usize = 16 << 20;
    let run = std::thread::Builder::new().stack_size(STACK);
    let done = run.spawn(native::run).expect("no thread").join();
    if done.is_err() {
        std::process::exit(1);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::path::Path;
    use std::time::Instant;

    use real_engine::prelude::*;
    use real_engine::render::Renderer;

    const STEP: f32 = 1.0 / 60.0;
    /// Pictures while a page loads are only drawn now and then.
    const LOADING_STEPS: u32 = 600;

    enum Action {
        Key(KeyCode, bool),
        Mouse(MouseButton, bool),
        Look(Vec2),
        Shot(String),
        End,
    }

    fn key(name: &str) -> Option<KeyCode> {
        Some(match name {
            "KeyW" => KeyCode::KeyW,
            "KeyA" => KeyCode::KeyA,
            "KeyS" => KeyCode::KeyS,
            "KeyD" => KeyCode::KeyD,
            "KeyR" => KeyCode::KeyR,
            "KeyV" => KeyCode::KeyV,
            "KeyF" => KeyCode::KeyF,
            "KeyG" => KeyCode::KeyG,
            "KeyC" => KeyCode::KeyC,
            "KeyX" => KeyCode::KeyX,
            "KeyH" => KeyCode::KeyH,
            "KeyP" => KeyCode::KeyP,
            "Space" => KeyCode::Space,
            "Enter" => KeyCode::Enter,
            "ShiftLeft" => KeyCode::ShiftLeft,
            _ => return None,
        })
    }

    fn action(text: &str) -> Option<Action> {
        if text == "end" {
            return Some(Action::End);
        }
        if let Some(name) = text.strip_prefix("shot=") {
            return Some(Action::Shot(name.into()));
        }
        if let Some((x, y)) = text.strip_prefix("look=").and_then(|by| by.split_once(',')) {
            return Some(Action::Look(Vec2::new(x.parse().ok()?, y.parse().ok()?)));
        }
        let (name, down) = match text.strip_prefix('+') {
            Some(name) => (name, true),
            None => (text.strip_prefix('-')?, false),
        };
        Some(match name {
            "Left" => Action::Mouse(MouseButton::Left, down),
            "Right" => Action::Mouse(MouseButton::Right, down),
            _ => Action::Key(key(name)?, down),
        })
    }

    fn actions(text: &str) -> Vec<(f32, Action)> {
        let one = |word: &str| {
            let (at, what) = word.split_once(':')?;
            Some((at.parse().ok()?, action(what)?))
        };
        let words = text.split_whitespace();
        words
            .map(|word| one(word).unwrap_or_else(|| panic!("what is {word:?}?")))
            .collect()
    }

    fn collect(folder: &Path, below: &str, files: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(folder).expect("no such folder").flatten() {
            let name = format!("{below}{}", entry.file_name().to_string_lossy());
            match entry.path().is_dir() {
                true => collect(&entry.path(), &format!("{name}/"), files),
                false => files.push((name, std::fs::read(entry.path()).unwrap_or_default())),
            }
        }
    }

    fn step(app: &mut App) {
        app.tick(STEP);
        // Nobody else holds the mouse for the page.
        let mut window = app.world.resource_mut::<WindowState>();
        window.cursor_held = window.cursor_locked;
    }

    fn shoot(app: &mut App, renderer: &mut Renderer, size: (u32, u32), path: &Path) {
        let mut shown = None;
        // What was drawn into textures shows up one picture later.
        for _ in 0..2 {
            shown = Some(renderer.capture(&mut app.world, size.0, size.1));
        }
        let shown = shown.unwrap().expect("could not draw the page");
        let kind = image::ColorType::Rgba8;
        image::save_buffer(path, &shown.rgba, shown.width, shown.height, kind)
            .expect("could not save the picture");
        println!("saved {}", path.display());
    }

    pub fn run() {
        real_engine::show_log();
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        let [project, pictures, plays, rest @ ..] = &arguments[..] else {
            panic!("this needs a project, a folder for pictures and what to do");
        };
        let size = rest.first().and_then(|size| size.split_once('x'));
        let size = size.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
        let size = size.unwrap_or((1280, 720));
        let plays = actions(plays);
        std::fs::create_dir_all(pictures).expect("could not make the folder");

        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        let mut files = Vec::new();
        collect(Path::new(project), "", &mut files);
        real_runtime::add_files(&mut app, files).expect("the files belong together");
        let mut renderer =
            pollster::block_on(Renderer::headless(false)).expect("no graphics card available");
        let mut window = app.world.resource_mut::<WindowState>();
        (window.width, window.height) = size;
        app.world.resource_mut::<Quality>().level = QualityLevel::High;

        let begin = Instant::now();
        let drawn = |app: &mut App| {
            let mut meshes = app.world.query::<&MeshRenderer>();
            meshes.iter(&app.world).next().is_some()
        };
        for at in 0..LOADING_STEPS {
            let one = Instant::now();
            step(&mut app);
            if one.elapsed().as_secs_f32() > 0.5 {
                println!("step {at} took {:.1} s", one.elapsed().as_secs_f32());
            }
            if drawn(&mut app) {
                break;
            }
        }
        println!("began after {:.1} s", begin.elapsed().as_secs_f32());

        let (mut time, mut took) = (0.0, Vec::new());
        let mut look = Vec2::ZERO;
        for (index, (at, action)) in plays.iter().enumerate() {
            while time < *at {
                app.world.resource_mut::<Input>().mouse_delta += look;
                let begin = Instant::now();
                step(&mut app);
                took.push(begin.elapsed().as_secs_f32() * 1e3);
                time += STEP;
            }
            look = Vec2::ZERO;
            let mut input = app.world.resource_mut::<Input>();
            match action {
                Action::Key(key, down) => input.set_key(*key, *down),
                Action::Mouse(button, down) => input.set_mouse(*button, *down),
                Action::Look(by) => {
                    let until = plays.get(index + 1).map_or(*at, |next| next.0);
                    look = *by / ((until - at) / STEP).max(1.0);
                }
                Action::Shot(name) => {
                    let path = Path::new(pictures).join(format!("{name}.png"));
                    shoot(&mut app, &mut renderer, size, &path);
                }
                Action::End => break,
            }
        }
        took.sort_by(f32::total_cmp);
        let one = |share: f32| took[((took.len() - 1) as f32 * share) as usize];
        if !took.is_empty() {
            println!(
                "{} steps, half of them within {:.1} ms, most within {:.1} ms, slowest {:.0} ms",
                took.len(),
                one(0.5),
                one(0.95),
                one(1.0)
            );
        }
    }
}
