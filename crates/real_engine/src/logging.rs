/// Shows log messages in the terminal, or in a browser's console. Does nothing
/// if the program already set up its own log.
pub fn show_log() {
    #[cfg(target_arch = "wasm32")]
    console_log::init_with_level(log::Level::Info).ok();
    #[cfg(not(target_arch = "wasm32"))]
    show(&Terminal { only_own: false });
}

/// The same without what graphics drivers and other libraries have to say, for
/// a program whose messages stand in the console of the editor.
#[cfg(not(target_arch = "wasm32"))]
pub fn show_own_log() {
    show(&Terminal { only_own: true });
}

#[cfg(not(target_arch = "wasm32"))]
fn show(terminal: &'static Terminal) {
    if log::set_logger(terminal).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
}

#[cfg(not(target_arch = "wasm32"))]
struct Terminal {
    only_own: bool,
}

#[cfg(not(target_arch = "wasm32"))]
impl log::Log for Terminal {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        // These report every detail of their work.
        let chatty = ["wgpu", "naga", "winit", "gilrs", "symphonia"];
        let target = metadata.target();
        if self.only_own && !target.starts_with("real_") {
            return false;
        }
        let is_chatty = chatty.iter().any(|name| target.starts_with(name));
        metadata.level()
            <= if is_chatty {
                log::Level::Warn
            } else {
                log::Level::Info
            }
    }

    fn log(&self, record: &log::Record) {
        use std::io::Write;
        if self.enabled(record.metadata()) {
            // Whoever started this may not listen any more, which `eprintln` takes badly.
            writeln!(std::io::stderr(), "{}: {}", record.level(), record.args()).ok();
        }
    }

    fn flush(&self) {}
}
