use real_engine::prelude::*;

use super::{links, Call, Events, Property};
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
use crate::tests::has_dotnet;
use crate::tests::{add, app, notes};
use crate::{offer, ScriptEvent, ScriptEvents, Scripts};

const LUA: &str = "local A = {
    speed = 5, -- meters per second
    -- Who it runs after. <b>Nobody</b> if empty.
    target = object(),
    home = object('Home'),

    --- What happens when it is there.
    arrived = event(),
    plain = 1,
}
function A:start()
    note(self.target and self.target.name or 'nobody')
    note(self.home and self.home.name or 'no home')
    self.arrived:fire('given')
end
function A:open_door(what) note('door ' .. tostring(what)) end
function A:_hidden() end
return A";

const JS: &str = "export default class B extends Script {
  /** How fast it is,
   * in meters per second. */
  speed = 5;
  target = object(); // Who it runs after.
  home = object('Home');
  // What happens when it is there.
  arrived = event();
  start() {
    note(this.target ? this.target.name : 'nobody');
    note(this.home ? this.home.name : 'no home');
    this.arrived.fire('given');
  }
  openDoor(what) { note('door ' + what); }
}";

const CSHARP: &str = "public class C : Script {
    /// <summary>How fast it is, see <see cref=\"target\"/>.</summary>
    [Obsolete]
    public float speed = 5;
    public Entity target; // Who it runs after.
    // What happens when it is there.
    public Event arrived;
    public override void Start() {
        Call(\"note\", target?.Name ?? \"nobody\");
        arrived.Fire(\"given\");
    }
    public void OpenDoor(string what) => Call(\"note\", \"door \" + what);
}";

const NODES: &str = r#"(
    variables: [
        (name: "speed", kind: Number, usual: Some(Number(5.0)), shown: true, about: "How fast it is"),
        (name: "target", kind: Object, shown: true),
        (name: "arrived", kind: Event, shown: true),
    ],
    functions: [(name: "open door", takes: [("what", Text)])],
    nodes: {
        1: (kind: "on start", next: {"then": 2}),
        2: (kind: "note", with: {"text": From(3, "result")}, next: {"then": 4}),
        3: (kind: "object.name", with: {"object": From(6, "value")}),
        4: (kind: "fire", of: "arrived", with: {"value": Text("given")}),
        6: (kind: "get", of: "target"),
        7: (kind: "function", of: "open door", next: {"then": 8}),
        8: (kind: "note", with: {"text": From(7, "what")}),
    },
)"#;

fn call(object: &str, function: &str, value: Option<Property>) -> Call {
    Call {
        object: object.into(),
        function: function.into(),
        value: value.map(Box::new),
    }
}

fn give(app: &mut App, entity: Entity, values: &[(&str, Property)]) {
    let mut scripts = app.world.get_mut::<Scripts>(entity).unwrap();
    for (name, value) in values {
        scripts.0[0].values.insert((*name).into(), value.clone());
    }
}

fn abouts(app: &mut App, file: &str) -> Vec<(String, String)> {
    let fields = offer(&mut app.world, file).unwrap().fields;
    fields
        .into_iter()
        .map(|one| (one.name, one.about))
        .collect()
}

fn pairs(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
    let pairs = pairs.iter();
    pairs.map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn comments_at_fields_are_their_tooltips() {
    let mut app = app(&[("a.lua", LUA), ("b.js", JS), ("d.nodes.ron", NODES)]);
    let wanted = [
        ("speed", "meters per second"),
        ("target", "Who it runs after. Nobody if empty."),
        ("home", ""),
        ("arrived", "What happens when it is there."),
        ("plain", ""),
    ];
    assert_eq!(abouts(&mut app, "a.lua"), pairs(&wanted));
    let wanted = [
        ("speed", "How fast it is, in meters per second."),
        ("target", "Who it runs after."),
        ("home", ""),
        ("arrived", "What happens when it is there."),
    ];
    assert_eq!(abouts(&mut app, "b.js"), pairs(&wanted));
    let wanted = [("speed", "How fast it is"), ("target", ""), ("arrived", "")];
    assert_eq!(abouts(&mut app, "d.nodes.ron"), pairs(&wanted));

    let lua = offer(&mut app.world, "a.lua").unwrap();
    assert_eq!(lua.functions, ["open_door"]);
    assert_eq!(lua.fields[1].usual, Property::Object(String::new()));
    assert_eq!(lua.fields[2].usual, Property::Object("Home".into()));
    assert_eq!(lua.fields[3].usual, Property::Event(vec![]));
    let functions = offer(&mut app.world, "b.js").unwrap().functions;
    assert_eq!(functions, ["openDoor"]);
    let functions = offer(&mut app.world, "d.nodes.ron").unwrap().functions;
    assert_eq!(functions, ["open door"]);
}

/// Everything that one script shows and calls, with values from the inspector
/// and without.
fn play(app: &mut App, file: &str, has_home: bool) {
    app.world.spawn((Name::new("Home"), Transform::default()));
    let door = add(app, "Door", "a.lua");
    app.tick(0.1);
    notes(app);

    let alone = add(app, "Alone", file);
    app.tick(0.1);
    let mut wanted = vec!["nobody"];
    if has_home {
        wanted.push("Home");
    }
    if file.ends_with(".ron") {
        // A node without an object has no name to tell.
        wanted.clear();
    }
    assert_eq!(notes(app), wanted, "{file}");
    app.world.despawn(alone);

    let chooser = add(app, "Chooser", file);
    let calls = vec![
        call("Door", "open_door", None),
        call("Door", "open_door", Some(Property::Number(3.0))),
        call(
            "Door",
            "object.position",
            Some(Property::Vector(Vec3::splat(7.0))),
        ),
        call("", "open_door", Some(Property::Text("own".into()))),
        call("Nowhere", "open_door", None),
    ];
    give(
        app,
        chooser,
        &[
            ("target", Property::Object("Door".into())),
            ("home", Property::Object(String::new())),
            ("arrived", Property::Event(calls)),
        ],
    );
    app.tick(0.1);
    app.tick(0.1);
    let mut found = notes(app);
    found.sort();
    let own = match file.ends_with(".ron") {
        true => "own",
        false => "door own",
    };
    let three = ["door 3", "door 3.0"].map(String::from);
    assert!(
        found.iter().any(|note| three.contains(note)),
        "{file}: {found:?}"
    );
    found.retain(|note| !three.contains(note));
    let mut wanted = vec!["Door", "door given", own];
    if has_home {
        wanted.push("no home");
    }
    wanted.sort();
    assert_eq!(found, wanted, "{file}");
    assert_eq!(crate::tests::x(app, door), 7.0, "{file}");
}

#[test]
fn lua_gets_objects_and_fires_events() {
    play(&mut app(&[("a.lua", LUA)]), "a.lua", true);
}

#[test]
fn javascript_gets_objects_and_fires_events() {
    play(&mut app(&[("a.lua", LUA), ("b.js", JS)]), "b.js", true);
}

#[test]
fn nodes_get_objects_and_fire_events() {
    let mut app = app(&[("a.lua", LUA), ("d.nodes.ron", NODES)]);
    play(&mut app, "d.nodes.ron", false);
}

#[test]
#[cfg(any(windows, target_os = "linux", target_os = "macos"))]
fn csharp_gets_objects_and_fires_events() {
    if !has_dotnet() {
        return;
    }
    let mut app = app(&[("a.lua", LUA), ("c.cs", CSHARP)]);
    play(&mut app, "c.cs", false);
    let wanted = [
        ("speed", "How fast it is, see target."),
        ("target", "Who it runs after."),
        ("arrived", "What happens when it is there."),
    ];
    assert_eq!(abouts(&mut app, "c.cs"), pairs(&wanted));
    let functions = offer(&mut app.world, "c.cs").unwrap().functions;
    assert_eq!(functions, ["OpenDoor"]);
}

#[test]
fn nodes_keep_tooltips_and_events_as_markdown() {
    use crate::nodes::{from_markdown, to_markdown, to_text, Catalogue, Graph, TextLanguage};
    let app = app(&[]);
    let catalogue = Catalogue::new(app.world.resource::<crate::ScriptApi>());
    let graph = Graph::read(NODES).unwrap();
    let text = to_markdown(&graph, &catalogue, "Bell", &[]);
    assert!(
        text.contains("speed: number = 5, shown: \"How fast it is\""),
        "{text}"
    );
    let made = from_markdown(&text, &catalogue).unwrap();
    let again = to_markdown(&made.graph, &catalogue, "Bell", &made.sections);
    assert_eq!(text, again);
    let lua = to_text(&graph, &catalogue, "Bell", TextLanguage::Lua);
    for line in [
        "-- How fast it is",
        "target = object()",
        "arrived:fire(\"given\")",
    ] {
        assert!(lua.contains(line), "{line} is not in {lua}");
    }
}

#[test]
fn links_find_the_nearest_object_and_lead_back() {
    let mut app = app(&[]);
    let world = &mut app.world;
    let mut make = |name: &str, parent: Option<Entity>| {
        let new = world.spawn(Name::new(name.to_string())).id();
        if let Some(parent) = parent {
            world.entity_mut(new).insert(ChildOf(parent));
        }
        new
    };
    let house = make("House", None);
    let door = make("Door", Some(house));
    let bell = make("Bell", Some(house));
    let other = make("House", None);
    let other_door = make("Door", Some(other));
    let other_bell = make("Bell", Some(other));
    let shed = make("Shed/old", None);
    let wall = make("Wall", Some(shed));
    let last = make("Wall", Some(shed));
    let cases = [
        (bell, "Door", Some(door)),
        (other_bell, "Door", Some(other_door)),
        (house, "Door", Some(door)),
        (bell, "House/Door", Some(door)),
        (bell, "House#2", Some(other)),
        (bell, "Shed/old/Wall", Some(wall)),
        (bell, "Wall#2", Some(last)),
        (bell, "Shed", None),
        (bell, "Wall#0", None),
        (bell, "", None),
    ];
    for (owner, link, wanted) in cases {
        assert_eq!(links::in_world(world, owner, link), wanted, "{link}");
    }
}

#[test]
fn objects_react_without_a_script() {
    let mut app = app(&[("a.lua", LUA)]);
    let door = add(&mut app, "Door", "a.lua");
    let calls = vec![
        call("Door", "open_door", Some(Property::Text("now".into()))),
        call(
            "Door",
            "object.name",
            Some(Property::Text("Open door".into())),
        ),
    ];
    let events = Events([("on_click".to_string(), calls)].into());
    let button = app.world.spawn((Name::new("Button"), events)).id();
    app.tick(0.1);
    notes(&mut app);
    for name in ["on_click", "on_touch"] {
        let mut events = app.world.resource_mut::<ScriptEvents>();
        events.0.push(ScriptEvent {
            target: button,
            name,
            arguments: vec![button.into()],
        });
    }
    app.tick(0.1);
    assert_eq!(notes(&mut app), ["door now"]);
    assert_eq!(app.world.get::<Name>(door).unwrap().as_str(), "Open door");
}
