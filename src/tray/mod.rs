use crate::protocol::{Command, DEFAULT_SOCKET_PATH, SessionState};
use anyhow::Result;
use ksni::{self, TrayMethods};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::sync::mpsc;

struct WwhisperTray {
    state: SessionState,
    cmd_tx: mpsc::UnboundedSender<Command>,
}

impl ksni::Tray for WwhisperTray {
    fn id(&self) -> String {
        "wwhisper".into()
    }

    fn title(&self) -> String {
        match self.state {
            SessionState::Idle => "wwhisper - Idle".into(),
            SessionState::Recording { .. } => "wwhisper - Recording".into(),
            SessionState::Transcribing { .. } => "wwhisper - Transcribing".into(),
            SessionState::Outputting { .. } => "wwhisper - Typing".into(),
        }
    }

    fn icon_name(&self) -> String {
        match self.state {
            SessionState::Idle => "audio-input-microphone-symbolic",
            SessionState::Recording { .. } => "microphone-sensitivity-high-symbolic",
            SessionState::Transcribing { .. } => "document-edit-symbolic",
            SessionState::Outputting { .. } => "input-keyboard-symbolic",
        }
        .into()
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        if matches!(self.state, SessionState::Idle) {
            let _ = self.cmd_tx.send(Command::Start);
        } else {
            let _ = self.cmd_tx.send(Command::Stop);
        }
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::*;

        let is_recording = !matches!(self.state, SessionState::Idle);

        vec![
            StandardItem {
                label: "Start Recording".into(),
                enabled: !is_recording,
                activate: Box::new(|this: &mut Self| {
                    let _ = this.cmd_tx.send(Command::Start);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Stop Recording".into(),
                enabled: is_recording,
                activate: Box::new(|this: &mut Self| {
                    let _ = this.cmd_tx.send(Command::Stop);
                }),
                ..Default::default()
            }
            .into(),
            ksni::MenuItem::Separator,
            StandardItem {
                label: "Quit Daemon".into(),
                activate: Box::new(|this: &mut Self| {
                    let _ = this.cmd_tx.send(Command::Kill);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }
}

pub async fn spawn_tray() -> Result<()> {
    let status_stream = UnixStream::connect(DEFAULT_SOCKET_PATH).await?;
    let (read_half, mut write_half) = status_stream.into_split();

    let status_cmd = serde_json::to_string(&Command::Status)?;
    write_half.write_all(status_cmd.as_bytes()).await?;
    write_half.write_all(b"\n").await?;

    // Channel for sending commands from tray to daemon
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel();

    let tray = WwhisperTray {
        state: SessionState::Idle,
        cmd_tx,
    };

    let handle = tray.spawn().await?;

    // Status update listener
    tokio::spawn(async move {
        let mut reader = BufReader::new(read_half);
        let mut line = String::new();

        loop {
            line.clear();
            if reader.read_line(&mut line).await.unwrap_or(0) == 0 {
                break;
            }

            if let Ok(session_state) = serde_json::from_str::<SessionState>(&line) {
                handle.update(|tray| tray.state = session_state).await;
            }
        }
    });

    // Command sender (opens new connection per command)
    tokio::spawn(async move {
        while let Some(cmd) = cmd_rx.recv().await {
            if let Ok(mut stream) = UnixStream::connect(DEFAULT_SOCKET_PATH).await
                && let Ok(json) = serde_json::to_string(&cmd)
            {
                let _ = stream.write_all(json.as_bytes()).await;
                let _ = stream.write_all(b"\n").await;
            }
        }
    });

    std::future::pending::<()>().await;
    Ok(())
}
