# Connection Server — Implementation Notes

## What Was Built
- **server.rs**: ConnectionServer with DashMap<UserId, WsSender>, Kafka producer/consumer, Redis presence, graceful shutdown (SIGTERM)
- **ws.rs**: WebSocket upgrade handler, binary frames, per-connection Tokio tasks (send, recv, keepalive), message forwarding to Kafka
- **kafka.rs**: Producer to messages.inbound, consumer from messages.outbound.{server_id}, message delivery to connected users
- **presence.rs**: Redis presence tracking (set_online, set_offline, refresh, heartbeat loop every 2min)
- **keepalive.rs**: Ping every 30s

## Critical Issues (P0)

### 1. Recipient Routing Bug
**File**: `kafka.rs:98-104`
Uses `sender_id` as `recipient_id` — messages route back to sender instead of actual recipients.
**Fix**: Use the actual recipient_id from the envelope or message routing metadata.

### 2. No Real JWT Authentication
**File**: `ws.rs:119-146`
Just reads `sender_id` from the first envelope. No JWT token validation. Any client can impersonate any user.
**Fix**: Require JWT token in WS upgrade query param or first message, validate with auth-service's jwt module.

### 3. unwrap/expect in Production Code
- `main.rs:41` — `.expect("Invalid server address")`
- `server.rs:131` — `.expect("failed to install Ctrl+C handler")`
- `server.rs:137` — `.expect("failed to install SIGTERM handler")`
**Fix**: Replace with proper error handling using `?` operator.

## Moderate Issues

### 4. Pong Detection Not Implemented
**File**: `keepalive.rs:29-30`
Sends ping but never verifies pong receipt. Dead connections not detected by timeout.

### 5. No Backpressure
Uses `UnboundedSender` (server.rs:15). No channel size limit. Slow consumers can cause memory exhaustion.
**Fix**: Use bounded channel (1000 msgs), drop typing indicators first when full.

### 6. No Connection Draining on Shutdown
Spec requires GOING_AWAY WebSocket frame before closing. Currently just aborts tasks.

## TODOs
- [ ] P0: Fix recipient routing in kafka.rs (sender_id != recipient_id)
- [ ] P0: Implement real JWT authentication on WS connect
- [ ] P0: Remove unwrap/expect from production code
- [ ] P1: Implement pong detection with 10s timeout
- [ ] P1: Switch to bounded channels with backpressure
- [ ] P2: Send GOING_AWAY frame on graceful shutdown
- [ ] P2: Add Prometheus metrics (connections, messages, latency)
- [ ] P2: Integration tests
