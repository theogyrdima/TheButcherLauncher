//! Minimal, dependency-free Discord Rich Presence client over the local Discord IPC pipe.
//!
//! The worker runs in a background thread, reconnects automatically and accepts presence
//! updates from the UI. No network sockets are used — only `\\.\pipe\discord-ipc-N`.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiscordState {
    Disabled,
    NoAppId,
    Connecting,
    Connected,
    NoDiscord,
    Error(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Presence {
    pub enabled: bool,
    pub app_id: String,
    pub details: String,
    pub state: String,
    pub start_ts: i64,
}

impl Presence {
    pub fn cleared() -> Self {
        Self {
            enabled: false,
            app_id: String::new(),
            details: String::new(),
            state: String::new(),
            start_ts: 0,
        }
    }
}

pub struct DiscordRpc {
    tx: Option<Sender<Presence>>,
    rx: Option<Receiver<DiscordState>>,
    last: Option<Presence>,
    pub state: DiscordState,
}

impl DiscordRpc {
    pub fn new() -> Self {
        Self {
            tx: None,
            rx: None,
            last: None,
            state: DiscordState::Disabled,
        }
    }

    /// Feed the current desired presence; changes are forwarded to the worker thread.
    pub fn update(&mut self, presence: Presence) {
        if self.last.as_ref() == Some(&presence) {
            self.poll();
            return;
        }
        if self.tx.is_none() {
            let (ptx, prx) = mpsc::channel::<Presence>();
            let (stx, srx) = mpsc::channel::<DiscordState>();
            thread::Builder::new()
                .name("discord-rpc".to_owned())
                .spawn(move || worker(prx, stx))
                .ok();
            self.tx = Some(ptx);
            self.rx = Some(srx);
        }
        if let Some(tx) = &self.tx {
            let _ = tx.send(presence.clone());
        }
        self.last = Some(presence);
        self.poll();
    }

    fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            while let Ok(state) = rx.try_recv() {
                self.state = state;
            }
        }
    }
}

impl Default for DiscordRpc {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// IPC framing
// ---------------------------------------------------------------------------

const OP_HANDSHAKE: u32 = 0;
const OP_FRAME: u32 = 1;
const OP_CLOSE: u32 = 2;
const OP_PING: u32 = 3;
const OP_PONG: u32 = 4;

fn write_frame(writer: &mut File, opcode: u32, payload: &[u8]) -> std::io::Result<()> {
    let mut header = [0u8; 8];
    header[0..4].copy_from_slice(&opcode.to_le_bytes());
    header[4..8].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    writer.write_all(&header)?;
    writer.write_all(payload)?;
    writer.flush()
}

fn read_frame(reader: &mut File) -> std::io::Result<(u32, Vec<u8>)> {
    let mut header = [0u8; 8];
    reader.read_exact(&mut header)?;
    let opcode = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let len = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
    if len > 1024 * 1024 {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "discord frame too large",
        ));
    }
    let mut payload = vec![0u8; len];
    reader.read_exact(&mut payload)?;
    Ok((opcode, payload))
}

fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn clamp_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        s.chars().take(max).collect()
    }
}

fn open_discord_pipe() -> Option<File> {
    if let Ok(path) = std::env::var("THE_BUTCHER_DISCORD_PIPE") {
        if let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) {
            return Some(file);
        }
    }
    for i in 0..10 {
        let path = format!(r"\\.\pipe\discord-ipc-{i}");
        if let Ok(file) = OpenOptions::new().read(true).write(true).open(&path) {
            return Some(file);
        }
    }
    None
}

// ---------------------------------------------------------------------------
// Worker
// ---------------------------------------------------------------------------

enum ReaderEvent {
    Ready,
    Closed(Option<String>),
}

struct Connection {
    writer: Arc<Mutex<File>>,
    closed: Arc<AtomicBool>,
    _reader: thread::JoinHandle<()>,
}

fn reader_loop(
    mut reader: File,
    writer: Arc<Mutex<File>>,
    closed: Arc<AtomicBool>,
    events: Sender<ReaderEvent>,
) {
    loop {
        match read_frame(&mut reader) {
            Ok((opcode, payload)) => {
                if opcode == OP_PING {
                    if let Ok(mut w) = writer.lock() {
                        let _ = write_frame(&mut w, OP_PONG, &payload);
                    }
                } else if opcode == OP_FRAME || opcode == OP_HANDSHAKE {
                    let compact: String = String::from_utf8_lossy(&payload)
                        .chars()
                        .filter(|c| !c.is_whitespace())
                        .collect();
                    if compact.contains("\"evt\":\"READY\"") {
                        let _ = events.send(ReaderEvent::Ready);
                    }
                } else if opcode == OP_CLOSE {
                    let text = String::from_utf8_lossy(&payload).to_string();
                    closed.store(true, Ordering::SeqCst);
                    let _ = events.send(ReaderEvent::Closed(Some(text)));
                    return;
                }
            }
            Err(_) => {
                closed.store(true, Ordering::SeqCst);
                let _ = events.send(ReaderEvent::Closed(None));
                return;
            }
        }
    }
}

fn connect(presence: &Presence) -> Result<(Connection, Receiver<ReaderEvent>), String> {
    let mut file = open_discord_pipe().ok_or_else(|| "no pipe".to_owned())?;
    let handshake = format!(
        "{{\"v\":1,\"client_id\":\"{}\"}}",
        json_escape(presence.app_id.trim())
    );
    write_frame(&mut file, OP_HANDSHAKE, handshake.as_bytes()).map_err(|e| e.to_string())?;
    let reader = file.try_clone().map_err(|e| e.to_string())?;
    let writer = Arc::new(Mutex::new(file));
    let closed = Arc::new(AtomicBool::new(false));
    let (tx, rx) = mpsc::channel();
    let reader_writer = Arc::clone(&writer);
    let reader_closed = Arc::clone(&closed);
    let reader_handle = thread::Builder::new()
        .name("discord-rpc-reader".to_owned())
        .spawn(move || reader_loop(reader, reader_writer, reader_closed, tx))
        .map_err(|e| e.to_string())?;
    Ok((
        Connection {
            writer,
            closed,
            _reader: reader_handle,
        },
        rx,
    ))
}

fn send_activity(conn: &Connection, presence: &Presence, nonce: u64) -> bool {
    let details = clamp_chars(&presence.details, 128);
    let state = clamp_chars(&presence.state, 128);
    let payload = format!(
        "{{\"cmd\":\"SET_ACTIVITY\",\"args\":{{\"pid\":{},\"activity\":{{\"details\":\"{}\",\"state\":\"{}\",\"timestamps\":{{\"start\":{}}},\"instance\":false}}}},\"nonce\":\"{}\"}}",
        std::process::id(),
        json_escape(&details),
        json_escape(&state),
        presence.start_ts,
        nonce
    );
    if let Ok(mut w) = conn.writer.lock() {
        write_frame(&mut w, OP_FRAME, payload.as_bytes()).is_ok()
    } else {
        false
    }
}

fn emit_state(status: &Sender<DiscordState>, last: &mut Option<DiscordState>, state: DiscordState) {
    if last.as_ref() != Some(&state) {
        *last = Some(state.clone());
        let _ = status.send(state);
    }
}
fn worker(rx: Receiver<Presence>, status: Sender<DiscordState>) {
    let mut latest = Presence::cleared();
    let mut active: Option<(Connection, Receiver<ReaderEvent>, bool)> = None;
    let mut next_attempt = Instant::now();
    let mut sent_key: Option<(String, String, String, i64)> = None;
    let mut nonce: u64 = 1;
    let mut last_state: Option<DiscordState> = None;

    loop {
        // Block up to 180 ms waiting for UI updates.
        match rx.recv_timeout(Duration::from_millis(180)) {
            Ok(p) => {
                latest = p;
                // Drain any queued updates so we always use the freshest state.
                while let Ok(p2) = rx.try_recv() {
                    latest = p2;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }

        let valid = latest.enabled && crate::settings::valid_discord_app_id(&latest.app_id);

        if !valid {
            active = None;
            sent_key = None;
            if !latest.enabled {
                emit_state(&status, &mut last_state, DiscordState::Disabled);
            } else {
                emit_state(&status, &mut last_state, DiscordState::NoAppId);
            }
            continue;
        }

        // Process connection events and drop broken connections.
        let mut drop_conn = false;
        if let Some((conn, ev_rx, ready)) = &mut active {
            loop {
                match ev_rx.try_recv() {
                    Ok(ReaderEvent::Ready) => {
                        if !*ready {
                            *ready = true;
                            emit_state(&status, &mut last_state, DiscordState::Connected);
                        }
                    }
                    Ok(ReaderEvent::Closed(reason)) => {
                        let invalid_id = reason
                            .as_deref()
                            .map(|r| r.contains("4000") || r.contains("Invalid Client ID") || r.contains("invalid client_id"))
                            .unwrap_or(false);
                        if invalid_id {
                            emit_state(&status, &mut last_state, DiscordState::Error("Неверный Application ID".to_owned()));
                        } else if !*ready {
                            emit_state(&status, &mut last_state, DiscordState::NoDiscord);
                        }
                        drop_conn = true;
                        break;
                    }
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => {
                        drop_conn = true;
                        break;
                    }
                }
            }
            if conn.closed.load(Ordering::SeqCst) && !drop_conn {
                drop_conn = true;
            }
        }
        if drop_conn {
            active = None;
            sent_key = None;
            next_attempt = Instant::now() + Duration::from_millis(1400);
        }

        // (Re)connect if needed.
        if active.is_none() && Instant::now() >= next_attempt {
            match connect(&latest) {
                Ok((conn, ev_rx)) => {
                    active = Some((conn, ev_rx, false));
                    sent_key = None;
                    next_attempt = Instant::now() + Duration::from_millis(1200);
                    emit_state(&status, &mut last_state, DiscordState::Connecting);
                }
                Err(_) => {
                    next_attempt = Instant::now() + Duration::from_millis(2500);
                    if !matches!(last_state, Some(DiscordState::Error(_))) {
                        emit_state(&status, &mut last_state, DiscordState::NoDiscord);
                    }
                }
            }
        }

        // Push activity updates once connected (and mark pending to resend on reconnect).
        if let Some((conn, _, _ready)) = &active {
            let key = (
                latest.app_id.trim().to_owned(),
                latest.details.clone(),
                latest.state.clone(),
                latest.start_ts,
            );
            if sent_key.as_ref() != Some(&key) {
                nonce = nonce.wrapping_add(1);
                if send_activity(conn, &latest, nonce) {
                    sent_key = Some(key);
                } else {
                    active = None;
                    sent_key = None;
                    next_attempt = Instant::now() + Duration::from_millis(1200);
                }
            }
        }
    }
}
