//! Asks servers for something over HTTP, as `fetch` does in browsers. Those
//! have it already, so this is only for computers and phones.

use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::Duration;

use rustls::pki_types::ServerName;
use rustls::{ClientConnection, StreamOwned};
use tungstenite::http::Uri;

use crate::socket::{encryption, reach};

const TIME_FOR_ANSWER: Duration = Duration::from_secs(30);
const MOST_REDIRECTS: u32 = 5;
const LARGEST_HEAD: u64 = 64 << 10;
const LARGEST_BODY: u64 = 64 << 20;

#[derive(Debug, Clone, Default)]
pub struct Request {
    /// Such as `GET` or `POST`.
    pub method: String,
    /// With `http://` or `https://`.
    pub address: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Answer {
    /// Such as 200, or 404 for something that is not there.
    pub status: u16,
    pub reason: String,
    /// Where it came from in the end.
    pub address: String,
    /// Their names in small letters.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

/// A question that is on its way.
pub struct Fetch(Receiver<Result<Answer, String>>);

impl Fetch {
    pub fn new(request: Request) -> Self {
        let (sender, answer) = channel();
        std::thread::Builder::new()
            .name("fetch".into())
            .spawn(move || sender.send(ask(request)).ok())
            .expect("no thread for a connection");
        Self(answer)
    }

    /// The answer, once.
    pub fn poll(&mut self) -> Option<Result<Answer, String>> {
        match self.0.try_recv() {
            Ok(answer) => Some(answer),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the connection crashed".into())),
        }
    }
}

/// Numbers that nobody can guess.
pub fn random(length: usize) -> Vec<u8> {
    let mut bytes = vec![0; length];
    let provider = rustls::crypto::aws_lc_rs::default_provider();
    provider
        .secure_random
        .fill(&mut bytes)
        .expect("the system has no random numbers");
    bytes
}

/// Text from a game must not add lines of its own to a request.
fn check(request: &Request) -> Result<(), String> {
    let is_word = |text: &str| {
        let mark = |byte: u8| byte.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&byte);
        !text.is_empty() && text.bytes().all(mark)
    };
    let is_line = |text: &str| !text.bytes().any(|byte| byte < b' ' && byte != b'\t');
    let mut headers = request.headers.iter();
    match is_word(&request.method) && headers.all(|(name, value)| is_word(name) && is_line(value)) {
        true => Ok(()),
        false => Err("this request has signs in it that are not allowed".into()),
    }
}

fn ask(mut request: Request) -> Result<Answer, String> {
    check(&request)?;
    for _ in 0..=MOST_REDIRECTS {
        let address = request.address.split('#').next().unwrap_or_default();
        let uri: Uri = address.parse().map_err(|_| "this is not an address")?;
        let answer = ask_once(&request, &uri)?;
        let found = |wanted| answer.headers.iter().find(|(name, _)| name == wanted);
        let (true, Some((_, to))) = (
            matches!(answer.status, 301 | 302 | 303 | 307 | 308),
            found("location"),
        ) else {
            return Ok(answer);
        };
        follow(&mut request, &uri, to, answer.status)?;
    }
    Err("the server sends from one address to the next".into())
}

/// The server named another address.
fn follow(request: &mut Request, from: &Uri, to: &str, status: u16) -> Result<(), String> {
    let origin = |uri: &Uri| {
        let place = uri.authority().map(|one| one.as_str().to_string());
        (uri.scheme_str().map(str::to_string), place)
    };
    let (scheme, place) = origin(from);
    let (scheme, place) = (scheme.unwrap_or_default(), place.unwrap_or_default());
    let next = if to.contains("://") {
        to.to_string()
    } else if to.starts_with("//") {
        format!("{scheme}:{to}")
    } else if to.starts_with('/') {
        format!("{scheme}://{place}{to}")
    } else {
        let folder = from
            .path()
            .rsplit_once('/')
            .map_or("", |(folder, _)| folder);
        format!("{scheme}://{place}{folder}/{to}")
    };
    let uri: Uri = next.parse().map_err(|_| "the server named no address")?;
    if scheme == "https" && uri.scheme_str() != Some("https") {
        return Err("the server wants to go on without encryption".into());
    }
    if origin(&uri) != origin(from) {
        // Secrets are only for the server that they were meant for.
        let is_secret = |name: &str| ["authorization", "cookie"].contains(&&*name.to_lowercase());
        request.headers.retain(|(name, _)| !is_secret(name));
    }
    if status == 303 || (status < 303 && request.method == "POST") {
        request.method = "GET".into();
        request.body.clear();
    }
    request.address = next;
    Ok(())
}

trait Stream: Read + Write {}
impl<T: Read + Write> Stream for T {}

fn ask_once(request: &Request, uri: &Uri) -> Result<Answer, String> {
    let text = |problem: std::io::Error| problem.to_string();
    let host = uri.host().ok_or("the address has no name of a server")?;
    let is_secret = match uri.scheme_str() {
        Some("https") => true,
        Some("http") => false,
        _ => return Err("only http:// and https:// can be fetched".into()),
    };
    let port = uri.port_u16().unwrap_or(if is_secret { 443 } else { 80 });
    let stream = reach(host, port)?;
    stream
        .set_read_timeout(Some(TIME_FOR_ANSWER))
        .map_err(text)?;
    stream
        .set_write_timeout(Some(TIME_FOR_ANSWER))
        .map_err(text)?;
    let mut stream: Box<dyn Stream> = match is_secret {
        false => Box::new(stream),
        true => {
            let bare = host
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_string();
            let name = ServerName::try_from(bare).map_err(|problem| problem.to_string())?;
            let session = ClientConnection::new(Arc::clone(&encryption()?), name);
            let session = session.map_err(|problem| problem.to_string())?;
            Box::new(StreamOwned::new(session, stream))
        }
    };
    stream
        .write_all(&written(request, uri, host))
        .map_err(text)?;
    stream.flush().map_err(text)?;
    let mut answer = read(&mut BufReader::new(stream), request.method == "HEAD")?;
    answer.address.clone_from(&request.address);
    Ok(answer)
}

fn written(request: &Request, uri: &Uri, host: &str) -> Vec<u8> {
    let path = uri.path_and_query().map_or("/", |path| path.as_str());
    let port = uri
        .port_u16()
        .map_or(String::new(), |port| format!(":{port}"));
    let mut head = format!(
        "{} {path} HTTP/1.1\r\nHost: {host}{port}\r\n",
        request.method
    );
    // These say how the connection works, which is decided here.
    let own = [
        "host",
        "connection",
        "content-length",
        "transfer-encoding",
        "accept-encoding",
    ];
    for (name, value) in &request.headers {
        if !own.contains(&&*name.to_lowercase()) {
            head += &format!("{name}: {value}\r\n");
        }
    }
    if !request.body.is_empty() || ["POST", "PUT", "PATCH"].contains(&&*request.method) {
        head += &format!("Content-Length: {}\r\n", request.body.len());
    }
    head += "Accept-Encoding: identity\r\nConnection: close\r\n\r\n";
    let mut bytes = head.into_bytes();
    bytes.extend(&request.body);
    bytes
}

fn line(from: &mut impl BufRead, left: &mut u64) -> Result<String, String> {
    let mut bytes = Vec::new();
    let read = from.take(*left).read_until(b'\n', &mut bytes);
    *left -= read.map_err(|problem| problem.to_string())? as u64;
    match bytes.pop() {
        Some(b'\n') => Ok(String::from_utf8_lossy(&bytes).trim_end().to_string()),
        _ => Err("the answer of the server ends too early".into()),
    }
}

fn read(from: &mut impl BufRead, only_head: bool) -> Result<Answer, String> {
    let mut left = LARGEST_HEAD;
    let mut answer = Answer::default();
    loop {
        let first = line(from, &mut left)?;
        let mut parts = first.splitn(3, ' ');
        let is_http = parts.next().is_some_and(|part| part.starts_with("HTTP/1."));
        let status = parts.next().and_then(|status| status.parse().ok());
        answer.status = status
            .filter(|_| is_http)
            .ok_or("this server does not speak HTTP")?;
        answer.reason = parts.next().unwrap_or_default().into();
        loop {
            let line = line(from, &mut left)?;
            if line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                let header = (name.trim().to_lowercase(), value.trim().to_string());
                answer.headers.push(header);
            }
        }
        // Only news about the real answer.
        if answer.status >= 200 {
            break;
        }
        answer.headers.clear();
    }
    if only_head || matches!(answer.status, 204 | 304) {
        return Ok(answer);
    }
    let found = |wanted| {
        let mut headers = answer.headers.iter();
        headers
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value)
    };
    let in_parts = found("transfer-encoding").is_some_and(|how| how.to_lowercase() == "chunked");
    let length = found("content-length").and_then(|length| length.parse::<u64>().ok());
    let mut body = Vec::new();
    let mut take = |from: &mut dyn BufRead, length: u64| {
        if body.len() as u64 + length > LARGEST_BODY {
            return Err("the answer of the server is too large".to_string());
        }
        let read = from.take(length).read_to_end(&mut body);
        match read.map_err(|problem| problem.to_string())? as u64 == length {
            true => Ok(()),
            false => Err("the answer of the server ends too early".into()),
        }
    };
    match (in_parts, length) {
        (true, _) => loop {
            let mut left = LARGEST_HEAD;
            let size = line(from, &mut left)?;
            let size = size.split(';').next().unwrap_or_default().trim();
            let size = u64::from_str_radix(size, 16).map_err(|_| "a part has no size")?;
            if size == 0 {
                break;
            }
            take(from, size)?;
            line(from, &mut left)?;
        },
        (false, Some(length)) => take(from, length)?,
        (false, None) => {
            from.take(LARGEST_BODY).read_to_end(&mut body).ok();
        }
    }
    answer.body = body;
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::time::Instant;

    use super::*;

    /// A server that gives these answers, one after the other, and returns what it was asked.
    fn server(answers: Vec<String>) -> (String, std::thread::JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let run = std::thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in answers {
                let (mut stream, _) = listener.accept().unwrap();
                let mut bytes = [0; 4096];
                let length = stream.read(&mut bytes).unwrap();
                asked.push(String::from_utf8_lossy(&bytes[..length]).to_string());
                stream.write_all(answer.as_bytes()).unwrap();
            }
            asked
        });
        (address, run)
    }

    fn wait(request: Request) -> Result<Answer, String> {
        let mut fetch = Fetch::new(request);
        let began = Instant::now();
        loop {
            if let Some(answer) = fetch.poll() {
                return answer;
            }
            assert!(began.elapsed() < Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_server_is_asked_and_followed() {
        let (address, run) = server(vec![
            "HTTP/1.1 302 Found\r\nLocation: /there?a=1\r\nContent-Length: 0\r\n\r\n".into(),
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nX-Is: yes\r\n\r\n3\r\nabc\r\n2;x\r\nde\r\n0\r\n\r\n".into(),
        ]);
        let answer = wait(Request {
            method: "POST".into(),
            address: format!("{address}/here"),
            headers: vec![("X-Mine".into(), "1".into()), ("Host".into(), "no".into())],
            body: b"hello".to_vec(),
        });
        let answer = answer.unwrap();
        assert_eq!((answer.status, &answer.body[..]), (200, &b"abcde"[..]));
        assert_eq!(answer.address, format!("{address}/there?a=1"));
        assert!(answer.headers.contains(&("x-is".into(), "yes".into())));
        let asked = run.join().unwrap();
        assert!(
            asked[0].starts_with("POST /here HTTP/1.1\r\n") && asked[0].ends_with("\r\n\r\nhello")
        );
        assert!(asked[0].contains("X-Mine: 1\r\n") && !asked[0].contains("Host: no"));
        assert!(asked[1].starts_with("GET /there?a=1 HTTP/1.1\r\n"));
    }

    #[test]
    fn mistakes_are_told() {
        let get = |address: String| Request {
            method: "GET".into(),
            address,
            ..Default::default()
        };
        let (address, _) = server(vec![
            "HTTP/1.1 200 OK\r\nContent-Length: 9\r\n\r\nabc".into()
        ]);
        assert!(wait(get(address)).unwrap_err().contains("too early"));
        let (address, _) = server(vec!["what?\r\n\r\n".into()]);
        assert!(wait(get(address)).unwrap_err().contains("HTTP"));
        assert!(wait(get("file:///c:/secret".into())).is_err());
        let mut sly = get("http://127.0.0.1:1".into());
        sly.headers.push(("A".into(), "b\r\nC: d".into()));
        assert!(wait(sly).unwrap_err().contains("not allowed"));
    }
}
