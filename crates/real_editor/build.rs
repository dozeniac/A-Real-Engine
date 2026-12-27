//! Puts the gem icon and the program's name into the Windows program file,
//! for Explorer, the Start menu and the taskbar, and lists the files of a preset.

use std::fmt::Write;
use std::path::Path;

/// The demo that the preset "Realistic room" is made of, and what it takes from there.
const ROOM: &str = "../../games/quiet_room";
const ROOM_FOLDERS: [&str; 4] = ["images", "light", "materials", "models"];

/// Writes a list of the files of the room, which the program then contains.
fn room() {
    let mut list = String::from("const FILES: &[(&str, &[u8])] = &[\n");
    for folder in ROOM_FOLDERS {
        let place = Path::new(ROOM).join(folder);
        println!("cargo:rerun-if-changed={}", place.display());
        let entries = std::fs::read_dir(&place).expect("the demo Quiet room");
        let mut files: Vec<_> = entries.map(|entry| entry.unwrap().path()).collect();
        files.sort();
        for file in files {
            let name = file.file_name().unwrap().to_string_lossy();
            let full = std::path::absolute(&file).unwrap();
            writeln!(
                list,
                "    ({:?}, include_bytes!({full:?})),",
                format!("{folder}/{name}")
            )
            .unwrap();
        }
    }
    let written = Path::new(&std::env::var("OUT_DIR").unwrap()).join("room.rs");
    std::fs::write(written, list + "];\n").unwrap();
}

fn main() {
    room();
    println!("cargo:rerun-if-changed=../../installer/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Drivers translate shaders on the thread that asks for them, and large ones
    // need more than the 1 MB that programs on Windows usually have.
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/STACK:16777216");
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../installer/icon.ico")
        .set("ProductName", "A Real Engine")
        .set("FileDescription", "A Real Engine")
        .set("LegalCopyright", "MIT license");
    if let Err(error) = resource.compile() {
        // The program works without its icon, for example where no resource
        // compiler is installed.
        println!("cargo:warning=no icon in the program file: {error}");
    }
}
