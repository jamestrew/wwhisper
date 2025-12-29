# wwhisper

Wayland friendly AI speech-to-text powered by whisper.cpp.
All local.

## Must haves

- [x] something that's usable via a global keybind in wayland (I'm using hyprland)
- [x] transcription is automatically inputted into the current text input without polluting the clipboard

## Wants/lower priority

- [x] preferrable a "hold" keybind if possible
- [x] some sort of event emitter so window managers/statusbars can hook into activity
- [ ] configuration flexibility, model downloading, etc
- [ ] systray integration (done - see SYSTRAY.md)
- [ ] model downloading
- [ ] user readme
- [ ] polish & publish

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

- [x] daemon server waiting for commands via unix socket
- [x] cli subcommands (start/stop/status) talking to daemon
- [x] unix socket protocol design (JSONL): `{cmd:"start"}`, events
- [x] **whisper.cpp integration** (current)
- [x] implement input injection via virtual keyboard; keep `wtype` as a fallback flag.
- [x] write Hyprland keybind examples for push-to-talk and toggle modes (`bind = $mod, V, exec, wwhisper start` and `bindr = $mod, V, exec, wwhisper stop`).
- [ ] add config file (toml/yaml) for model path, device, VAD params, hotwording flag.
- [ ] tests: unit tests for protocol parsing; integration test that mocks socket and emits events.

## BUGS

- if no audio is recorded, we get `[BLANK_AUDIO]\n` in the output text
- wtype does not seem to work reliably. Inside the terminal, we tend to lose characters after a certain length. And inside Discord, we get no spaces.
    eg in the terminal:
    ```
    ❯ cat /tmp/wwhisper-output.txt -p
     Inside the terminal, we tend to lose characters after a certain length. And inside Discord, we get no spaces.
    wwhisper  HEAD (52520ed) !1 is 󰏗 v0.1.0 via  v1.84.1 via  impure (nix-shell-env)
    ❯ cat /tmp/wwhisper-output.txt | wtype -
     Inside the terminal, we tend to lose characters after a certain length. And inside Discord, we get no saces.⏎
    ```
    - switch to `dotool`, doesn't have this issue -> need to prepend "type" to the output text or better yet figure out a proper way to just pipe a file into dotool
    read `man dotool`
        - better yet use `dotoold` (dotool daemon) and `dotoolc` (dotool client)
    - just looking at the dotool source code, how hard is it even to simulate input? esp for our usecase, we only need to support like ascii/utf8
- tray icon/title not updating with status changes.

## whisper.cpp integration plan

**Approach:** Spawn `whisper-stream` CLI as subprocess (simpler than FFI)

**Module structure:**

```
src/whisper/
  mod.rs          - pub use, model path constant
  process.rs      - spawn/manage whisper-stream subprocess
```

**How it works:**

- `whisper-stream` handles both audio capture AND transcription
- We spawn it as a subprocess on `Start` command
- It writes transcripts to a file (`-f /tmp/wwhisper-output.txt`)
- We tail/read the file for results
- Kill process on `Stop`, return final transcript

**No additional Rust dependencies needed** - just spawn `whisper-stream` via `tokio::process::Command`

**Integration flow:**

1. `handle_command(Start)`: spawn `whisper-stream` subprocess with args
2. Process captures mic automatically, writes transcripts to file
3. `handle_command(Stop)`: kill subprocess, read final transcript from file
4. Return transcript via `Event::Stopped`

**Command template:**

```bash
whisper-stream \
    -m "$HOME/.local/share/whisper/models/ggml-base.en.bin" \
    -t 8 \
    --step 20000 \
    --length 25000 \
    --vad-thold 0.60 \
    -f /tmp/wwhisper-output.txt \
    -l en
```

**Concurrent sessions:**

- New `Start` kills previous subprocess, starts fresh
- Implementation: `Arc<Mutex<Option<Child>>>` in daemon state

**Future notes:**

- TODO: tail output file for `Event::Partial` during streaming
- TODO: make model path and whisper args configurable via config file
- TODO: handle concurrent Start commands more gracefully (queue/error)
