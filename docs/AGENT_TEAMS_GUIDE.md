# Claude Code Agent Teams — Messenger Project Guide

## Prerequisites
```bash
export CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1
cd zorba-messenger && claude
```

## Phase 1: 1:1 Text Messaging (2-3 weeks)

### Prompt
```
Create an agent team called "phase1-messaging" with these teammates:

1. **proto-engineer**: Work in proto/. Define Protobuf schemas (envelope, message, common, sync, auth). Run buf lint/generate. Read proto/CLAUDE.md.

2. **backend-core**: Work in server/crates/. Implement common/ (UUIDv7, config, errors, crypto), then connection-server/ (WebSocket+Kafka), then message-router/ (Kafka→ScyllaDB). Read each CLAUDE.md.

3. **backend-api**: Work in server/crates/api-gateway/ and auth-service/. Implement OTP auth, JWT, REST routes, WS upgrade. Read each CLAUDE.md.

4. **infra-engineer**: Work in k8s/, scripts/, docker-compose.dev.yml. Ensure infra works, write DB migrations, create setup-local.sh. Read k8s/CLAUDE.md.

Use Sonnet for each teammate. Enable delegate mode for the lead.
```

### Completion Criteria
- OTP → JWT auth flow works end-to-end
- WebSocket + Protobuf send/receive works
- ScyllaDB message persistence works
- Offline queue + Delta Sync works
- Read receipts processed
- `cargo test --workspace` passes

## Phase 2-5: Same Pattern, Different Teams
- Phase 2: group-service, presence-service fan-out, message-router group routing
- Phase 3: EDIT/DELETE/REACTION events, search-service, link preview
- Phase 4: media-service, push-service, KMP shared module start
- Phase 5: K8s manifests, Prometheus/Grafana, k6 load tests

## Key Tips
1. **CLAUDE.md hierarchy**: Root → subdirectory CLAUDE.md files auto-load in context
2. **Common crate first**: Other crates depend on it — complete early in each phase
3. **Delegate mode**: Lead coordinates only, teammates write code
4. **Cost optimization**: Use Sonnet for teammates, Opus for lead only
5. **Independent builds**: Each crate compiles independently → parallel work with no conflicts
6. **Check Current Status**: Each crate CLAUDE.md has a "Current Status" section — read it before starting work
1) also, let's change overall dev direction/strategy, I think we need desktop-client and web-client for #1     
   way you recommanded, let's make separate directories for  the those sub tasks and update top level            
  CLAUDE.md file and other related docs too. also, thingking of mobile app, I don't have Android phone to    
  test mobile and I am iPhone user, and I think