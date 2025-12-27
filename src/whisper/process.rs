use anyhow::{Context, Result};
use nix::sys::signal::{self, Signal};
use nix::unistd::Pid;
use std::sync::Arc;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use super::{DEFAULT_MODEL_PATH, DEFAULT_OUTPUT_PATH};

pub struct WhisperProcess {
    child: Arc<Mutex<Option<Child>>>,
    output_path: String,
}

impl WhisperProcess {
    pub fn new() -> Self {
        Self {
            child: Arc::new(Mutex::new(None)),
            output_path: DEFAULT_OUTPUT_PATH.to_string(),
        }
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

        *child_lock = Some(child);

        Ok(())
    }

    pub async fn stop(&self) -> Result<()> {
        let mut child_lock = self.child.lock().await;

        if let Some(mut child) = child_lock.take() {
            if let Some(pid) = child.id() {
                let pid = Pid::from_raw(pid as i32);
                signal::kill(pid, Signal::SIGINT)
                    .context("Failed to send SIGINT to whisper-stream subprocess")?;
            }

            child
                .wait()
                .await
                .context("Failed to wait for child process")?;

            if std::path::Path::new(&self.output_path).exists() {
                let output = Command::new("sh")
                    .arg("-c")
                    .arg(format!("cat {} | wtype -", &self.output_path))
                    .output()
                    .await
                    .context("Failed to inject text via wtype")?;

                if !output.status.success() {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    anyhow::bail!("wtype failed: {}", stderr);
                }

                return Ok(());
            }
        }

        Ok(())
    }

    pub async fn is_running(&self) -> bool {
        self.child.lock().await.is_some()
    }
}
