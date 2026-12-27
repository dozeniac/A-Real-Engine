//! A WebSocket: the way to a server, for text and bytes.

#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(not(target_arch = "wasm32"))]
pub use native::Socket;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::{encryption, reach};
#[cfg(target_arch = "wasm32")]
pub use web::Socket;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SocketEvent {
    Open,
    Text(String),
    Bytes(Vec<u8>),
    /// Nothing follows. The number is what the server gave as its reason, 1006
    /// if the connection just ended.
    Closed {
        code: u16,
        why: String,
    },
}

/// The number for a connection that ended without a word.
pub const BROKEN: u16 = 1006;
