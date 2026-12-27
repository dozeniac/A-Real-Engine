//! Pictures of bounced light and of the camera's settings in the editor.

use std::path::Path;

use real_engine::prelude::Vec3;

use super::{copy_folder, find_by_name, Robot};

/// Opens a copy of `project`, which is changed by finding out its light.
pub fn tour(robot: &mut Robot, folder: &Path, project: &str) -> Result<(), String> {
    let project = match project {
        "" => Path::new("games/quiet_room"),
        given => Path::new(given),
    };
    let copy = folder.join(format!("project-{}-light", std::process::id()));
    copy_folder(project, &copy).map_err(|error| error.to_string())?;
    robot.size = (1920, 1080);
    robot.editor.open(&copy);
    robot.wait(40);
    robot.save_picture(&folder.join("1-scene.png"))?;
    if robot.workspace().is_changed() {
        return Err("the scene changed although nobody did anything".into());
    }
    // From inside, as walls hide the room from everywhere else.
    robot.workspace().camera.turn_to(0.85, -0.15);
    robot
        .workspace()
        .camera
        .look_at(Vec3::new(0.6, 1.1, 0.3), 0.8);
    let light = find_by_name(&robot.workspace().document, "Bounced light");
    let light = light.ok_or("the scene has no object `Bounced light`")?;
    robot.workspace().select(light, false);
    robot.wait(5);
    let button = robot.spot("find out light")?;
    robot.save_picture(&folder.join("2-button.png"))?;
    robot.click(button);
    robot.until(|workspace| {
        workspace
            .baking
            .as_ref()
            .is_none_or(|work| work.done() > 0.2)
    })?;
    robot.save_picture(&folder.join("3-progress.png"))?;
    // Longer than the robot is patient.
    while robot.until(|workspace| workspace.baking.is_none()).is_err() {}
    robot.wait(10);
    robot.save_picture(&folder.join("4-done.png"))?;
    std::fs::remove_dir_all(&copy).ok();
    Ok(())
}
