# Claude Code Agent Teams — Messenger Project 운영 가이드

## 사전 설정
```bash
export CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1
cd zorba-messenger && claude
```

## Phase 1: 1:1 텍스트 메시징 (2-3주)

### 프롬프트
```
Create an agent team called "phase1-messaging" with these teammates:

1. **proto-engineer**: Work in proto/. Define Protobuf schemas (envelope, message, common, sync, auth). Run buf lint/generate. Read proto/CLAUDE.md.

2. **backend-core**: Work in server/crates/. Implement common/ (UUIDv7, config, errors, crypto), then connection-server/ (WebSocket+Kafka), then message-router/ (Kafka→ScyllaDB). Read each CLAUDE.md.

3. **backend-api**: Work in server/crates/api-gateway/ and auth-service/. Implement OTP auth, JWT, REST routes, WS upgrade. Read each CLAUDE.md.

4. **infra-engineer**: Work in k8s/, scripts/, docker-compose.dev.yml. Ensure infra works, write DB migrations, create setup-local.sh. Read k8s/CLAUDE.md.

Use Sonnet for each teammate. Enable delegate mode for the lead.
```

### 완료 기준
- OTP → JWT, WebSocket + Protobuf 송수신, ScyllaDB 저장, offline_queue + Delta Sync, 읽음 확인, cargo test 통과

## Phase 2-5: 동일 패턴으로 팀 구성
- Phase 2: group-service, presence-service, message-router 그룹 fan-out
- Phase 3: EDIT/DELETE/REACTION, search-service, link preview
- Phase 4: media-service, push-service, KMP shared module 시작
- Phase 5: K8s manifests, Prometheus/Grafana, k6 load tests

## 핵심 팁
1. **CLAUDE.md 계층**: 루트 → 하위 디렉토리 순으로 자동 로드됨
2. **common crate 먼저**: 다른 crate의 의존성이므로 Phase 1 초반에 완성
3. **Delegate mode**: 리드는 조율만, 코드는 teammate가 작성
4. **비용**: teammate는 Sonnet, 리드만 Opus
5. **독립 빌드**: 각 crate가 독립 컴파일 → 병렬 작업 충돌 없음
