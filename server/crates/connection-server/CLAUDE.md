# server/crates/connection-server/ — WebSocket Connection Manager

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
- Track connection state → publish presence events to Redis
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
                    │                     │ ───→ Redis
                    │  on connect/disc:   │      (presence update)
                    │    update presence  │
                    └─────────────────────┘
```

## Connection Lifecycle
```
1. Client connects: WS upgrade + JWT auth
2. Server registers: user_id → ws_sender in DashMap
3. Server publishes: PRESENCE_ONLINE to Redis
4. Server subscribes: Kafka partition for this server_id
5. Client sends message: Protobuf Envelope → validate → Kafka(messages.inbound)
6. Client receives: Kafka(messages.outbound.{server_id}) → find ws_sender → send
7. Client disconnects: remove from DashMap → PRESENCE_OFFLINE to Redis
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
