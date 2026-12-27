//! What computers tell each other about the objects of a game.

use std::collections::BTreeMap;

use real_engine::prelude::*;
use real_net::PlayerId;
use real_script::Data;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// How deep lists in lists may go.
const DEEPEST: usize = 12;
/// Letters of a name.
const LONGEST_NAME: usize = 100;
/// Bytes of one message with places. More would be cut into several packets,
/// and all of them be lost with one.
const PACKET: usize = 1100;

/// What everything that has a counterpart on the other computers is called there.
pub(super) type Id = u32;

/// Something that happened.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Word {
    /// The host shows this scene. The number differs each time.
    Scene {
        name: String,
        number: u8,
    },
    /// A guest shows it too, and wants to know what is in it.
    Ready(u8),
    /// The objects of the scene that are still there.
    Rest(Vec<Id>),
    Spawn {
        id: Id,
        prefab: String,
        name: Option<String>,
        place: Place,
    },
    Gone(Id),
    Owner {
        id: Id,
        player: PlayerId,
    },
    Active {
        id: Id,
        on: bool,
    },
    Play {
        id: Id,
        clip: String,
        looping: bool,
        speed: f32,
    },
    /// A value that everybody knows.
    Share {
        id: Id,
        name: String,
        value: Value,
    },
    /// A message from a script to the same object.
    Tell {
        id: Id,
        name: String,
        value: Value,
    },
}

impl Word {
    pub(super) fn to_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).unwrap_or_default()
    }

    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        let word: Self = serde_json::from_slice(bytes).ok()?;
        let is_fine = match &word {
            Self::Spawn { place, .. } => place.is_fine(),
            Self::Share { name, .. } | Self::Tell { name, .. } => name.len() <= LONGEST_NAME,
            Self::Play { speed, .. } => speed.is_finite(),
            _ => true,
        };
        is_fine.then_some(word)
    }
}

/// Where an object is, inside of its parent.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) struct Place {
    pub at: Vec3,
    pub turn: Quat,
    pub scale: Vec3,
}

impl Place {
    pub(super) fn of(transform: &Transform) -> Self {
        Self {
            at: transform.translation,
            turn: transform.rotation,
            scale: transform.scale,
        }
    }

    fn is_fine(&self) -> bool {
        self.at.is_finite() && self.scale.is_finite() && self.turn.is_normalized()
    }

    /// Whether the difference could be seen.
    pub(super) fn is_like(&self, other: &Self) -> bool {
        self.at.distance_squared(other.at) < 1e-6
            && self.scale.distance_squared(other.scale) < 1e-6
            && self.turn.dot(other.turn).abs() > 0.999_999
    }

    pub(super) fn between(&self, next: &Self, part: f32) -> Self {
        Self {
            at: self.at.lerp(next.at, part),
            turn: self.turn.slerp(next.turn, part),
            scale: self.scale.lerp(next.scale, part),
        }
    }
}

/// The first byte of what goes over the quick channel.
const PLACES: u8 = 1;
const TELL: u8 = 2;

/// Where many objects were at one moment, in seconds of the sender.
pub(super) struct Places {
    pub scene: u8,
    pub time: f64,
    pub places: Vec<(Id, Place)>,
}

pub(super) enum Quick {
    Places(Places),
    Word(Word),
}

pub(super) fn quick_word(word: &Word) -> Vec<u8> {
    let mut bytes = vec![TELL];
    bytes.extend(word.to_bytes());
    bytes
}

fn small(number: f32) -> [u8; 2] {
    ((number.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16).to_le_bytes()
}

impl Places {
    /// As few messages as they fit in.
    pub(super) fn to_messages(&self) -> Vec<Vec<u8>> {
        let mut messages: Vec<Vec<u8>> = Vec::new();
        for (id, place) in &self.places {
            if messages.last().is_none_or(|message| message.len() > PACKET) {
                let mut head = vec![PLACES, self.scene];
                head.extend(self.time.to_le_bytes());
                messages.push(head);
            }
            let Some(message) = messages.last_mut() else {
                continue;
            };
            let has_scale = place.scale != Vec3::ONE;
            message.extend(id.to_le_bytes());
            message.push(has_scale.into());
            message.extend(
                place
                    .at
                    .to_array()
                    .iter()
                    .flat_map(|part| part.to_le_bytes()),
            );
            message.extend(place.turn.to_array().into_iter().flat_map(small));
            if has_scale {
                message.extend(
                    place
                        .scale
                        .to_array()
                        .iter()
                        .flat_map(|part| part.to_le_bytes()),
                );
            }
        }
        messages
    }
}

/// Reads bytes one after the other.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (taken, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*taken)
    }

    fn vector(&mut self) -> Option<Vec3> {
        let mut part = || self.take().map(f32::from_le_bytes);
        Some(Vec3::new(part()?, part()?, part()?))
    }

    fn turn(&mut self) -> Option<Quat> {
        let mut part = || self.take().map(|b| f32::from(i16::from_le_bytes(b)));
        let turn = Vec4::new(part()?, part()?, part()?, part()?).try_normalize()?;
        Some(Quat::from_vec4(turn))
    }
}

impl Quick {
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        let (kind, rest) = bytes.split_first()?;
        match *kind {
            PLACES => {
                let mut reader = Reader(rest);
                let [scene] = reader.take()?;
                let time = f64::from_le_bytes(reader.take()?);
                let mut places = Vec::new();
                while !reader.0.is_empty() {
                    let id = Id::from_le_bytes(reader.take()?);
                    let [has_scale] = reader.take()?;
                    let (at, turn) = (reader.vector()?, reader.turn()?);
                    let scale = if has_scale == 0 {
                        Vec3::ONE
                    } else {
                        reader.vector()?
                    };
                    let place = Place { at, turn, scale };
                    if place.is_fine() {
                        places.push((id, place));
                    }
                }
                time.is_finite().then_some(Self::Places(Places {
                    scene,
                    time,
                    places,
                }))
            }
            TELL => Word::read(rest).map(Self::Word),
            _ => None,
        }
    }
}

/// A value of a script as text. Objects are named by `id`, and become nothing
/// if the others do not have them.
pub(super) fn to_value(
    data: &Data,
    id: &impl Fn(Entity) -> Option<Id>,
    depth: usize,
) -> Result<Value, String> {
    if depth > DEEPEST {
        return Err("this value is too deep to be sent".into());
    }
    Ok(match data {
        Data::Nil => Value::Null,
        Data::Bool(value) => json!(value),
        Data::Number(value) if value.is_finite() => json!(value),
        Data::Number(_) => return Err("a number that is not finite cannot be sent".into()),
        Data::Text(value) => json!(value),
        Data::Vector(value) => json!({ "v": value.to_array() }),
        Data::Entity(entity) => match id(*entity) {
            Some(id) => json!({ "o": id }),
            None => return Err("only objects with Networked can be sent".into()),
        },
        Data::List(list) => {
            let list = list.iter().map(|one| to_value(one, id, depth + 1));
            Value::Array(list.collect::<Result<_, _>>()?)
        }
        Data::Map(map) => {
            let one = |(name, value): (&String, &Data)| {
                Ok::<_, String>((name.clone(), to_value(value, id, depth + 1)?))
            };
            json!({ "m": map.iter().map(one).collect::<Result<serde_json::Map<_, _>, _>>()? })
        }
    })
}

pub(super) fn to_data(value: &Value, object: &impl Fn(Id) -> Option<Entity>, depth: usize) -> Data {
    if depth > DEEPEST {
        return Data::Nil;
    }
    let inner = |value| to_data(value, object, depth + 1);
    match value {
        Value::Null => Data::Nil,
        Value::Bool(value) => Data::Bool(*value),
        Value::Number(value) => value.as_f64().map_or(Data::Nil, Data::Number),
        Value::String(value) => Data::Text(value.clone()),
        Value::Array(list) => Data::List(list.iter().map(inner).collect()),
        Value::Object(marked) => {
            if let Some(Value::Object(map)) = marked.get("m") {
                let map = map.iter().map(|(name, value)| (name.clone(), inner(value)));
                return Data::Map(map.collect::<BTreeMap<_, _>>());
            }
            if let Some(vector) = marked.get("v") {
                let parts = serde_json::from_value::<[f32; 3]>(vector.clone());
                let vector = parts
                    .ok()
                    .map(Vec3::from)
                    .filter(|vector| vector.is_finite());
                return vector.map_or(Data::Nil, Data::Vector);
            }
            let id = marked.get("o").and_then(Value::as_u64);
            let id = id.and_then(|id| Id::try_from(id).ok());
            id.and_then(object).map_or(Data::Nil, Data::Entity)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_and_values_arrive_as_they_were_and_nonsense_does_not() {
        let place = Place {
            at: Vec3::new(1.5, -2.0, 1e4),
            turn: Quat::from_rotation_y(1.0),
            scale: Vec3::splat(2.0),
        };
        let places = (0..100).map(|id| (id, place)).collect();
        let messages = Places {
            scene: 3,
            time: 12.5,
            places,
        }
        .to_messages();
        assert!(messages.len() > 1);
        let mut found = 0;
        for message in &messages {
            let Some(Quick::Places(read)) = Quick::read(message) else {
                panic!()
            };
            assert_eq!((read.scene, read.time), (3, 12.5));
            assert!(read.places.iter().all(|(_, other)| other.is_like(&place)));
            found += read.places.len();
        }
        assert_eq!(found, 100);
        // Cut off or damaged, nothing breaks.
        for length in 0..messages[0].len() {
            Quick::read(&messages[0][..length]);
        }
        let mut broken = messages[0].clone();
        broken[15..].fill(0xff);
        let Some(Quick::Places(read)) = Quick::read(&broken) else {
            return;
        };
        assert!(read.places.is_empty());
    }

    #[test]
    fn values_of_scripts_travel() {
        let object = Entity::from_raw_u32(7).unwrap();
        let data = Data::Map(BTreeMap::from([
            (
                "list".into(),
                Data::List(vec![Data::Nil, 2.5.into(), true.into()]),
            ),
            ("place".into(), Vec3::new(1.0, 2.0, 3.0).into()),
            ("who".into(), object.into()),
            ("v".into(), "not a vector".into()),
        ]));
        let value = to_value(&data, &|entity| (entity == object).then_some(70), 0).unwrap();
        assert_eq!(to_data(&value, &|id| (id == 70).then_some(object), 0), data);
        assert!(to_value(&data, &|_| None, 0).is_err());
        let mut deep = Data::Nil;
        for _ in 0..50 {
            deep = Data::List(vec![deep]);
        }
        assert!(to_value(&deep, &|_| None, 0).is_err());
    }
}
