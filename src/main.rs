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
            let event = client::send_command(protocol::Command::Start).await?;
            match event {
                protocol::Event::Started => {
                    eprintln!("Recording started");
                }
                protocol::Event::Error { message } => {
                    eprintln!("Error: {}", message);
                }
                _ => {
                    eprintln!("Unexpected response: {:?}", event);
                }
            }
        }
        Commands::Stop => {
            let event = client::send_command(protocol::Command::Stop).await?;
            match event {
                protocol::Event::Stopped => {
                    eprintln!("Recording stopped");
                }
                protocol::Event::Error { message } => {
                    eprintln!("Error: {}", message);
                }
                _ => {
                    eprintln!("Unexpected response: {:?}", event);
                }
            }
        }
        Commands::Status => {
            client::stream_status().await?;
        }
        Commands::Kill => {
            let event = client::send_command(protocol::Command::Kill).await?;
            match event {
                protocol::Event::Killed => {
                    eprintln!("Daemon killed");
                }
                protocol::Event::Error { message } => {
                    eprintln!("Error: {}", message);
                }
                _ => {
                    eprintln!("Unexpected response: {:?}", event);
                }
            }
        }
    }

    Ok(())
}