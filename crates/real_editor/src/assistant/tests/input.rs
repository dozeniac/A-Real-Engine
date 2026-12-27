//! Keys of a game, changed by an assistant while it runs.

use super::*;

#[test]
fn an_assistant_changes_keys_and_sees_what_the_game_gets() {
    let (_folder, mut hands) = empty_project("input");
    let answer = hands.ok("input_get", json!({ "kinds": true }));
    assert!(
        answer.contains("usual actions") && answer.contains("dead zone(max=")
            || answer.contains("dead zone(min="),
        "{answer}"
    );
    let answer = hands.ok(
        "input_change",
        json!({ "changes": [
            { "map": "Vehicle", "enabled": false },
            { "action": "Vehicle/Steer", "kind": "Value", "value": "Number", "bindings": [
                { "control": "gamepad/left stick/x", "processors": ["dead zone(min=0.2)"] },
                { "composite": "axis", "parts": { "negative": "keyboard/a", "positive": "keyboard/d" } }
            ]},
            { "action": "Player/Jump", "add_bindings": ["keyboard/j"] }
        ]}),
    );
    assert!(
        answer.contains("game.input.ron") && !answer.contains("Mistake"),
        "{answer}"
    );
    let answer = hands.ok("input_get", json!({ "map": "Vehicle" }));
    assert!(answer.contains("\"groups\":[\"Gamepad\"]"), "{answer}");
    let wrong = json!({ "changes": [{ "action": "Player/Jump", "interactions": ["holds"] }] });
    let answer = hands.ok("input_change", wrong);
    assert!(
        answer.contains("Mistake: Player/Jump: `holds` is not one of"),
        "{answer}"
    );
    let problem = hands.run(
        "input_change",
        json!({ "changes": [{ "remove": "Player/Fly" }] }),
    );
    assert!(problem.unwrap_err().contains("no action"));

    hands.ok("game_start", json!({}));
    hands.ok("input_watch", json!({}));
    hands.ok("game_input", json!({ "keys": ["j"], "seconds": 0.2 }));
    let answer = hands.ok("input_watch", json!({ "action": "Jump" }));
    assert!(answer.contains("Player/Jump performed"), "{answer}");
}
