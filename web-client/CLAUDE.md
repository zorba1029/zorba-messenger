# web-client/ — Browser-Based Chat Client

## Current Status: 0% — Not Started
- Directory created, no implementation yet
- Planned as the FIRST client for interactive E2E testing

## Purpose
Lightweight browser-based chat application for testing the backend end-to-end.
This is the fastest path to a "touchable" interactive test — register, login, send messages, see them arrive in real time.

## Tech Stack
- **HTML + CSS + vanilla JavaScript** (no framework — keep it simple for a test client)
- **WebSocket** for real-time messaging (binary frames, Protobuf)
- **Fetch API** for REST calls to api-gateway
- **protobuf.js** for encoding/decoding Protobuf Envelope messages in the browser

## Features (MVP)
1. **Auth flow**: Phone number → OTP → JWT token
2. **Conversation list**: Fetch from GET /api/v1/conversations
3. **1:1 chat**: Create conversation, send/receive text messages via WebSocket
4. **Group chat**: Create group, add members, group messaging
5. **Read receipts**: Show ✓ (sent), ✓✓ (delivered), blue ✓✓ (read)
6. **Typing indicators**: Show "user is typing..." via WebSocket
7. **Presence**: Online/offline status dots
8. **Message actions**: Edit, delete, reactions (emoji picker)
9. **Media upload**: File picker → presigned URL upload → send attachment
10. **Search**: Search messages within conversations

## Architecture
```
Browser
├── index.html          ← Single page app
├── css/style.css       ← Styling
├── js/
│   ├── app.js          ← Main app logic, UI rendering
│   ├── api.js          ← REST API client (fetch wrapper)
│   ├── ws.js           ← WebSocket client (connect, send, receive)
│   ├── proto.js        ← Protobuf encode/decode helpers
│   └── auth.js         ← Auth flow (register, verify, token storage)
├── proto/              ← Compiled protobuf.js definitions
└── CLAUDE.md           ← This file
```

## Connection to Backend
```
REST:      http://localhost:8080/api/v1/*       → api-gateway
WebSocket: ws://localhost:8081/ws               → connection-server
Media:     http://localhost:9000/*              → MinIO (presigned URLs)
```

## How to Run
```bash
# Option 1: Simple HTTP server
cd web-client && python3 -m http.server 3000

# Option 2: Node.js live-reload (if desired)
npx serve web-client -p 3000
```

Then open http://localhost:3000 in the browser.

## Protobuf in Browser
Use protobuf.js to encode/decode binary WebSocket frames:
```javascript
const protobuf = require("protobufjs");
const root = await protobuf.load("proto/messenger/v1/envelope.proto");
const Envelope = root.lookupType("messenger.v1.Envelope");

// Encode
const msg = Envelope.create({ eventId: "...", type: 1, ... });
const buffer = Envelope.encode(msg).finish();
ws.send(buffer);

// Decode
ws.onmessage = (event) => {
  const envelope = Envelope.decode(new Uint8Array(event.data));
};
```

## IMPORTANT
- This is a TEST CLIENT, not production. Keep it simple.
- No bundler (webpack/vite) needed — just static files
- JWT stored in localStorage (acceptable for dev testing)
- Protobuf binary frames on WebSocket, JSON on REST API
