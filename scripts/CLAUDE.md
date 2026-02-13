# scripts/ — Setup, Seed Data & Load Test Scripts

## Scripts

### setup-local.sh
One-click local environment setup:
```bash
#!/bin/bash
set -euo pipefail

# 1. Check prerequisites
command -v cargo >/dev/null || { echo "Install Rust: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"; exit 1; }
command -v docker >/dev/null || { echo "Install OrbStack: brew install orbstack"; exit 1; }
command -v kubectl >/dev/null || { echo "Install kubectl: brew install kubectl"; exit 1; }
command -v buf >/dev/null || { echo "Install buf: brew install bufbuild/buf/buf"; exit 1; }

# 2. Start infra
docker compose -f docker-compose.dev.yml up -d

# 3. Wait for services
echo "Waiting for ScyllaDB..."
until docker exec scylladb cqlsh -e "SELECT now() FROM system.local" 2>/dev/null; do sleep 2; done

# 4. Init ScyllaDB schema
docker exec -i scylladb cqlsh < server/migrations/scylla/001_create_keyspace.cql
docker exec -i scylladb cqlsh < server/migrations/scylla/002_create_tables.cql

# 5. Init PostgreSQL schema
for f in server/migrations/pg/*.sql; do
  docker exec -i postgres psql -U messenger -d messenger < "$f"
done

# 6. Generate Protobuf
cd proto && buf generate

# 7. Build server
cd ../server && cargo build --workspace

echo "✅ Local environment ready!"
```

### seed-data.sh
Create test users and conversations for development.

### load-test.js (k6)
```javascript
import ws from 'k6/ws';
import { check } from 'k6';

export const options = {
  stages: [
    { duration: '30s', target: 100 },    // ramp up
    { duration: '1m', target: 1000 },    // sustain
    { duration: '30s', target: 10000 },  // peak
    { duration: '30s', target: 0 },      // ramp down
  ],
};

export default function () {
  const url = 'ws://localhost:9090/ws';
  ws.connect(url, {}, function (socket) {
    socket.on('open', () => { /* send auth + messages */ });
    socket.on('message', (data) => { /* validate responses */ });
  });
}
```

## IMPORTANT
- setup-local.sh must be idempotent (safe to run multiple times)
- Load tests should target localhost only — never staging/prod without approval
