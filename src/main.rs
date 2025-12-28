mod client;
mod daemon;
mod protocol;
mod whisper;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "wwhisper")]
#[command(about = "Wayland-friendly AI speech-to-text")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Run the daemon that listens on Unix socket
    Daemon,
    /// Start recording and transcription
    Start,
    /// Stop recording and inject transcript
    Stop,
    /// Check daemon status
    Status,
    /// Kill the daemon
    Kill,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Daemon => {
            daemon::run_daemon().await?;
        }
        Commands::Start => {
            client::send_command(protocol::Command::Start).await?;
        }
        Commands::Stop => {
            client::send_command(protocol::Command::Stop).await?;
        }
        Commands::Status => {
            client::stream_status().await?;
        }
        Commands::Kill => {
            client::send_command(protocol::Command::Kill).await?;
        }
    }

    Ok(())
}