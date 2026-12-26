//! Keeps a match going between one command and the next: a process of our own in
//! the background, reached over a socket that only this user can open.

use crate::desk::Desk;
use crate::{Request, attend};
use std::io::{Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

/// Give up after this long without a command, in a match and without one.
const PLAYING: Duration = Duration::from_secs(2 * 60 * 60);
const IDLE: Duration = Duration::from_secs(10 * 60);
/// Between words of a command; can't be typed by accident.
const GAP: char = '\u{1f}';

fn dir() -> PathBuf {
    let base = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(
        || std::env::temp_dir().join(format!("hexfront-{}", std::env::var("USER").unwrap_or_default())),
        |d| PathBuf::from(d).join("hexfront"),
    );
    let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&base);
    base
}

fn socket(session: &str) -> PathBuf {
    dir().join(format!("{session}.sock"))
}

/// Send a command to the background, starting it if need be.
pub fn ask(session: &str, words: &[String]) -> Result<String, String> {
    let path = socket(session);
    let mut stream = match UnixStream::connect(&path) {
        Ok(s) => s,
        Err(_) => {
            let me = std::env::current_exe().map_err(|e| e.to_string())?;
            Command::new(me)
                .args(["--background", "--session", session])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .process_group(0)
                .spawn()
                .map_err(|e| format!("Can't start the background process: {e}"))?;
            let end = Instant::now() + Duration::from_secs(5);
            loop {
                match UnixStream::connect(&path) {
                    Ok(s) => break s,
                    Err(e) if Instant::now() > end => return Err(format!("The background process did not start: {e}")),
                    Err(_) => std::thread::sleep(Duration::from_millis(20)),
                }
            }
        }
    };
    let sep = GAP.to_string();
    stream.write_all(words.join(&sep).as_bytes()).map_err(|e| e.to_string())?;
    stream.shutdown(std::net::Shutdown::Write).map_err(|e| e.to_string())?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).map_err(|e| e.to_string())?;
    match answer.split_at_checked(1) {
        Some(("+", text)) => Ok(text.into()),
        Some((_, text)) => Err(text.into()),
        None => Err("The background process stopped".into()),
    }
}

/// Be the background process.
pub fn serve(session: &str) {
    let path = socket(session);
    if UnixStream::connect(&path).is_ok() {
        return; // there is one already
    }
    let _ = std::fs::remove_file(&path);
    let Ok(listener) = UnixListener::bind(&path) else { return };
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut text = String::new();
            if stream.read_to_string(&mut text).is_err() || text.is_empty() {
                continue;
            }
            let (reply, answer) = channel();
            if tx.send(Request { words: text.split(GAP).map(Into::into).collect(), reply }).is_err() {
                return;
            }
            let (sign, text) = match answer.recv() {
                Ok(Ok(t)) => ('+', t),
                Ok(Err(t)) => ('-', t),
                Err(_) => return,
            };
            let _ = write!(stream, "{sign}{text}");
        }
    });
    let mut desk = Desk::new();
    desk.keep = Some(dir().join(format!("{session}.seat")));
    attend(&mut desk, rx, |d| d.quit || d.quiet() > if d.busy() { PLAYING } else { IDLE });
    // Let the last answer get out.
    std::thread::sleep(Duration::from_millis(100));
    let _ = std::fs::remove_file(path);
}
