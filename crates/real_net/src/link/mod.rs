//! A direct connection between two players, with some channels in it.
//!
//! One side makes an offer, the other one answers. Both also find out under
//! which addresses they can be reached. Somebody else has to carry these texts
//! over, which are the same ones as in browsers: SDP and ICE candidates.

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(not(target_arch = "wasm32"))]
mod stun;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{own_addresses, Link};
#[cfg(target_arch = "wasm32")]
pub use web::Link;

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests;

use std::time::Duration;

/// The largest message that all browsers take.
pub const LARGEST_MESSAGE: usize = 64 << 10;
/// The largest one that can be sent, to those that take it.
pub const LARGEST_SENT: usize = 256 << 10;

/// How messages of a channel travel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelKind {
    pub label: String,
    /// They arrive in the order in which they were sent.
    pub ordered: bool,
    /// How often a lost one is sent again. `None` until it arrives.
    pub retries: Option<u16>,
}

impl ChannelKind {
    /// Everything arrives, in order.
    pub fn sure(label: &str) -> Self {
        Self {
            label: label.into(),
            ordered: true,
            retries: None,
        }
    }

    /// Lost messages stay lost, so that they never hold up newer ones.
    pub fn quick(label: &str) -> Self {
        Self {
            label: label.into(),
            ordered: false,
            retries: Some(0),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkEvent {
    /// For the other side, who gives it to [`Link::describe`]. An offer or an answer.
    Description { is_offer: bool, sdp: String },
    /// An address of this side, for [`Link::candidate`] of the other one.
    Candidate(String),
    /// Both sides reach each other.
    Connected,
    /// A channel can be used, by its label.
    Open(String),
    Message {
        channel: String,
        is_text: bool,
        data: Vec<u8>,
    },
    /// The other side is gone or was never reached. Nothing follows.
    Closed(String),
}

/// A bad network, to try a game with. It holds up what this side sends.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Trouble {
    pub delay: Duration,
    /// Up to this much more, by chance.
    pub jitter: Duration,
    /// The part of the packets that get lost, from 0 to 1.
    pub loss: f32,
}
