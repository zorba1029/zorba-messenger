# Presence Service — Implementation Notes

## What Was Built
- **lib.rs**: Module exports (presence, typing, query)
- **presence.rs**: set_online, set_offline, get_presence, get_user_server, refresh_presence — all with Redis Pub/Sub publish to `presence:updates` channel
- **typing.rs**: set_typing with rate limiting (1 per second per user per conversation) via Redis SETEX
- **query.rs**: Batch presence query for contact lists
- Redis key patterns centralized in `common::redis_keys` — no inline format strings
- Library crate — used as dependency by connection-server

## Design Decisions
- Presence data stored in Redis HASH (status, server_id, last_seen, device_id) with 5min TTL
- Heartbeat refresh every 2 minutes extends TTL — dead servers auto-expire users to offline
- Typing indicators use SETEX with 5s TTL — auto-expire even if client disconnects
- Typing rate limited to 1/sec/user/conversation to prevent spam
- Redis Pub/Sub used instead of Kafka for presence — ultra low latency, ephemeral data, no persistence needed
- `presence:updates` single channel for all presence events — connection-server subscribes globally

## Resolved Issues (Phases 1-4)
- [x] P0: Redis Pub/Sub fan-out implemented — `set_online()` and `set_offline()` publish to `presence:updates` channel
- [x] P0: Connection-server subscribes to `presence:updates` and broadcasts to all connected clients
- [x] P1: Redis key patterns centralized in `common::redis_keys` module (no inline format strings)

## Remaining TODOs
- [ ] P1: Typing indicator Pub/Sub fan-out (same pattern as presence, publish to typing-specific channel)
- [ ] P1: Add unit tests for presence and typing modules (mock Redis or use test containers)
- [ ] P2: Batch presence queries with Redis MGET or pipeline — currently uses sequential HGET calls in a loop
- [ ] P2: Add TTL to last_seen keys (prevent indefinite accumulation for deleted accounts)

## Test Coverage
- 0 unit tests (all methods depend on Redis connections)
- Presence tracking tested via E2E: connect WS -> presence online broadcast -> disconnect -> presence offline broadcast
