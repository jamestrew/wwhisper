mod daemon;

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
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Daemon => {
            daemon::run_daemon().await?;
        }
        Commands::Start => {
            println!("TODO: send start command to daemon");
        }
        Commands::Stop => {
            println!("TODO: send stop command to daemon");
        }
        Commands::Status => {
            println!("TODO: send status command to daemon");
        }
    }

    Ok(())
}
