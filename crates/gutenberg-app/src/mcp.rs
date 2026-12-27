//! Lets an assistant like Claude work in the open window, by the Model Context Protocol. The assistant starts
//! `gutenberg mcp`, which speaks the protocol on its input and output and has no window. For every tool it asks the
//! app that is open, through a door on this computer only. What the tools do is in `hands.rs`.
//!
//! The door is shut until it is opened in the settings. Its number and a key, new each time, are in a file that only
//! this person can read, so neither a page in a browser nor someone else on the computer gets in.

use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// The newest first: it is what someone who asks for one we don't know gets.
const VERSIONS: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const TOOLS: &str = include_str!("tools.json");
const SHUT: &str = "Gutenberg isn’t open, or its door is shut. Open Gutenberg and turn on Settings, Assistants, “Let assistants work in this window”.";
/// The longest line either side takes, so that nothing can fill the memory.
const MOST: u64 = 16 << 20;
const PATIENCE: Duration = Duration::from_secs(90);

/// Where the app leaves word of its door. The variable is for tests.
pub fn word() -> Option<PathBuf> {
    std::env::var_os("GUTENBERG_DOOR").map(PathBuf::from).or_else(|| Some(eframe::storage_dir("io.github.kirloi.gutenberg")?.join("door.json")))
}

const WAITS: u8 = 0;
const TAKEN: u8 = 1;
const GIVEN_UP: u8 = 2;

/// Something to do in the app, and where the answer goes.
pub struct Ask { pub tool: String, pub with: Value, answer: mpsc::Sender<Result<Value, String>>, state: Arc<AtomicU8> }
impl Ask {
    /// Whether someone still waits for it. What was given up on must not be done after all.
    pub fn take(&self) -> bool { self.state.compare_exchange(WAITS, TAKEN, Ordering::SeqCst, Ordering::SeqCst).is_ok() }
    pub fn answer(self, a: Result<Value, String>) { let _ = self.answer.send(a); }
}

/// The open door of the app. It shuts when this is dropped.
pub struct Door { pub asks: mpsc::Receiver<Ask>, port: u16, key: String, word: PathBuf, shut: Arc<AtomicBool>, who: Arc<Mutex<Option<String>>> }

impl Door {
    pub fn open(word: &Path, ctx: egui::Context) -> Result<Door, String> {
        let no = |e: std::io::Error| format!("The door for assistants couldn’t be opened: {e}.");
        let ear = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(no)?;
        let port = ear.local_addr().map_err(no)?.port();
        let mut key = [0u8; 32];
        getrandom::fill(&mut key).map_err(|e| format!("The door for assistants couldn’t be opened: {e}."))?;
        let key: String = key.iter().map(|b| format!("{b:02x}")).collect();
        write_word(word, &json!({ "port": port, "key": key }).to_string()).map_err(no)?;
        let (to, asks) = mpsc::channel();
        let (shut, who) = (Arc::new(AtomicBool::new(false)), Arc::new(Mutex::new(None)));
        let door = Door { asks, port, key: key.clone(), word: word.into(), shut: shut.clone(), who: who.clone() };
        std::thread::spawn(move || for s in ear.incoming() {
            if shut.load(Ordering::SeqCst) { return; }
            let Ok(s) = s else { continue };
            let (to, key, ctx, who, shut) = (to.clone(), key.clone(), ctx.clone(), who.clone(), shut.clone());
            std::thread::spawn(move || { let _ = welcome(s, &key, &to, &ctx, &who, &shut); });
        });
        Ok(door)
    }
    /// Who came in last.
    pub fn who(&self) -> Option<String> { self.who.lock().ok()?.clone() }
}
impl Drop for Door {
    fn drop(&mut self) {
        self.shut.store(true, Ordering::SeqCst);
        // Wakes the one who listens, who then sees that it is over.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
        // Another window may have left its own word there since.
        if std::fs::read_to_string(&self.word).is_ok_and(|t| t.contains(&self.key)) { let _ = std::fs::write(&self.word, ""); }
    }
}

fn write_word(at: &Path, text: &str) -> std::io::Result<()> {
    if let Some(p) = at.parent() { std::fs::create_dir_all(p)?; }
    let mut how = std::fs::OpenOptions::new();
    how.write(true).create(true).truncate(true);
    #[cfg(unix)]
    { use std::os::unix::fs::{OpenOptionsExt, PermissionsExt}; how.mode(0o600); if at.exists() { std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o600))?; } }
    how.open(at)?.write_all(text.as_bytes())
}

fn line(from: &mut impl BufRead) -> std::io::Result<Option<String>> {
    let mut all = vec![];
    from.take(MOST).read_until(b'\n', &mut all)?;
    if all.is_empty() { return Ok(None); }
    if all.pop() != Some(b'\n') { return Err(std::io::ErrorKind::InvalidData.into()); }
    String::from_utf8(all).map(Some).map_err(|_| std::io::ErrorKind::InvalidData.into())
}

/// One visitor: first the key, then who it is and what to do.
fn welcome(mut s: TcpStream, key: &str, to: &mpsc::Sender<Ask>, ctx: &egui::Context, who: &Mutex<Option<String>>, shut: &AtomicBool) -> std::io::Result<()> {
    // Whoever has no key is gone soon. A browser that tries begins with GET or POST, and is out at once.
    s.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut r = BufReader::new(s.try_clone()?);
    let mut first = vec![0u8; key.len() + 1];
    r.read_exact(&mut first)?;
    let same = first.iter().zip(key.bytes().chain([b'\n'])).fold(0, |a, (x, y)| a | (x ^ y)) == 0;
    if !same || shut.load(Ordering::SeqCst) { return Ok(()); }
    let Some(ask) = line(&mut r)?.and_then(|l| serde_json::from_str::<Value>(&l).ok()) else { return Ok(()) };
    if let (Some(n), Ok(mut w)) = (ask["who"].as_str(), who.lock()) { *w = Some(n.chars().filter(|c| !c.is_control()).take(40).collect()); }
    let (answer, back) = mpsc::channel();
    let state = Arc::new(AtomicU8::new(WAITS));
    let sent = to.send(Ask { tool: ask["tool"].as_str().unwrap_or_default().into(), with: ask["with"].clone(), answer, state: state.clone() });
    ctx.request_repaint();
    let a = if sent.is_err() { Err(SHUT.into()) } else {
        match back.recv_timeout(PATIENCE) {
            Ok(a) => a,
            Err(mpsc::RecvTimeoutError::Disconnected) => Err(SHUT.into()),
            // Begun already, it will be done, and saying otherwise would have it done twice.
            Err(_) if state.compare_exchange(WAITS, GIVEN_UP, Ordering::SeqCst, Ordering::SeqCst).is_ok() => Err("Gutenberg was busy, and nothing was done. Is a window of its own open over it, or is something being pulled? Try again.".into()),
            Err(_) => Err("It takes longer than expected and may still be done. Look with get_project before trying again.".into()),
        }
    };
    let a = match a { Ok(v) => json!({ "ok": v }), Err(e) => json!({ "error": e }) };
    writeln!(s, "{a}")
}

/// Asks the open app to do something.
fn ask(word: &Path, who: &str, tool: &str, with: &Value) -> Result<Value, String> {
    let shut = |_| SHUT.to_string();
    let w: Value = serde_json::from_str(&std::fs::read_to_string(word).map_err(|_| SHUT)?).map_err(|_| SHUT)?;
    let (Some(port), Some(key)) = (w["port"].as_u64().and_then(|p| u16::try_from(p).ok()), w["key"].as_str()) else { return Err(SHUT.into()) };
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).map_err(shut)?;
    s.set_read_timeout(Some(PATIENCE + Duration::from_secs(10))).map_err(shut)?;
    write!(s, "{key}\n{}\n", json!({ "who": who, "tool": tool, "with": with })).map_err(shut)?;
    let a: Value = line(&mut BufReader::new(s)).ok().flatten().and_then(|l| serde_json::from_str(&l).ok()).ok_or(SHUT)?;
    if let Some(e) = a["error"].as_str() { return Err(e.into()); }
    Ok(a["ok"].clone())
}

/// Speaks the protocol, a message a line, until there is nothing more to read.
pub fn serve(from: impl Read, mut to: impl Write, word: &Path) -> std::io::Result<()> {
    let mut from = BufReader::new(from);
    let mut who = "An assistant".to_string();
    while let Some(l) = line(&mut from)? {
        if l.trim().is_empty() { continue; }
        let a = match serde_json::from_str::<Value>(&l) {
            Err(_) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "This isn’t JSON." } })),
            // Without an id nobody waits for an answer.
            Ok(m) => m.get("id").filter(|i| !i.is_null()).cloned().map(|id| match reply(&m, &mut who, word) {
                Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
                Err((code, what)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": what } }),
            }),
        };
        if let Some(a) = a { writeln!(to, "{a}")?; to.flush()?; }
    }
    Ok(())
}

fn reply(m: &Value, who: &mut String, word: &Path) -> Result<Value, (i32, String)> {
    let with = &m["params"];
    match m["method"].as_str().unwrap_or_default() {
        "initialize" => {
            if let Some(n) = with["clientInfo"]["title"].as_str().or(with["clientInfo"]["name"].as_str()) { *who = n.into(); }
            let v = VERSIONS.iter().find(|v| with["protocolVersion"] == **v).unwrap_or(&VERSIONS[0]);
            Ok(json!({
                "protocolVersion": v, "capabilities": { "tools": {} },
                "serverInfo": { "name": "gutenberg", "title": "Gutenberg", "version": env!("CARGO_PKG_VERSION") },
                "instructions": "Works in the Gutenberg window that is open on this computer: a font family, or one letter or logotype. The person sees every change as it is made, and each call that changes something is one step of Undo. Begin with get_project. Look at what you made with see. Shapes are SVG paths in font units with y going UP: the baseline is 0, capitals are about 700 high and strokes about 80 thick. Nothing here deletes or overwrites a file.",
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = with["name"].as_str().unwrap_or_default();
            if !tools().as_array().is_some_and(|t| t.iter().any(|t| t["name"] == name)) { return Err((-32602, format!("There is no tool called {name:?}."))); }
            let none = json!({});
            Ok(match ask(word, who, name, with.get("arguments").unwrap_or(&none)) {
                Ok(mut v) => {
                    let mut all = vec![];
                    if let Some(p) = v.as_object_mut().and_then(|v| v.remove("png")) { all.push(json!({ "type": "image", "data": p, "mimeType": "image/png" })); }
                    all.push(json!({ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_default() }));
                    json!({ "content": all, "isError": false })
                }
                Err(e) => json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
            })
        }
        other => Err((-32601, format!("Gutenberg doesn’t know {other:?}."))),
    }
}

pub fn tools() -> Value { serde_json::from_str(TOOLS).expect("our own list") }

/// Bytes as text, for the picture in an answer.
pub fn base64(b: &[u8]) -> String {
    const ALL: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| {
        let n = c.iter().enumerate().fold(0u32, |n, (i, b)| n | (*b as u32) << (16 - 8 * i));
        (0..4).map(move |i| if i <= c.len() { ALL[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' })
    }).collect()
}

/// This very app, as an assistant has to start it.
pub fn command() -> String {
    let at = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or("gutenberg".into());
    format!("claude mcp add --scope user gutenberg -- \"{at}\" mcp")
}
pub fn config() -> String {
    let at = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or("gutenberg".into());
    serde_json::to_string_pretty(&json!({ "mcpServers": { "gutenberg": { "command": at, "args": ["mcp"] } } })).unwrap_or_default()
}
