use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::sync::broadcast;

use crate::protocol::{Command, DEFAULT_SOCKET_PATH, Event, SessionState};
use crate::whisper::WhisperProcess;

pub async fn run_daemon() -> Result<()> {
    let socket_path = PathBuf::from(DEFAULT_SOCKET_PATH);

    if socket_path.exists() {
        std::fs::remove_file(&socket_path).context("Failed to remove existing socket")?;
    }

    let listener = UnixListener::bind(&socket_path).context("Failed to bind Unix socket")?;

    let (status_tx, _) = broadcast::channel::<SessionState>(16);
    let whisper = Arc::new(WhisperProcess::new(status_tx.clone()));

    eprintln!("Daemon listening on {}", socket_path.display());

    loop {
        match listener.accept().await {
            Ok((stream, _addr)) => {
                let whisper_clone = Arc::clone(&whisper);
                let status_rx = status_tx.subscribe();
                tokio::spawn(async move {
                    if let Err(e) = handle_client(stream, whisper_clone, status_rx).await {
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

async fn handle_client(
    stream: UnixStream,
    whisper: Arc<WhisperProcess>,
    mut status_rx: broadcast::Receiver<SessionState>,
) -> Result<()> {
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
            Ok(Command::Status) => {
                let current_state = whisper.get_status().await;
                let state_json = serde_json::to_string(&current_state)?;
                writer.write_all(state_json.as_bytes()).await?;
                writer.write_all(b"\n").await?;

                loop {
                    match status_rx.recv().await {
                        Ok(state) => {
                            let state_json = serde_json::to_string(&state)?;
                            writer.write_all(state_json.as_bytes()).await?;
                            writer.write_all(b"\n").await?;
                        }
                        Err(broadcast::error::RecvError::Lagged(_)) => {
                            continue;
                        }
                        Err(broadcast::error::RecvError::Closed) => {
                            break;
                        }
                    }
                }
                break;
            }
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
            Ok(_) => Event::Stopped,
            Err(e) => Event::Error {
                message: format!("Failed to stop whisper: {}", e),
            },
        },
        Command::Status => Event::Status(whisper.get_status().await),
    }
}