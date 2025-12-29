use anyhow::{Context, Result};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use tokio::process::Command as TokioCommand;
use tokio::sync::broadcast;

use crate::protocol::{Command, DEFAULT_SOCKET_PATH, Event, SessionState};
use crate::whisper::WhisperProcess;

#[cfg(feature = "tray")]
use crate::tray;

pub async fn run_daemon() -> Result<()> {
    let socket_path = PathBuf::from(DEFAULT_SOCKET_PATH);

    if socket_path.exists() {
        std::fs::remove_file(&socket_path).context("Failed to remove existing socket")?;
    }

    // Start dotoold daemon
    let mut dotoold = TokioCommand::new("dotoold")
        .spawn()
        .context("Failed to spawn dotoold daemon")?;

    eprintln!(
        "Started dotoold daemon (pid: {})",
        dotoold.id().unwrap_or(0)
    );

    let listener = UnixListener::bind(&socket_path).context("Failed to bind Unix socket")?;

    let (status_tx, _) = broadcast::channel::<SessionState>(16);
    let (shutdown_tx, mut shutdown_rx) = tokio::sync::mpsc::channel::<()>(1);
    let whisper = Arc::new(WhisperProcess::new(status_tx.clone()));

    eprintln!("Daemon listening on {}", socket_path.display());

    #[cfg(feature = "tray")]
    tokio::spawn(async {
        // Small delay to ensure daemon socket is ready
        tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;
        if let Err(e) = tray::spawn_tray().await {
            eprintln!("Tray error: {}", e);
        }
    });

    loop {
        tokio::select! {
            accept_result = listener.accept() => {
                match accept_result {
                    Ok((stream, _addr)) => {
                        let whisper_clone = Arc::clone(&whisper);
                        let status_rx = status_tx.subscribe();
                        let shutdown_tx_clone = shutdown_tx.clone();

                        tokio::spawn(async move {
                            if let Err(e) = handle_client(stream, whisper_clone, status_rx, shutdown_tx_clone).await {
                                eprintln!("Client error: {}", e);
                            }
                        });
                    }
                    Err(e) => {
                        eprintln!("Accept error: {}", e);
                    }
                }
            }
            _ = shutdown_rx.recv() => {
                eprintln!("Daemon shutting down");
                break;
            }
        }
    }

    // Clean up dotoold daemon
    eprintln!("Stopping dotoold daemon");
    dotoold.start_kill().ok();
    let _ = dotoold.wait().await;

    Ok(())
}

async fn handle_client(
    stream: UnixStream,
    whisper: Arc<WhisperProcess>,
    mut status_rx: broadcast::Receiver<SessionState>,
    shutdown_tx: tokio::sync::mpsc::Sender<()>,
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
                // Send current state immediately
                let current_state = whisper.get_status().await;
                let state_json = serde_json::to_string(&current_state)?;
                if writer.write_all(state_json.as_bytes()).await.is_err() {
                    return Ok(());
                }
                if writer.write_all(b"\n").await.is_err() {
                    return Ok(());
                }

                // Stream status updates
                loop {
                    match status_rx.recv().await {
                        Ok(state) => {
                            let state_json = serde_json::to_string(&state)?;
                            if writer.write_all(state_json.as_bytes()).await.is_err() {
                                return Ok(());
                            }
                            if writer.write_all(b"\n").await.is_err() {
                                return Ok(());
                            }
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
            Ok(Command::Kill) => {
                let response = Event::Killed;
                let response_json = serde_json::to_string(&response)?;
                writer.write_all(response_json.as_bytes()).await?;
                writer.write_all(b"\n").await?;
                let _ = shutdown_tx.send(()).await;
                return Ok(());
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
        Command::Status => unreachable!("Status handled in handle_client"),
        Command::Kill => unreachable!("Kill handled in handle_client"),
    }
}
