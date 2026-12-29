// Source: Arc/extensions/discord/src/arc/discord/DiscordRPC.java
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (discordID, useDiscord)
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    sync::mpsc::{self, Sender},
};

const CLIENT_ID: &str = "610508934456934412";
const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;

#[cfg(windows)]
type Pipe = std::fs::File;
#[cfg(unix)]
type Pipe = std::os::unix::net::UnixStream;

#[cfg(windows)]
fn open(index: u8) -> io::Result<Pipe> {
    std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(format!(r"\\?\pipe\discord-ipc-{index}"))
}

#[cfg(unix)]
fn open(index: u8) -> io::Result<Pipe> {
    let directory = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .into_iter()
        .find_map(std::env::var_os)
        .map_or_else(|| std::path::PathBuf::from("/tmp"), std::path::PathBuf::from);
    Pipe::connect(directory.join(format!("discord-ipc-{index}")))
}

fn send(pipe: &mut Pipe, opcode: u32, mut value: Value) -> io::Result<()> {
    value["nonce"] = Value::String(mindustry::service::random_uuid());
    let data = value.to_string();
    let mut packet = Vec::with_capacity(8 + data.len());
    packet.extend_from_slice(&opcode.to_le_bytes());
    packet.extend_from_slice(&(data.len() as u32).to_le_bytes());
    packet.extend_from_slice(data.as_bytes());
    pipe.write_all(&packet)
}

// DesktopLauncher never subscribes to activity events. Consume the READY and
// SET_ACTIVITY replies without keeping any of Discord's user information.
fn receive(pipe: &mut Pipe) -> io::Result<()> {
    let mut header = [0; 8];
    pipe.read_exact(&mut header)?;
    let opcode = u32::from_le_bytes(header[..4].try_into().unwrap());
    let length = u32::from_le_bytes(header[4..].try_into().unwrap());
    io::copy(&mut pipe.take(u64::from(length)), &mut io::sink())?;
    if opcode == CLOSE {
        return Err(io::ErrorKind::ConnectionAborted.into());
    }
    Ok(())
}

fn handshake(index: u8) -> io::Result<Pipe> {
    let mut pipe = open(index)?;
    send(&mut pipe, HANDSHAKE, json!({"v": 1, "client_id": CLIENT_ID}))?;
    receive(&mut pipe)?;
    Ok(pipe)
}

pub(super) struct DiscordRpc(Sender<Value>);

impl DiscordRpc {
    pub(super) fn connect() -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let Some(mut pipe) = (0..10).find_map(|index| handshake(index).ok()) else {
                return;
            };
            crate::native_log::info!("Initialized Discord rich presence.");
            while let Ok(activity) = rx.recv() {
                let data = json!({
                    "cmd": "SET_ACTIVITY",
                    "args": {"pid": std::process::id(), "activity": activity}
                });
                if send(&mut pipe, FRAME, data).and_then(|()| receive(&mut pipe)).is_err() {
                    return;
                }
            }
            let _ = send(&mut pipe, CLOSE, json!({}));
        });
        Self(tx)
    }

    pub(super) fn set_activity(
        &self,
        state: &str,
        details: Option<&str>,
        large_text: Option<&str>,
    ) -> bool {
        let mut activity = json!({
            "state": state,
            "timestamps": {},
            "assets": {"large_image": "logo"},
            "secrets": {},
            "instance": false
        });
        // Arc Jval.put omits absent values rather than writing JSON null.
        if let Some(details) = details {
            activity["details"] = Value::from(details);
        }
        if let Some(text) = large_text {
            activity["assets"]["large_text"] = Value::from(text);
        }
        self.0.send(activity).is_ok()
    }
}
