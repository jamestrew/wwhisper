# Systray Integration Implementation Guide

## Current Status

Systray integrated into main daemon using `ksni` (StatusNotifier):
- Automatically spawns when daemon starts
- Connects to daemon via internal Unix socket
- Displays context menu (Start/Stop Recording, Quit Daemon)
- Updates icon and tooltip based on session state
- Lightweight: only requires dbus (no GTK/cairo)

## Architecture

```
wwhisper daemon
├── Spawns Unix socket listener
├── Spawns tray (feature-gated, optional)
│   ├── Connects back to daemon socket
│   ├── Subscribes to status updates
│   └── Sends commands via socket
└── Handles client connections
```

## System Requirements

**Dependencies:** Only `dbus` (much lighter than GTK)

```bash
# NixOS
nix-shell -p pkg-config dbus

# Ubuntu/Debian
apt install pkg-config libdbus-1-dev

# Fedora
dnf install pkgconf dbus-devel

# Arch
pacman -S pkgconf dbus
```

**Desktop Environment:** Requires StatusNotifier/AppIndicator support
- ✓ KDE Plasma
- ✓ GNOME (with AppIndicator extension)
- ✓ XFCE, MATE, Cinnamon
- ✗ Legacy X11 system tray (not supported by ksni)

**Disable tray:** Build without tray feature if DE incompatible
```bash
cargo build --no-default-features
```

## Implementation Details

### Icon Mapping (Uses freedesktop icon theme)
```rust
SessionState::Idle         -> "microphone-sensitivity-muted"
SessionState::Recording    -> "microphone-sensitivity-high" 
SessionState::Transcribing -> "document-edit"
SessionState::Outputting   -> "input-keyboard"
```

Icons automatically match your system theme. No asset files needed!

### Event Flow
1. User clicks "Start Recording" in tray menu
2. Tray sends `{"cmd":"start"}` to daemon socket
3. Daemon responds with `{"type":"status","state":"recording"}`
4. Tray updates icon to red + tooltip "Recording"
5. Repeat for Stop/Idle states

### Files Modified/Created
```
Cargo.toml               # Added ksni dep + tray feature
src/
├── lib.rs              # Added tray module export
├── tray/
│   └── mod.rs          # NEW: Systray implementation (ksni)
└── daemon/
    └── server.rs       # Spawns tray on daemon start
```

## Setup & Testing

### 1. Install dbus Development Libraries
```bash
# NixOS - add to flake.nix or shell.nix
nix-shell -p pkg-config dbus
```

### 2. Build with Tray Support (default)
```bash
cargo build --release
```

Or build without tray:
```bash
cargo build --release --no-default-features
```

### 3. Test Integration
```bash
# Start daemon (tray spawns automatically)
wwhisper daemon

# Tray icon should appear in system tray
# Right-click icon:
#   - Start Recording (initiates recording)
#   - Stop Recording (stops & injects transcript)
#   - Quit Daemon (shuts down daemon + tray)
```

## Future Enhancements

### Menu Items
**Current:** Start Recording / Stop Recording / Quit Daemon

**Could add:**
- Show Last Transcript (copy to clipboard)
- Open Config File
- View Logs
- Select Audio Device
- Choose Model

### Notifications
**Possible additions:**
- Desktop notification on transcription complete
- Show transcript preview in notification
- Error notifications (daemon connection issues)

### Status Display
**Current:** Icon + tooltip show state

**Could enhance:**
- Display recording duration in tooltip
- Show process info for debugging
- Progress indicator during transcription

## Troubleshooting

### Tray Icon Not Appearing
- **GNOME:** Install AppIndicator extension (`gnome-shell-extension-appindicator`)
- **Check DE support:** KDE/XFCE/MATE work out of box
- **Verify dbus:** `systemctl --user status dbus`
- **Build issue:** Try `cargo build --no-default-features` to disable tray

### Daemon Connection Fails
- Ensure daemon is running: `wwhisper daemon`
- Check socket exists: `ls -la /tmp/wwhisper.sock`
- Test connection: `echo '{"cmd":"status"}' | nc -U /tmp/wwhisper.sock`

### Build Errors
- **libdbus-sys error:** Install dbus dev libs (see System Requirements)
- **pkg-config not found:** Install `pkg-config` or `pkgconf`

## Summary

**✓ Implementation complete** - tray integrated into daemon
- Spawns automatically when `wwhisper daemon` starts
- Lightweight (only dbus dependency)
- Uses system theme icons
- Feature-gated (can disable with `--no-default-features`)

**Architecture benefits:**
- No separate binary needed
- Reuses existing protocol
- Clean separation via features
- Follows event-driven design