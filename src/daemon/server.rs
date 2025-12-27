use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

const DEFAULT_SOCKET_PATH: &str = "/tmp/wwhisper.sock";

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "lowercase")]
pub enum Command {
    Start,
    Stop,
    Status,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Started,
    Stopped { transcript: String },
    Partial { text: String },
    Error { message: String },
}

pub async fn run_daemon() -> Result<()> {
    let socket_path = PathBuf::from(DEFAULT_SOCKET_PATH);

    if socket_path.exists() {
        std::fs::remove_file(&socket_path).context("Failed to remove existing socket")?;
    }

    let listener = UnixListener::bind(&socket_path).context("Failed to bind Unix socket")?;

    eprintln!("Daemon listening on {}", socket_path.display());

    loop {
        match listener.accept().await {
            Ok((stream, _addr)) => {
                tokio::spawn(async move {
                    if let Err(e) = handle_client(stream).await {
                        eprintln!("Client error: {}", e);
                    }
                });
            }
            Err(e) => {
                eprintln!("Accept error: {}", e);
            }
        }
    }
}

async fn handle_client(stream: UnixStream) -> Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let mut line = String::new();

    while reader.read_line(&mut line).await? > 0 {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            line.clear();
            continue;
        }

        match serde_json::from_str::<Command>(trimmed) {
            Ok(cmd) => {
                let response = handle_command(cmd).await;
                let response_json = serde_json::to_string(&response)?;
                writer.write_all(response_json.as_bytes()).await?;
                writer.write_all(b"\n").await?;
            }
            Err(e) => {
                let error_event = Event::Error {
                    message: format!("Invalid command: {}", e),
                };
                let error_json = serde_json::to_string(&error_event)?;
                writer.write_all(error_json.as_bytes()).await?;
                writer.write_all(b"\n").await?;
            }
        }

        line.clear();
    }

    Ok(())
}

async fn handle_command(cmd: Command) -> Event {
    match cmd {
        Command::Start => {
            // TODO: start audio capture & whisper streaming
            Event::Started
        }
        Command::Stop => {
            // TODO: stop capture, return final transcript
            Event::Stopped {
                transcript: String::new(),
            }
        }
        Command::Status => {
            // TODO: return current state
            Event::Error {
                message: "Status not implemented".to_string(),
            }
        }
    }
}
