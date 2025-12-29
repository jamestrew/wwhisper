use anyhow::{Context, Result};
use nix::sys::signal::{self, Signal};
use nix::unistd::Pid;
use std::sync::Arc;
use tokio::process::{Child, Command};
use tokio::sync::{Mutex, broadcast};

use super::{DEFAULT_MODEL_PATH, DEFAULT_OUTPUT_PATH};
use crate::protocol::SessionState;

#[derive(Debug, Clone)]
enum InternalState {
    Idle,
    Recording { pid: u32 },
    Transcribing { pid: u32 },
    Outputting { chars: usize },
}

pub struct WhisperProcess {
    child: Arc<Mutex<Option<Child>>>,
    state: Arc<Mutex<InternalState>>,
    output_path: String,
    status_tx: broadcast::Sender<SessionState>,
}

impl WhisperProcess {
    pub fn new(status_tx: broadcast::Sender<SessionState>) -> Self {
        Self {
            child: Arc::new(Mutex::new(None)),
            state: Arc::new(Mutex::new(InternalState::Idle)),
            output_path: DEFAULT_OUTPUT_PATH.to_string(),
            status_tx,
        }
    }

    async fn set_state(&self, new_state: InternalState) {
        let mut state_lock = self.state.lock().await;
        *state_lock = new_state.clone();

        let session_state = match &new_state {
            InternalState::Idle => SessionState::Idle,
            InternalState::Recording { pid } => SessionState::Recording { pid: *pid },
            InternalState::Transcribing { pid } => SessionState::Transcribing { pid: *pid },
            InternalState::Outputting { chars } => SessionState::Outputting { chars: *chars },
        };

        let _ = self.status_tx.send(session_state);
    }

    pub async fn start(&self) -> Result<()> {
        let mut child_lock = self.child.lock().await;

        if let Some(existing) = child_lock.take()
            && let Some(pid) = existing.id()
        {
            let pid = Pid::from_raw(pid as i32);
            let _ = signal::kill(pid, Signal::SIGINT);
        }

        if std::path::Path::new(&self.output_path).exists() {
            std::fs::remove_file(&self.output_path)
                .context("Failed to remove previous output file")?;
        }

        let model_path = shellexpand::tilde(DEFAULT_MODEL_PATH);

        let child = Command::new("whisper-stream")
            .arg("-m")
            .arg(model_path.as_ref())
            .arg("-t")
            .arg("8")
            .arg("--step")
            .arg("20000")
            .arg("--length")
            .arg("25000")
            .arg("--vad-thold")
            .arg("0.60")
            .arg("-f")
            .arg(&self.output_path)
            .arg("-l")
            .arg("en")
            .spawn()
            .context("Failed to spawn whisper-stream subprocess")?;

        let pid = child.id().context("Failed to get child process ID")?;
        *child_lock = Some(child);
        drop(child_lock);

        self.set_state(InternalState::Recording { pid }).await;

        Ok(())
    }

    pub async fn stop(&self) -> Result<()> {
        let mut child_lock = self.child.lock().await;

        if let Some(mut child) = child_lock.take() {
            let pid = child.id();

            if let Some(pid_val) = pid {
                drop(child_lock);
                self.set_state(InternalState::Transcribing { pid: pid_val })
                    .await;

                let pid = Pid::from_raw(pid_val as i32);
                signal::kill(pid, Signal::SIGINT)
                    .context("Failed to send SIGINT to whisper-stream subprocess")?;
            }

            child
                .wait()
                .await
                .context("Failed to wait for child process")?;

            if std::path::Path::new(&self.output_path).exists() {
                let content = std::fs::read_to_string(&self.output_path)
                    .context("Failed to read output file")?;
                let chars = content.len();

                if content == "[BLANK_AUDIO]\n" {
                    self.set_state(InternalState::Idle).await;
                    return Ok(());
                }

                self.set_state(InternalState::Outputting { chars }).await;

                let input = format!("type{} ", content);
                let mut child = Command::new("dotoolc")
                    .stdin(std::process::Stdio::piped())
                    .spawn()
                    .context("Failed to spawn dotoolc")?;

                if let Some(mut stdin) = child.stdin.take() {
                    use tokio::io::AsyncWriteExt;
                    stdin
                        .write_all(input.as_bytes())
                        .await
                        .context("Failed to write to dotoolc stdin")?;
                    stdin
                        .flush()
                        .await
                        .context("Failed to flush dotoolc stdin")?;
                }

                let status = child.wait().await.context("Failed to wait for dotoolc")?;
                if !status.success() {
                    anyhow::bail!("dotoolc exited with status: {}", status);
                }

                self.set_state(InternalState::Idle).await;

                return Ok(());
            }
        }

        self.set_state(InternalState::Idle).await;

        Ok(())
    }

    pub async fn get_status(&self) -> SessionState {
        let state = self.state.lock().await;
        match &*state {
            InternalState::Idle => SessionState::Idle,
            InternalState::Recording { pid } => SessionState::Recording { pid: *pid },
            InternalState::Transcribing { pid } => SessionState::Transcribing { pid: *pid },
            InternalState::Outputting { chars } => SessionState::Outputting { chars: *chars },
        }
    }
}
