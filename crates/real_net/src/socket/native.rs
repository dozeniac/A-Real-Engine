use std::io::{ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use rustls::{ClientConfig, RootCertStore};
use tungstenite::client::IntoClientRequest;
use tungstenite::protocol::{CloseFrame, WebSocketConfig};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{client_tls_with_config, Connector, Error, Message, WebSocket};

use super::{SocketEvent, BROKEN};

const TIME_TO_CONNECT: Duration = Duration::from_secs(10);
/// How long something to send waits at most while nothing comes in.
const PATIENCE: Duration = Duration::from_millis(15);
const LARGEST_MESSAGE: usize = 4 << 20;

enum Wish {
    Send(Message),
    Close { code: u16, why: String },
}

/// Letting go of it closes it.
pub struct Socket {
    wishes: Sender<Wish>,
    events: Receiver<SocketEvent>,
    is_closed: bool,
}

impl Socket {
    /// `address` starts with `ws://`, or `wss://` for an encrypted one.
    pub fn open(address: &str) -> Self {
        let (wishes, wished) = channel();
        let (sender, events) = channel();
        let address = address.to_string();
        std::thread::Builder::new()
            .name("socket".into())
            .spawn(move || {
                let (code, why) = match connect(&address) {
                    Ok(socket) => {
                        sender.send(SocketEvent::Open).ok();
                        talk(socket, &wished, &sender)
                    }
                    Err(why) => (BROKEN, why),
                };
                sender.send(SocketEvent::Closed { code, why }).ok();
            })
            .expect("no thread for a connection");
        Self {
            wishes,
            events,
            is_closed: false,
        }
    }

    pub fn send_text(&self, text: &str) {
        self.wishes.send(Wish::Send(Message::text(text))).ok();
    }

    pub fn send_bytes(&self, bytes: &[u8]) {
        self.wishes
            .send(Wish::Send(Message::binary(bytes.to_vec())))
            .ok();
    }

    pub fn close(&self, code: u16, why: &str) {
        self.wishes
            .send(Wish::Close {
                code,
                why: why.into(),
            })
            .ok();
    }

    /// The next thing that happened.
    pub fn poll(&mut self) -> Option<SocketEvent> {
        if self.is_closed {
            return None;
        }
        let event = match self.events.try_recv() {
            Ok(event) => event,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => SocketEvent::Closed {
                code: BROKEN,
                why: "the connection crashed".into(),
            },
        };
        self.is_closed = matches!(event, SocketEvent::Closed { .. });
        Some(event)
    }
}

type Stream = MaybeTlsStream<TcpStream>;

/// Which certificates to believe: those that the system believes.
pub(crate) fn encryption() -> Result<Arc<ClientConfig>, String> {
    let mut roots = RootCertStore::empty();
    roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
    // Named here, because another part of a game could bring a second one.
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|problem| problem.to_string())?
        .with_root_certificates(roots)
        .with_no_client_auth();
    Ok(Arc::new(config))
}

/// The first address of a server that answers.
pub(crate) fn reach(host: &str, port: u16) -> Result<TcpStream, String> {
    // Addresses such as [::1] have brackets only within a link.
    let host = host.trim_start_matches('[').trim_end_matches(']');
    let addresses = (host, port)
        .to_socket_addrs()
        .map_err(|problem| problem.to_string())?;
    let mut last = format!("{host} is not known");
    for address in addresses {
        match TcpStream::connect_timeout(&address, TIME_TO_CONNECT) {
            Ok(stream) => {
                stream.set_nodelay(true).ok();
                return Ok(stream);
            }
            Err(problem) => last = problem.to_string(),
        }
    }
    Err(last)
}

fn connect(address: &str) -> Result<WebSocket<Stream>, String> {
    let request = address
        .into_client_request()
        .map_err(|problem| problem.to_string())?;
    let host = request
        .uri()
        .host()
        .ok_or("the address has no name of a server")?;
    let (usual, connector) = match request.uri().scheme_str() {
        Some("wss") => (443, Connector::Rustls(encryption()?)),
        _ => (80, Connector::Plain),
    };
    let stream = reach(host, request.uri().port_u16().unwrap_or(usual))?;
    stream
        .set_read_timeout(Some(TIME_TO_CONNECT))
        .map_err(|problem| problem.to_string())?;
    stream
        .set_write_timeout(Some(TIME_TO_CONNECT))
        .map_err(|problem| problem.to_string())?;
    let settings = WebSocketConfig::default()
        .max_message_size(Some(LARGEST_MESSAGE))
        .max_frame_size(Some(LARGEST_MESSAGE));
    let (socket, _) = client_tls_with_config(request, stream, Some(settings), Some(connector))
        .map_err(|problem| problem.to_string())?;
    let stream = match socket.get_ref() {
        MaybeTlsStream::Plain(stream) => stream,
        MaybeTlsStream::Rustls(stream) => &stream.sock,
        _ => return Err("this kind of encryption is unknown".into()),
    };
    stream
        .set_read_timeout(Some(PATIENCE))
        .map_err(|problem| problem.to_string())?;
    Ok(socket)
}

fn is_only_late(problem: &Error) -> bool {
    let kinds = [
        ErrorKind::WouldBlock,
        ErrorKind::TimedOut,
        ErrorKind::Interrupted,
    ];
    matches!(problem, Error::Io(problem) if kinds.contains(&problem.kind()))
}

/// Goes on until the connection ends, and returns why.
fn talk<S: Read + Write>(
    mut socket: WebSocket<S>,
    wishes: &Receiver<Wish>,
    events: &Sender<SocketEvent>,
) -> (u16, String) {
    let mut reason = (BROKEN, String::new());
    loop {
        loop {
            let sent = match wishes.try_recv() {
                Ok(Wish::Send(message)) => socket.send(message),
                Ok(Wish::Close { code, why }) => {
                    reason = (code, why.clone());
                    socket.close(Some(CloseFrame {
                        code: code.into(),
                        reason: why.into(),
                    }))
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    socket.close(None).ok();
                    socket.flush().ok();
                    return reason;
                }
            };
            match sent {
                Err(problem) if !is_only_late(&problem) => return (reason.0, problem.to_string()),
                _ => {}
            }
        }
        let event = match socket.read() {
            Ok(Message::Text(text)) => SocketEvent::Text(text.as_str().into()),
            Ok(Message::Binary(bytes)) => SocketEvent::Bytes(bytes.into()),
            Ok(Message::Close(frame)) => {
                if let Some(frame) = frame {
                    reason = (frame.code.into(), frame.reason.as_str().into());
                }
                continue;
            }
            // Pings are answered by themselves.
            Ok(_) => continue,
            Err(problem) if is_only_late(&problem) => continue,
            Err(Error::ConnectionClosed | Error::AlreadyClosed) => return reason,
            Err(problem) => return (reason.0, problem.to_string()),
        };
        if events.send(event).is_err() {
            socket.close(None).ok();
            socket.flush().ok();
            return reason;
        }
    }
}
