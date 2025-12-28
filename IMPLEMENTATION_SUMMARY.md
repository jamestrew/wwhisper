# Systray Integration - Implementation Summary

## What Was Built

Systray integration for wwhisper using `ksni` (StatusNotifier protocol).

## Key Features

✓ **Auto-spawns with daemon** - No separate binary needed
✓ **Lightweight** - Only requires dbus (no GTK/cairo)  
✓ **System theme icons** - Uses freedesktop icon names
✓ **Feature-gated** - Can disable with `--no-default-features`
✓ **Interactive menu** - Start/Stop recording, Quit daemon
✓ **Click to toggle** - Left-click icon toggles recording state

## Architecture Changes

### Before
```
wwhisper (single binary)
└── CLI commands → daemon via socket
```

### After
```
wwhisper (binary + lib)
├── lib.rs (exports modules)
│   ├── protocol
│   ├── client
│   ├── daemon
│   ├── whisper
│   └── tray (feature-gated)
└── main.rs (uses lib)
    └── daemon spawns tray automatically
```

## Files Modified

- `Cargo.toml` - Added ksni dep, tray feature
- `flake.nix` - Added pkg-config, dbus
- `src/lib.rs` - Created, exports modules
- `src/main.rs` - Changed to use lib instead of mod
- `src/daemon/server.rs` - Spawns tray on daemon start
- `src/tray/mod.rs` - **NEW** - Systray implementation

## How It Works

1. User runs `wwhisper daemon`
2. Daemon binds Unix socket at `/tmp/wwhisper.sock`
3. Daemon spawns tray in background thread (if feature enabled)
4. Tray connects back to daemon socket as a client
5. Tray subscribes to status updates
6. User interacts with tray → sends commands → daemon processes

## Testing

```bash
# Build with tray (default)
nix develop
cargo build --release

# Run daemon (tray appears automatically)
./target/release/wwhisper daemon

# Tray menu:
# - Start Recording
# - Stop Recording  
# - Quit Daemon

# Or left-click icon to toggle recording
```

## Building Without Tray

```bash
cargo build --release --no-default-features
```

## System Requirements

**Must have:**
- dbus development libraries
- pkg-config

**NixOS:**
Already in flake.nix

**Ubuntu/Debian:**
```bash
apt install pkg-config libdbus-1-dev
```

**Desktop Environment:**
- ✓ KDE, XFCE, MATE, Cinnamon
- ✓ GNOME (with AppIndicator extension)
- ✗ Legacy X11 tray (not supported)

## Icon Mapping

Uses freedesktop icon theme names:

| State | Icon Name | Typical Appearance |
|-------|-----------|-------------------|
| Idle | `microphone-sensitivity-muted` | Muted mic |
| Recording | `microphone-sensitivity-high` | Active mic |
| Transcribing | `document-edit` | Document with pen |
| Outputting | `input-keyboard` | Keyboard |

Icons automatically match your system theme.

## Code Insights

**Clean separation:** Tray is feature-gated, zero runtime cost when disabled

**Async coordination:** Tray runs in sync thread, communicates with async daemon via channels

**Self-connection:** Tray connects to daemon's own socket, reuses existing protocol

**State synchronization:** Broadcast channel keeps tray in sync with daemon state

## Future Enhancements

See SYSTRAY.md for ideas:
- Desktop notifications on transcript complete
- Show last transcript in menu
- Recording duration display
- Config/logs menu items
