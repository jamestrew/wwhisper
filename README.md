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
- [ ] basic systray integration
- [ ] model downloading
- [ ] user readme
- [ ] polish & publish?

## Proposed architecture

- Single CLI `wwhisper` with subcommands:
  - `daemon`: run a small Rust daemon that keeps the mic and model warm, listens on a unix socket, and emits JSONL events for status bars/window manager hooks.
  - `start`: ask the daemon to start streaming audio to whisper.cpp (push-to-talk friendly).
  - `stop`: stop streaming and inject the final transcript into the focused surface.
- Input injection: use Wayland virtual keyboard protocol (via smithay-client-toolkit or winit) to type the transcript directly into the focused surface. Fallback: `wtype` (wlroots/Hyprland supports virtual-keyboard) or `ydotool` (uinput, needs caps/udev rule).
- Audio path: daemon captures from default PipeWire source; optionally select source in config.
- Models: use whisper.cpp ggml/gguf models on disk, download helper in CLI (no network if you prefetch). Start with `base.en` for speed, expose config for others.
- Push-to-talk: bind Hyprland to `wwhisper start` on press and `wwhisper stop` on release.

## BUGS

nothing super obvious so far
