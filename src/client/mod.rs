use anyhow::{Context, Result};
use std::path::PathBuf;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;

use crate::protocol::{Command, Event, SessionState, DEFAULT_SOCKET_PATH};

pub async fn send_command(cmd: Command) -> Result<Event> {
    let socket_path = PathBuf::from(DEFAULT_SOCKET_PATH);
    let mut stream = UnixStream::connect(&socket_path)
        .await
        .context("Failed to connect to daemon socket. Is the daemon running?")?;

    let cmd_json = serde_json::to_string(&cmd)?;
    stream.write_all(cmd_json.as_bytes()).await?;
    stream.write_all(b"\n").await?;

    let (reader, _writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let mut line = String::new();

    reader.read_line(&mut line).await?;
    let event: Event = serde_json::from_str(line.trim())
        .context("Failed to parse daemon response")?;

    Ok(event)
}

pub async fn stream_status() -> Result<()> {
    let socket_path = PathBuf::from(DEFAULT_SOCKET_PATH);
    let mut stream = UnixStream::connect(&socket_path)
        .await
        .context("Failed to connect to daemon socket. Is the daemon running?")?;

    let cmd = Command::Status;
    let cmd_json = serde_json::to_string(&cmd)?;
    stream.write_all(cmd_json.as_bytes()).await?;
    stream.write_all(b"\n").await?;

    let (reader, _writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let mut line = String::new();

    while reader.read_line(&mut line).await? > 0 {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            line.clear();
            continue;
        }

        let state: SessionState = serde_json::from_str(trimmed)
            .context("Failed to parse status update")?;
        let state_json = serde_json::to_string(&state)?;
        println!("{}", state_json);

        line.clear();
    }

    Ok(())
}