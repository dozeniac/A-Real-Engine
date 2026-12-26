//! Links from the website that open the editor, such as
//! `arealengine://library/locked-door`.
//!
//! The installer tells Windows that the editor opens them. A link only shows
//! something: any page can have one, so nothing is changed by it.

use real_engine::app::App;
use real_mcp::Door;
use serde_json::json;

use crate::editor::Editor;
use crate::library::is_id;

const SCHEME: &str = "arealengine:";
/// What an editor that is open already is asked to do. Not a tool of the assistant.
pub const CALL: &str = "editor_link";

/// The entry of the library that a link leads to.
fn entry_of(link: &str) -> Option<String> {
    let start = link.get(..SCHEME.len())?;
    if !start.eq_ignore_ascii_case(SCHEME) {
        return None;
    }
    let path = link[SCHEME.len()..].trim_matches('/').to_ascii_lowercase();
    let id = path.strip_prefix("library/")?;
    is_id(id).then(|| id.to_string())
}

/// Shows what a link leads to in the editor that is open, or else in a new one.
pub fn open(setup: fn(&mut App), link: &str) -> Result<(), String> {
    match hand_over(link) {
        true => Ok(()),
        false => crate::open(setup, None, Some(link)),
    }
}

/// Whether an open editor took the link. One with a project comes first.
fn hand_over(link: &str) -> bool {
    let mut doors = Door::all();
    doors.sort_by_key(|door| door.project.is_none());
    doors.iter().any(|door| {
        let_to_front(door.process);
        let answer = door.call(CALL, &json!({ "link": link }));
        // An older editor does not know links.
        answer.is_ok_and(|answer| answer["isError"] == false)
    })
}

/// Only the program that was started last may bring a window to the front. It
/// can pass that on.
fn let_to_front(process: u32) {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        extern "system" {
            fn AllowSetForegroundWindow(process: u32) -> i32;
        }
        // SAFETY: takes a number only. If it fails, the window blinks in the task bar.
        unsafe { AllowSetForegroundWindow(process) };
    }
    #[cfg(not(windows))]
    let _ = process;
}

impl Editor {
    /// Shows what a link leads to, or keeps it until a project is open.
    pub fn follow(&mut self, link: &str) {
        let Some(id) = entry_of(link) else {
            let problem = "This link leads to nothing that the editor knows. A newer version may.";
            match &mut self.workspace {
                Some(workspace) => workspace.say(problem),
                None => self.hub.problem = Some(problem.into()),
            }
            return;
        };
        match &mut self.workspace {
            Some(workspace) => workspace.show_entry(&id),
            None => self.hub.keep_entry(id),
        }
    }

    /// An entry that waited for a project is shown in the one that opened.
    pub fn show_kept_entry(&mut self) {
        if let (Some(workspace), Some(id)) = (&mut self.workspace, self.hub.kept_entry.take()) {
            workspace.show_entry(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::entry_of;

    #[test]
    fn links_lead_to_entries_and_nowhere_else() {
        for link in [
            "arealengine://library/locked-door",
            "ArealEngine://Library/locked-door/",
            "arealengine:library/locked-door",
        ] {
            assert_eq!(entry_of(link).as_deref(), Some("locked-door"), "{link}");
        }
        for link in [
            "",
            "ä",
            "arealengine:",
            "arealengine://library/",
            "arealengine://library/../../secret",
            "arealengine://library/a b",
            "arealengine://project/door",
            "https://library/door",
        ] {
            assert_eq!(entry_of(link), None, "{link}");
        }
    }
}
