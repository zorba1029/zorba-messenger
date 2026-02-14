# server/crates/presence-service/ — Presence & Typing Indicators

## Current Status: 95% — Standalone Binary + HTTP API
- **Standalone binary** (`presence-server`) running on port 9093
- Presence set/get/delete in Redis works (online, offline, last_seen)
- **Redis Pub/Sub fan-out**: `set_online()` and `set_offline()` publish to `presence:updates` channel
- Connection-server calls presence-server via HTTP for write operations (online/offline/heartbeat)
- Connection-server subscribes to `presence:updates` Redis Pub/Sub directly for fan-out
- Typing indicator rate limiting works (1 per second per user per conversation)
- Batch presence query via HTTP
- No unit tests (P2)
- Batch presence query is sequential `HGET` calls — should use `MGET` or pipeline (P2)

### What Exists
- `lib.rs`: PresenceService struct + module exports (presence, typing, query, routes)
- `main.rs`: Axum HTTP server — loads config, creates PresenceService, binds port 9093
- `routes.rs`: 8 HTTP endpoints with JSON request/response, UUID validation, error handling
- `presence.rs`: set_online, set_offline, get_presence, get_user_server, refresh_presence — all with Pub/Sub publish
- `typing.rs`: start/stop typing with rate limiting (Redis SETEX + check)
- `query.rs`: Batch presence queries
- Redis key patterns centralized in `common::redis_keys` — no inline format strings

### HTTP API Endpoints
```
POST /presence/online     { user_id, server_id, device_id } → 200 OK
POST /presence/offline    { user_id }                       → 200 OK
POST /presence/heartbeat  { user_id }                       → 200 OK
GET  /presence/{user_id}  →  PresenceStatus JSON
POST /presence/batch      { user_ids: Vec<String> }         → Vec<BatchEntry> JSON
POST /typing/start        { conversation_id, user_id }      → 200 OK
POST /typing/stop         { conversation_id, user_id }      → 200 OK
GET  /health              → 200 OK
```

### Running
```bash
# Default: reads config, uses PRESENCE_PORT env or config.presence.port (default 9093)
cargo run --bin presence-server

# Override port via env
PRESENCE_PORT=9093 cargo run --bin presence-server
```

### Remaining
1. Typing indicator Pub/Sub fan-out (same pattern as presence)
2. Add unit tests for presence and typing
3. Batch presence queries with MGET/pipeline

## Purpose
Tracks user online/offline status, last seen time, and typing indicators. All data in Redis (ephemeral by nature). Runs as a standalone HTTP service that connection-server and other services call via HTTP.

## Data Model (Redis)
```
# Presence: user online status + which server they're on
presence:{user_id} → HASH {
  status: "online" | "offline",
  server_id: "conn-server-pod-xyz",
  last_seen: 1707600000000,  // unix ms
  device_id: "device-uuid"
}
TTL: 5 minutes (auto-expire if no heartbeat)

# Typing indicator
typing:{conversation_id}:{user_id} → "1"
TTL: 5 seconds (auto-expire)

# User's server lookup (for message routing)
user_server:{user_id} → "conn-server-pod-xyz"
TTL: 5 minutes (refreshed by heartbeat)
```

## Flows

### Online/Offline
```
Connection Server connects user:
  → HTTP POST /presence/online to presence-server
  → presence-server writes Redis HASH + STRING + publishes to Pub/Sub

Connection Server disconnects user:
  → HTTP POST /presence/offline to presence-server
  → presence-server deletes Redis keys + sets last_seen + publishes to Pub/Sub

Heartbeat (every 2 minutes):
  → HTTP POST /presence/heartbeat to presence-server
  → presence-server refreshes TTLs on Redis keys
```

### Typing Indicator
```
Client sends TYPING_START:
  → Redis SETEX typing:{conv_id}:{user_id} 5 "1"
  → Broadcast to other conversation members (exclude sender)
  → Do NOT persist, do NOT use Kafka — fan out directly via Redis Pub/Sub

Client sends TYPING_STOP or 5s expires:
  → Broadcast TYPING_STOP to other members
```

### Presence Query (for contact list)
```
Client requests presence for user_ids [A, B, C]:
  → HTTP POST /presence/batch to presence-server
  → presence-server queries Redis HGET for each user
  → Returns status + last_seen for each
```

## Redis Pub/Sub for Presence Fan-out
Typing and presence changes use Redis Pub/Sub (NOT Kafka) because:
- Ultra low latency needed (<50ms)
- Ephemeral data, no persistence needed
- High frequency (typing updates every keystroke)

```
Channel: presence:updates
Message: "{user_id}:online:{timestamp}" or "{user_id}:offline:{timestamp}"
```

Connection-server subscribes to `presence:updates` directly via Redis and broadcasts to connected clients.

## Dependencies
```toml
[dependencies]
messenger-common = { path = "../common" }
redis = { workspace = true }
tokio = { workspace = true }
axum = { workspace = true }
serde = { workspace = true }
serde_json = { workspace = true }
uuid = { workspace = true }
tracing = { workspace = true }
tracing-subscriber = { workspace = true }
tower-http = { workspace = true }
thiserror = { workspace = true }
anyhow = { workspace = true }
chrono = { workspace = true }
```

## IMPORTANT
- Typing indicators are fire-and-forget — NO Kafka, NO ScyllaDB
- Presence TTL is the safety net — if a server crashes, users auto-expire to offline
- NEVER expose exact "last seen" to blocked users
- Rate limit typing events: max 1 per second per user per conversation
- Connection-server calls presence-server via HTTP (reqwest) — not as a linked library
