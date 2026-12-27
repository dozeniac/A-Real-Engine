use real_scene::RawValue;

use super::follow;
use crate::document::{Document, Id, Node};

fn add(document: &mut Document, name: &str, parent: Option<Id>, scripts: &str) -> Id {
    let mut node = Node {
        name: name.into(),
        parent,
        ..Node::default()
    };
    if !scripts.is_empty() {
        let text = RawValue::from_boxed_ron(scripts.into()).unwrap();
        node.components.insert("Scripts".into(), text);
    }
    document.add(node)
}

fn text_of(document: &Document, id: Id) -> String {
    let node = document.get(id).unwrap();
    node.components["Scripts"].get_ron().to_string()
}

#[test]
fn fields_follow_objects_that_change() {
    let mut before = Document::default();
    let house = add(&mut before, "House", None, "");
    let door = add(&mut before, "Door", Some(house), "");
    let scripts = "[(file:\"a.lua\",values:{\"goal\":Object(\"Door\"),\
                   \"opened\":Event([(object:\"Door\",function:\"open\")])})]";
    let bell = add(&mut before, "Bell", None, scripts);

    let mut after = before.clone();
    after.edit(door, |node| node.name = "Gate".into());
    follow(&before, &mut after);
    let text = text_of(&after, bell);
    assert_eq!(text.matches("\"Gate\"").count(), 2, "{text}");
    assert!(!text.contains("Door"), "{text}");

    // A second one of the same name that is nearer must not take its place.
    let mut nearer = before.clone();
    add(&mut nearer, "Door", Some(bell), "");
    follow(&before, &mut nearer);
    let text = text_of(&nearer, bell);
    assert_eq!(text.matches("\"House/Door\"").count(), 2, "{text}");

    // Nothing to follow: it stays, and shows that it is missing.
    let mut without = before.clone();
    without.remove(&[door]);
    follow(&before, &mut without);
    assert_eq!(text_of(&without, bell), scripts);
}
