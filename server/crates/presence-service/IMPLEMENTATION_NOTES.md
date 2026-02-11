# Presence Service — Implementation Notes

## What Was Built
- **lib.rs**: PresenceService struct wrapping Redis connection, delegates to submodules
- **presence.rs**: Online/offline status in Redis HASH (status, server_id, last_seen, device_id) with 5min TTL. Heartbeat refresh. user_server mapping for routing
- **typing.rs**: Typing indicators with SETEX 5s TTL. Rate limit 1/sec/user/conversation via Redis
- **query.rs**: Batch presence query for contact lists
- 0 tests

## Critical Issues (P0)

### 1. Redis Pub/Sub Not Implemented
CLAUDE.md spec requires Redis Pub/Sub for real-time fan-out of presence and typing updates to conversation members. No Pub/Sub code exists anywhere.
**Fix**: Implement publish on presence change and typing events. Connection servers subscribe to channels for their users' conversations.

## Moderate Issues

### 2. Batch Query Inefficiency
**File**: `query.rs:26-35`
Uses sequential HGET calls in a loop instead of Redis MGET/pipeline.
**Fix**: Use Redis pipeline for batch operations.

### 3. unwrap() Usage
**File**: `presence.rs:128`
**Fix**: Replace with proper error handling.

### 4. No Tests
No unit or integration tests for any module.

## TODOs
- [ ] P0: Implement Redis Pub/Sub for presence/typing fan-out
- [ ] P1: Optimize batch queries with Redis pipeline/MGET
- [ ] P1: Fix unwrap() in presence.rs
- [ ] P1: Add unit tests
- [ ] P2: Add TTL to last_seen keys (prevent indefinite accumulation)
