//! What was made from the same numbers before, for many games in one program.
//!
//! Each game keeps what it built from code in stores of its own, which is enough
//! for one game. Tests open hundreds of them, and would build the same walls and
//! trees again for each.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

static IS_ON: AtomicBool = AtomicBool::new(false);

/// From now on all games in this program share what is built from code. It is never
/// given back, so this is for tests and not for games.
pub fn remember_between_games() {
    IS_ON.store(true, Ordering::Relaxed);
}

type Slot<V> = Arc<OnceLock<V>>;

/// Results that depend on nothing but their key.
pub struct Remembered<K, V>(Mutex<Vec<(K, Slot<V>)>>);

impl<K: PartialEq, V: Clone> Remembered<K, V> {
    pub const fn new() -> Self {
        Self(Mutex::new(Vec::new()))
    }

    /// The result for `key`. Without [`remember_between_games`] it is always made anew.
    pub fn get(&self, key: K, make: impl FnOnce() -> V) -> V {
        if !IS_ON.load(Ordering::Relaxed) {
            return make();
        }
        self.shared(key, make)
    }

    fn shared(&self, key: K, make: impl FnOnce() -> V) -> V {
        let slot = {
            let mut known = self.0.lock().unwrap_or_else(|broken| broken.into_inner());
            let found = known.iter().find(|(own, _)| *own == key);
            found.map(|(_, slot)| slot.clone()).unwrap_or_else(|| {
                let slot = Slot::default();
                known.push((key, slot.clone()));
                slot
            })
        };
        // Others can ask for other keys meanwhile, and those who want the same one wait.
        slot.get_or_init(make).clone()
    }
}

impl<K: PartialEq, V: Clone> Default for Remembered<K, V> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_is_made_once_and_others_on_their_own() {
        static SQUARES: Remembered<u32, u32> = Remembered::new();
        let made = AtomicBool::new(false);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let square = SQUARES.shared(3, || {
                        assert!(!made.swap(true, Ordering::Relaxed), "made twice");
                        9
                    });
                    assert_eq!(square, 9);
                });
            }
        });
        assert_eq!(SQUARES.shared(4, || 16), 16);
    }
}
