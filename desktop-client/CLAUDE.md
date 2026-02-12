# desktop-client/ — Cross-Platform Desktop Chat Client

## Current Status: 0% — Not Started
- Directory created, no implementation yet
- Planned after web-client is functional

## Purpose
Cross-platform desktop messaging client for macOS, Windows, and Linux.
Provides a native-feeling chat experience with system notifications, menu bar integration, and file drag-and-drop.

## Tech Stack Options (TBD)
| Option | Pros | Cons |
|--------|------|------|
| **Tauri + Web** | Reuse web-client code, tiny binary, Rust backend | WebView rendering, less native feel |
| **Tauri + React/Svelte** | Better UI framework, still Rust backend | Adds JS framework dependency |
| **Swift (macOS only)** | True native macOS, same as iOS | macOS only, no cross-platform |
| **Electron** | Proven for chat apps (Slack, Discord) | Heavy memory usage (~200MB) |

**Recommended**: Tauri v2 — wraps web UI in native webview, Rust backend for Protobuf/WebSocket, cross-platform, small binary (~10MB vs Electron's 200MB).

## Features (Same as Web Client + Desktop Extras)
1. All web-client features (auth, chat, groups, media, search)
2. **System notifications**: OS-native push notifications
3. **Menu bar / system tray**: Unread badge, quick reply
4. **File drag-and-drop**: Drop files to send as attachments
5. **Keyboard shortcuts**: Cmd+K search, Cmd+N new chat, etc.
6. **Auto-update**: Check for updates on launch

## Architecture (Tauri)
```
desktop-client/
├── src-tauri/          ← Rust backend (Tauri commands, WebSocket, Protobuf)
│   ├── src/main.rs
│   ├── Cargo.toml
│   └── tauri.conf.json
├── src/                ← Web frontend (reuse from web-client or new framework)
│   ├── index.html
│   ├── css/
│   └── js/
├── CLAUDE.md           ← This file
└── package.json
```

## Build Commands (Tauri)
```bash
# Dev
cd desktop-client && cargo tauri dev

# Build
cd desktop-client && cargo tauri build

# Output: .dmg (macOS), .msi (Windows), .AppImage (Linux)
```

## IMPORTANT
- Build after web-client is working (share UI code where possible)
- Tauri v2 supports iOS and Android too (potential mobile path)
- Rust backend in Tauri can share code with server crates (Protobuf types)
