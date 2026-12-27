use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use js_sys::{ArrayBuffer, Uint8Array};
use wasm_bindgen::prelude::*;
use web_sys::{BinaryType, CloseEvent, MessageEvent, WebSocket};

use super::{SocketEvent, BROKEN};

type Events = Rc<RefCell<VecDeque<SocketEvent>>>;

/// Letting go of it closes it.
pub struct Socket {
    socket: Option<WebSocket>,
    events: Events,
    _open: Closure<dyn FnMut(JsValue)>,
    _message: Closure<dyn FnMut(MessageEvent)>,
    _close: Closure<dyn FnMut(CloseEvent)>,
}

impl Socket {
    /// `address` starts with `ws://`, or `wss://` for an encrypted one.
    pub fn open(address: &str) -> Self {
        let events = Events::default();
        let listener = events.clone();
        let open = Closure::new(move |_| listener.borrow_mut().push_back(SocketEvent::Open));
        let listener = events.clone();
        let message = Closure::new(move |event: MessageEvent| {
            let data = event.data();
            let event = match data.as_string() {
                Some(text) => SocketEvent::Text(text),
                None => match data.dyn_ref::<ArrayBuffer>() {
                    Some(buffer) => SocketEvent::Bytes(Uint8Array::new(buffer).to_vec()),
                    None => return,
                },
            };
            listener.borrow_mut().push_back(event);
        });
        let listener = events.clone();
        let close = Closure::new(move |event: CloseEvent| {
            let why = event.reason();
            let closed = SocketEvent::Closed {
                code: event.code(),
                why,
            };
            listener.borrow_mut().push_back(closed);
        });
        let socket = WebSocket::new(address);
        match &socket {
            Ok(socket) => {
                socket.set_binary_type(BinaryType::Arraybuffer);
                let function = |closure: &JsValue| closure.clone().unchecked_into();
                socket.set_onopen(Some(&function(open.as_ref())));
                socket.set_onmessage(Some(&function(message.as_ref())));
                socket.set_onclose(Some(&function(close.as_ref())));
            }
            Err(_) => {
                let why = format!("{address} is no address of a server");
                events
                    .borrow_mut()
                    .push_back(SocketEvent::Closed { code: BROKEN, why });
            }
        }
        Self {
            socket: socket.ok(),
            events,
            _open: open,
            _message: message,
            _close: close,
        }
    }

    pub fn send_text(&self, text: &str) {
        if let Some(socket) = &self.socket {
            socket.send_with_str(text).ok();
        }
    }

    pub fn send_bytes(&self, bytes: &[u8]) {
        if let Some(socket) = &self.socket {
            socket.send_with_u8_array(bytes).ok();
        }
    }

    pub fn close(&self, code: u16, why: &str) {
        if let Some(socket) = &self.socket {
            socket.close_with_code_and_reason(code, why).ok();
        }
    }

    /// The next thing that happened.
    pub fn poll(&mut self) -> Option<SocketEvent> {
        self.events.borrow_mut().pop_front()
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        if let Some(socket) = &self.socket {
            socket.set_onopen(None);
            socket.set_onmessage(None);
            socket.set_onclose(None);
            socket.close().ok();
        }
    }
}
