//! Writes the models and sounds of the Melt Gun, an entry of the asset library:
//!
//! `cargo run -p real_props --example melt_gun`
//!
//! Then `python games/tools/library/build.py` puts them into the entry, and
//! `python games/tools/meltdown/build.py` into the game that shows it.

mod gun;
mod sounds;

use std::path::Path;

use real_engine::model::write_meshes;

fn main() -> Result<(), String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../games/tools/library/melt_gun");
    let write = |name: String, bytes: Vec<u8>| {
        println!("{name}: {} KB", bytes.len() / 1000);
        std::fs::write(folder.join(name), bytes).map_err(|error| error.to_string())
    };
    for kind in gun::Kind::ALL {
        let model = write_meshes(&[("gun".into(), &gun::gun(kind), None)])?;
        write(format!("{}.glb", kind.name()), model)?;
    }
    let beam = write_meshes(&[("beam".into(), &gun::beam(), None)])?;
    write("beam.glb".into(), beam)?;
    for (name, samples) in sounds::all() {
        write(format!("{name}.wav"), sounds::wav(&samples))?;
    }
    Ok(())
}
