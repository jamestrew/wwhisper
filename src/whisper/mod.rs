mod process;

pub use process::WhisperProcess;

pub const DEFAULT_MODEL_PATH: &str = "~/.local/share/whisper/models/ggml-base.en.bin";
pub const DEFAULT_OUTPUT_PATH: &str = "/tmp/wwhisper-output.txt";
