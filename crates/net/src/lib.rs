//! The client's end of a connection to a server: a thread that owns the socket,
//! and channels to and from it. Both kinds of client use this.

pub mod index;
pub mod lan;

use hardline_sim::{say, texts::text};
use hardline_sim::proto::{ClientMsg, PORT, ServerMsg, VERSION, pack, unpack};
use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use tungstenite::stream::MaybeTlsStream;
use tungstenite::{Error, Message, WebSocket};

/// How the messages are written; the server answers in the same.
#[derive(Clone, Copy, PartialEq)]
pub enum Form {
    Json,
    Compact,
}

/// How long to wait for the server before writing again.
const TURN: Duration = Duration::from_millis(10);
/// The server sends something all the time during a match. After this long
/// without, ask if it is still there; after twice as long, give up on it.
const QUIET: Duration = Duration::from_secs(10);

pub struct Connection {
    out: Sender<ClientMsg>,
    inbox: Mutex<Receiver<Result<ServerMsg, String>>>,
}

/// "example.com" and "localhost:7777" will do for an address.
pub fn url(address: &str) -> String {
    let (scheme, rest) = match address.split_once("://") {
        Some(("http" | "ws", rest)) => ("ws", rest),
        Some(("https" | "wss", rest)) => ("wss", rest),
        _ => ("ws", address),
    };
    let rest = rest.trim_end_matches('/');
    let (host, path) = rest.split_once('/').unwrap_or((rest, "ws"));
    // A secure one is behind a proxy on the usual port.
    let port = if scheme == "wss" || host.rsplit(':').next().is_some_and(|p| p.parse::<u16>().is_ok()) {
        String::new()
    } else {
        format!(":{PORT}")
    };
    format!("{scheme}://{host}{port}/{path}")
}

impl Connection {
    /// Connect and introduce ourselves. `hz` is how often to be sent updates.
    /// Waits for the server to answer the call.
    pub fn open(address: &str, name: &str, hz: f32, form: Form) -> Result<Connection, String> {
        Connection::open_as(address, name, false, hz, form)
    }

    /// The same, for a person or for an AI.
    pub fn open_as(address: &str, name: &str, ai: bool, hz: f32, form: Form) -> Result<Connection, String> {
        let url = url(address);
        let (mut ws, _) = tungstenite::connect(&url).map_err(|e| say!("server.cant_reach", url = url, e = e))?;
        let tcp = match ws.get_ref() {
            MaybeTlsStream::Plain(s) => s,
            MaybeTlsStream::Rustls(s) => s.get_ref(),
            _ => return Err(text("server.unknown_kind_connection").into()),
        };
        tcp.set_nodelay(true).and_then(|_| tcp.set_read_timeout(Some(TURN))).map_err(|e| e.to_string())?;
        write(&mut ws, &ClientMsg::Hello { version: VERSION, name: name.into(), hz, ai }, form).map_err(|e| e.to_string())?;
        let (out, orders) = channel();
        let (answers, inbox) = channel();
        std::thread::spawn(move || {
            let end = serve(ws, orders, &answers, form);
            let _ = answers.send(Err(end));
        });
        Ok(Connection { out, inbox: Mutex::new(inbox) })
    }

    pub fn send(&self, msg: ClientMsg) {
        // If the connection is gone, that is what comes out of the inbox.
        let _ = self.out.send(msg);
    }

    /// The next message, if there is one. An error means the connection is gone.
    pub fn poll(&self) -> Option<Result<ServerMsg, String>> {
        match self.inbox.lock().unwrap().try_recv() {
            Ok(m) => Some(m),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(text("server.connection_closed").into())),
        }
    }

    /// Wait up to `time` for the next message.
    pub fn wait(&self, time: Duration) -> Option<Result<ServerMsg, String>> {
        match self.inbox.lock().unwrap().recv_timeout(time) {
            Ok(m) => Some(m),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Err(text("server.connection_closed").into())),
        }
    }
}

type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

fn write(ws: &mut Socket, msg: &ClientMsg, form: Form) -> Result<(), Error> {
    ws.send(match form {
        Form::Json => Message::text(serde_json::to_string(msg).expect("messages can always be written")),
        Form::Compact => Message::binary(pack(msg)),
    })
}

/// Pass messages on both ways until the connection ends. Returns why it did.
fn serve(mut ws: Socket, orders: Receiver<ClientMsg>, answers: &Sender<Result<ServerMsg, String>>, form: Form) -> String {
    let (mut heard, mut asked) = (Instant::now(), false);
    loop {
        loop {
            match orders.try_recv() {
                Ok(msg) => {
                    if let Err(e) = write(&mut ws, &msg, form) {
                        return e.to_string();
                    }
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    // Nobody is listening any more.
                    let _ = ws.close(None);
                    let _ = ws.flush();
                    return text("server.closed").into();
                }
            }
        }
        let msg = match ws.read() {
            Ok(Message::Text(t)) => serde_json::from_str(&t).map_err(|e| e.to_string()),
            Ok(Message::Binary(b)) => unpack(&b),
            Ok(Message::Close(_)) => return text("server.server_closed_connection").into(),
            Ok(_) => {
                (heard, asked) = (Instant::now(), false);
                continue;
            }
            Err(Error::Io(e)) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                if heard.elapsed() > QUIET * 2 {
                    return text("server.server_stopped_answering").into();
                }
                if heard.elapsed() > QUIET && !std::mem::replace(&mut asked, true) {
                    let _ = ws.send(Message::Ping(Default::default()));
                }
                continue;
            }
            Err(e) => return e.to_string(),
        };
        (heard, asked) = (Instant::now(), false);
        match msg {
            Ok(m) => {
                if answers.send(Ok(m)).is_err() {
                    let _ = ws.close(None);
                    let _ = ws.flush();
                    return text("server.closed").into();
                }
            }
            Err(e) => return say!("server.server_speaks_another_version", e = e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_addresses_are_completed() {
        assert_eq!(url("localhost"), "ws://localhost:7777/ws");
        assert_eq!(url("localhost:9000"), "ws://localhost:9000/ws");
        assert_eq!(url("wss://play.example.com"), "wss://play.example.com/ws");
        assert_eq!(url("https://example.com/hardline/"), "wss://example.com/hardline");
    }
}
