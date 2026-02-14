# server/crates/connection-server/ — WebSocket Connection Manager

## Current Status: 95% — All P1 Fixed, Missing SYNC_REQUEST
- WebSocket accept + Kafka produce/consume pipeline works
- Kafka consumer uses message key (recipient_id) for routing
- **JWT authentication on WS connect**: client sends JWT as first Text frame, server validates and extracts UserId from claims
- **Bounded channels** (capacity 1000) with backpressure — `try_send()` in kafka.rs and keepalive.rs
- **Pong detection**: AtomicBool flag shared between keepalive and recv tasks; dead connections detected
- **No `expect()`/`unwrap()`** in production code — all replaced with `?` or graceful error handling
- **Presence via HTTP**: calls presence-server (port 9093) via reqwest for online/offline/heartbeat
- **Presence Pub/Sub**: subscribes to `presence:updates` Redis channel, broadcasts to connected clients
- Binary crate (has `main.rs`) — runs on port 9091

### What Exists
- `main.rs`: Axum server with WebSocket upgrade route
- `ws.rs`: Per-connection WebSocket handler with JWT auth, bounded channels, pong tracking
- `kafka.rs`: Kafka producer (inbound) + consumer (outbound) with try_send backpressure
- `server.rs`: `ConnectionServer` struct with DashMap, Kafka clients, Redis; bounded WsSender type
- `keepalive.rs`: Ping/Pong keepalive with dead connection detection via AtomicBool
- `presence.rs`: HTTP client to presence-server (online/offline/heartbeat) + Redis Pub/Sub subscriber for fan-out

## Purpose
The CORE realtime component. Maintains persistent WebSocket connections with clients, routes messages between clients and Kafka, handles online/offline transitions.

## This is the most performance-critical service in the system.
Target: 1M+ concurrent connections per node (Rust/Tokio makes this feasible).

## Responsibilities
- Accept WebSocket upgrades (from API Gateway or direct)
- Authenticate connection via JWT token in first message or query param
- Maintain in-memory map: `UserId → WebSocket sender handle`
- Receive Protobuf Envelopes from clients → publish to Kafka topic `messages.inbound`
- Consume from Kafka topic `messages.outbound.{server_id}` → deliver to connected clients
- If recipient not connected to THIS server → message stays in Kafka for other servers
- Track connection state → publish presence events via HTTP to presence-server
- Handle ping/pong for keepalive (30s interval)
- Graceful connection draining on shutdown (SIGTERM)

## Architecture
```
                    ┌─────────────────────┐
Client ←──WS──→    │  Connection Server   │
                    │                     │
                    │  HashMap<UserId,    │ ←─── Kafka consumer
                    │    WsSender>        │      (messages.outbound.{server_id})
                    │                     │
                    │  on message recv:   │ ───→ Kafka producer
                    │    validate         │      (messages.inbound)
                    │    ack client       │
                    │                     │ ───→ Presence Server (HTTP)
                    │  on connect/disc:   │      (online/offline/heartbeat)
                    │    update presence  │
                    └─────────────────────┘
```

## Connection Lifecycle
```
1. Client connects: WS upgrade + JWT auth
2. Server registers: user_id → ws_sender in DashMap
3. Server publishes: PRESENCE_ONLINE via HTTP to presence-server
4. Server subscribes: Kafka partition for this server_id
5. Client sends message: Protobuf Envelope → validate → Kafka(messages.inbound)
6. Client receives: Kafka(messages.outbound.{server_id}) → find ws_sender → send
7. Client disconnects: remove from DashMap → PRESENCE_OFFLINE via HTTP to presence-server
8. Server shutdown: drain all connections gracefully (send GOING_AWAY frame)
```

## Key Data Structures
```rust
use dashmap::DashMap;
use tokio::sync::mpsc;

struct ConnectionServer {
    // Thread-safe concurrent map — better than RwLock<HashMap>
    connections: Arc<DashMap<UserId, mpsc::UnboundedSender<Vec<u8>>>>,
    server_id: String,  // unique per instance, used for Kafka routing
    kafka_producer: FutureProducer,
    kafka_consumer: StreamConsumer,  // topic: messages.outbound.{server_id}
    redis: redis::aio::MultiplexedConnection,
}
```

## Server ID & Routing
Each connection-server instance has a unique `server_id` (e.g., from K8s pod name).
When MessageRouter knows which server a user is on (via Redis), it publishes to `messages.outbound.{server_id}`.
This enables horizontal scaling — add more connection-server pods.

## Kafka Topics
- **Produce to**: `messages.inbound` — all client messages go here
- **Consume from**: `messages.outbound.{server_id}` — messages targeted at users on this server

## Keepalive
- Server sends WebSocket Ping every 30 seconds
- If no Pong within 10 seconds → close connection
- Client should also send Ping; server responds with Pong

## Backpressure
- Use bounded channels per connection (e.g., 1000 messages)
- If channel full → drop oldest non-critical messages (typing indicators first)
- Log warning if client is slow consumer

## Dependencies
```toml
[dependencies]
common = { path = "../common" }
tokio = { workspace = true }
axum = { workspace = true }
dashmap = "6"
rdkafka = { workspace = true }
redis = { workspace = true }
prost = { workspace = true }
futures = "0.3"
reqwest = { version = "0.12", features = ["json"] }  # HTTP client for presence-server
serde_json = { workspace = true }
```

## Metrics to Expose (Prometheus)
- `ws_connections_active` — gauge
- `ws_messages_received_total` — counter
- `ws_messages_sent_total` — counter
- `ws_connection_duration_seconds` — histogram
- `kafka_produce_latency_seconds` — histogram

## IMPORTANT
- Use `DashMap`, NOT `RwLock<HashMap>` for the connection map
- Each WS connection gets its own Tokio task (lightweight, ~10KB stack)
- NEVER block the Tokio runtime — all I/O must be async
- Handle partial WebSocket frames correctly (use axum's built-in WS support)
- Binary WebSocket frames for Protobuf, NOT text frames
