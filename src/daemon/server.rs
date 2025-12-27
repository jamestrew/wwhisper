use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};

use crate::protocol::{Command, Event, DEFAULT_SOCKET_PATH};
use crate::whisper::WhisperProcess;

pub async fn run_daemon() -> Result<()> {
    let socket_path = PathBuf::from(DEFAULT_SOCKET_PATH);

    if socket_path.exists() {
        std::fs::remove_file(&socket_path).context("Failed to remove existing socket")?;
    }

    let listener = UnixListener::bind(&socket_path).context("Failed to bind Unix socket")?;

    let whisper = Arc::new(WhisperProcess::new());

    eprintln!("Daemon listening on {}", socket_path.display());

    loop {
        match listener.accept().await {
            Ok((stream, _addr)) => {
                let whisper_clone = Arc::clone(&whisper);
                tokio::spawn(async move {
                    if let Err(e) = handle_client(stream, whisper_clone).await {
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

async fn handle_client(stream: UnixStream, whisper: Arc<WhisperProcess>) -> Result<()> {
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
                let response = handle_command(cmd, &whisper).await;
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

async fn handle_command(cmd: Command, whisper: &WhisperProcess) -> Event {
    match cmd {
        Command::Start => match whisper.start().await {
            Ok(()) => Event::Started,
            Err(e) => Event::Error {
                message: format!("Failed to start whisper: {}", e),
            },
        },
        Command::Stop => match whisper.stop().await {
            Ok(transcript) => Event::Stopped { transcript },
            Err(e) => Event::Error {
                message: format!("Failed to stop whisper: {}", e),
            },
        },
        Command::Status => {
            if whisper.is_running().await {
                Event::Partial {
                    text: "Recording in progress".to_string(),
                }
            } else {
                Event::Error {
                    message: "Not recording".to_string(),
                }
            }
        }
    }
}