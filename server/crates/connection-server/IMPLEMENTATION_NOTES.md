# Connection Server — Implementation Notes

## What Was Built
- **main.rs**: Axum server with WebSocket upgrade route on port 8081
- **server.rs**: ConnectionServer with DashMap<UserId, WsSender> (bounded mpsc::Sender), Kafka producer/consumer, Redis presence, graceful shutdown (SIGTERM)
- **ws.rs**: WebSocket upgrade handler, JWT authentication on connect (first Text frame), binary frames for Protobuf, per-connection Tokio tasks (send, recv, keepalive), message forwarding to Kafka
- **kafka.rs**: Producer to messages.inbound, consumer from messages.outbound.{server_id}, message delivery to connected users using message key as recipient_id, try_send with backpressure
- **presence.rs**: Redis presence tracking (set_online, set_offline, refresh, heartbeat loop every 2min), subscribes to `presence:updates` Redis Pub/Sub channel and broadcasts to connected clients
- **keepalive.rs**: Ping every 30s, pong detection via AtomicBool flag shared between keepalive and recv tasks, dead connection cleanup on pong timeout
- Binary crate — runs on port 8081

## Design Decisions
- DashMap for concurrent connection storage (better than RwLock<HashMap>)
- Bounded channels (capacity 1000) per connection for backpressure
- JWT sent as first Text frame on WebSocket connect (not in query params)
- UserId extracted from JWT claims (not from envelope sender_id)
- Each connection gets its own Tokio task set (send, recv, keepalive)
- AtomicBool for pong tracking avoids lock contention in hot path
- Per-instance Kafka topic: `messages.outbound.{server_id}` for horizontal scaling

## Resolved Issues (Phases 1-4)
- [x] P0: Recipient routing fixed — Kafka consumer uses message key (recipient_id) for routing, not sender_id from envelope
- [x] P0: JWT authentication implemented — validates JWT on WS connect, extracts UserId from claims, rejects invalid/expired tokens
- [x] P0: No unwrap/expect in production code — all replaced with `?` operator and graceful error handling
- [x] P1: Pong detection implemented — AtomicBool flag shared between keepalive and recv tasks; dead connections detected by timeout
- [x] P1: Bounded channels with backpressure — mpsc::channel(1000) with try_send; slow consumers handled gracefully
- [x] P1: Presence Pub/Sub subscription — subscribes to `presence:updates` Redis channel, broadcasts presence changes to connected clients

## Remaining TODOs
- [ ] P2: Send GOING_AWAY WebSocket frame on graceful shutdown (currently just aborts tasks)
- [ ] P2: Add Prometheus metrics (ws_connections_active, ws_messages_received_total, ws_messages_sent_total, ws_connection_duration_seconds, kafka_produce_latency_seconds)
- [ ] P2: Integration tests
- [ ] P2: Connection draining on SIGTERM (drain existing connections before shutdown)

## Test Coverage
- 0 unit tests (connection-server is primarily integration-level; all logic depends on WebSocket/Kafka/Redis connections)
- Tested via manual E2E: register -> login -> WS connect -> send message -> recipient receives
