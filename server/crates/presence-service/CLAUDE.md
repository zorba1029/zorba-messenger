# server/crates/presence-service/ — Presence & Typing Indicators

## Current Status: 60% — Basic CRUD Works, No Fan-out
- Presence set/get/delete in Redis works (online, offline, last_seen)
- Typing indicator rate limiting works (1 per second per user per conversation)
- **Missing**: Redis Pub/Sub fan-out for presence/typing updates to other users (P1)
- No unit tests (P1)
- Batch presence query is sequential `HGET` calls — should use `MGET` or pipeline (P2)
- Library crate (no `main.rs`) — used as a dependency by connection-server

### What Exists
- `lib.rs`: PresenceService struct with Redis connection
- `presence.rs`: set_online, set_offline, get_presence, get_server_for_user
- `typing.rs`: set_typing with rate limiting (Redis SETEX + check)
- Redis key patterns centralized in `common::redis_keys` — no inline format strings

### Must Fix Before Phase 2
1. Implement Redis Pub/Sub: publish presence changes to `presence:{conversation_id}` channel
2. Connection-server must subscribe to channels for active conversations
3. Add unit tests for presence and typing

## Purpose
Tracks user online/offline status, last seen time, and typing indicators. All data in Redis (ephemeral by nature).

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
  → Redis SET presence:{user_id} {status: online, server_id}
  → Redis SET user_server:{user_id} {server_id}
  → Publish PRESENCE_UPDATE to conversation members

Connection Server disconnects user:
  → Redis DEL presence:{user_id}
  → Redis DEL user_server:{user_id}
  → Redis SET last_seen:{user_id} {timestamp}
  → Publish PRESENCE_OFFLINE to conversation members

Heartbeat (every 2 minutes):
  → Redis EXPIRE presence:{user_id} 300
  → Redis EXPIRE user_server:{user_id} 300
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
  → Redis MGET presence:{A} presence:{B} presence:{C}
  → Return status + last_seen for each
```

## Redis Pub/Sub for Presence Fan-out
Typing and presence changes use Redis Pub/Sub (NOT Kafka) because:
- Ultra low latency needed (<50ms)
- Ephemeral data, no persistence needed
- High frequency (typing updates every keystroke)

```
Channel: presence:{conversation_id}
Message: Protobuf PresenceUpdate
```

Each connection-server subscribes to channels for conversations its users are in.

## Dependencies
```toml
[dependencies]
common = { path = "../common" }
redis = { workspace = true }
tokio = { workspace = true }
prost = { workspace = true }
```

## IMPORTANT
- Typing indicators are fire-and-forget — NO Kafka, NO ScyllaDB
- Presence TTL is the safety net — if a server crashes, users auto-expire to offline
- NEVER expose exact "last seen" to blocked users
- Rate limit typing events: max 1 per second per user per conversation
