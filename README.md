# wwhisper

Wayland friendly AI speech-to-text powered by whisper.cpp.
All local.

## Must haves

- something that's usable via a global keybind in wayland (I'm using hyprland)
- transcription is automatically inputted into the current text input without polluting the clipboard

## Wants/lower priority

- preferrable a "hold" keybind if possible
- some sort of event emitter so window managers/statusbars can hook into activity
- configuration flexibility, model downloading, etc

## Proposed architecture

- Single CLI `wwhisper` with subcommands:
  - `daemon`: run a small Rust daemon that keeps the mic and model warm, listens on a unix socket, and emits JSONL events for status bars/window manager hooks.
  - `start`: ask the daemon to start streaming audio to whisper.cpp (push-to-talk friendly).
  - `stop`: stop streaming and inject the final transcript into the focused surface.
- Input injection: use Wayland virtual keyboard protocol (via smithay-client-toolkit or winit) to type the transcript directly into the focused surface. Fallback: `wtype` (wlroots/Hyprland supports virtual-keyboard) or `ydotool` (uinput, needs caps/udev rule).
- Audio path: daemon captures from default PipeWire source; optionally select source in config.
- Models: use whisper.cpp ggml/gguf models on disk, download helper in CLI (no network if you prefetch). Start with `base.en` for speed, expose config for others.
- Push-to-talk: bind Hyprland to `wwhisper start` on press and `wwhisper stop` on release.

## Flow sketch

1) `wwhisper daemon` starts on login, loads model once.
2) Hyprland binds a key to `wwhisper start` on press.
3) CLI asks daemon to start a session; daemon streams frames to whisper.cpp, emits partial/final transcripts.
4) On final transcript, daemon injects text into the focused surface and emits an event line (for status bar).
5) `wwhisper stop` or key release ends the session.

## TODO / milestones

- probably need some sort of server just waiting for commands
- commands to be exposed via a cli
    otherwise stuck doing this sort of thing

    ```
    bind = $mainMod, R, exec, pkill -USR2 -n handy
    ```

- spike: call whisper.cpp from Rust (cbindgen bindings or shell to `whisper-stream`) and measure latency with `base.en`.
- design unix socket protocol (JSON): `{cmd:"start"}`, `{cmd:"stop"}`, `{cmd:"status"}` and event schema.
- implement input injection via virtual keyboard; keep `wtype` as a fallback flag.
- write Hyprland keybind examples for push-to-talk and toggle modes (`bind = $mod, V, exec, wwhisper start` and `bindr = $mod, V, exec, wwhisper stop`).
- add config file (toml/yaml) for model path, device, VAD params, hotwording flag.
- tests: unit tests for protocol parsing; integration test that mocks socket and emits events.

## Questions (answers)

- what the fuck is whisper.cpp
  - An open-source C/C++ implementation of OpenAI Whisper for local CPU/GPU inference. It exposes a CLI (`main`/`stream`) and a C API you can call from Rust via FFI.
- what server?
  - A lightweight daemon (`wwhisperd`) that keeps the model in memory, captures audio, and exposes a unix-socket control plane plus event stream.
- can I send commands to the server via cli via a global keybind in hyprland?
  - Yes. Bind Hyprland keys to `wwhisperctl start --push-to-talk` and `wwhisperctl stop` (or one-shot toggle). Hyprland `bind`/`bindr` executes the CLI; the CLI talks to the socket.
- how to emit transcription to input field automatically? look into wtype or dotool
  - Preferred: implement Wayland virtual-keyboard injection inside the daemon (Hyprland supports it). Fallbacks: `wtype` (wlroots tool) or `ydotool` (uinput; needs `CAP_SYS_ADMIN` or udev rule). Avoid clipboard by typing characters directly.

the whisper command itself can be something like this

```
whisper-stream \
    -m "$HOME/.local/share/whisper/models/ggml-base.en.bin" \
    -t 8 \
    --step 20000 \
    --length 25000 \
    --vad-thold 0.60 \
    -f /tmp/whisper-stream.txt \
    -l en
```
