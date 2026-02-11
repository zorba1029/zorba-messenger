# Development Scripts

This directory contains scripts for local development environment setup and testing.

## Prerequisites

Before running these scripts, ensure you have the following installed on macOS:

- **Rust**: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`
- **Docker**: `brew install orbstack` (or Docker Desktop)
- **buf**: `brew install bufbuild/buf/buf`
- **PostgreSQL client**: `brew install postgresql` (for psql command)

Optional but recommended:
- **cqlsh**: `pip install cqlsh` (for ScyllaDB queries)

## Scripts

### setup-local.sh

**Purpose**: One-click setup for complete local development environment.

**What it does**:
1. ✅ Validates all prerequisites are installed
2. 🐳 Starts all infrastructure services via Docker Compose (PostgreSQL, ScyllaDB, Redis, Kafka, MinIO)
3. ⏳ Waits for all services to be healthy and ready
4. 📊 Applies database migrations (if they exist)
5. 📡 Creates Kafka topics with proper partitioning
6. 🔨 Generates Protobuf code using buf
7. 🦀 Builds the entire Rust workspace

**Usage**:
```bash
cd /path/to/zorba-messenger
./scripts/setup-local.sh
```

**Idempotency**: Safe to run multiple times. Will skip already-created resources and update existing ones.

**Expected runtime**:
- First run: 2-5 minutes (includes downloading Docker images)
- Subsequent runs: 30-60 seconds

**Troubleshooting**:
- If services fail to start, check Docker is running: `docker ps`
- If ScyllaDB takes too long, check resources: ScyllaDB needs at least 1GB RAM
- View service logs: `docker compose -f docker-compose.dev.yml logs -f <service-name>`

### seed-data.sh

**Purpose**: Populate the database with test data for development and manual testing.

**What it creates**:
- **Test Users**: Alice, Bob, Charlie (with fixed UUIDs for reproducibility)
- **1:1 Conversation**: Alice ↔ Bob (2 sample messages)
- **Group Conversation**: Alice + Bob + Charlie (1 sample message)
- **Devices**: Alice's iPhone, Bob's Pixel

**Usage**:
```bash
cd /path/to/zorba-messenger
./scripts/seed-data.sh
```

**Prerequisites**: Must run `setup-local.sh` first to start services and apply migrations.

**Idempotency**: Safe to run multiple times. Uses `ON CONFLICT DO NOTHING` to avoid duplicates.

**Test User IDs** (for API testing):
- Alice: `01936d8a-0000-7000-8000-000000000001`
- Bob: `01936d8a-0000-7000-8000-000000000002`
- Charlie: `01936d8a-0000-7000-8000-000000000003`

**Conversation IDs**:
- Alice ↔ Bob: `01936d8a-1000-7000-8000-000000000001`
- Group Chat: `01936d8a-2000-7000-8000-000000000001`

**Troubleshooting**:
- If you see table/keyspace warnings, migrations haven't been applied yet
- This is expected during early development (before Task #3 completion)
- The script will skip seeding for tables that don't exist yet

## Typical Development Workflow

### Initial Setup
```bash
# 1. Clone repo and set up environment
./scripts/setup-local.sh

# 2. Seed test data
./scripts/seed-data.sh

# 3. Start backend services
cd server
cargo run --bin api-gateway    # Terminal 1
cargo run --bin connection-server  # Terminal 2
```

### After Code Changes
```bash
# Rebuild and restart
cd server
cargo build --workspace
cargo run --bin <service-name>
```

### After Schema Changes
```bash
# Re-run setup to apply new migrations
./scripts/setup-local.sh

# Re-seed if needed
./scripts/seed-data.sh
```

### Stopping Services
```bash
# Stop all Docker services
docker compose -f docker-compose.dev.yml down

# Stop and remove volumes (full cleanup)
docker compose -f docker-compose.dev.yml down -v
```

## Service Endpoints

After running `setup-local.sh`, the following services are available:

| Service | Endpoint | Credentials |
|---------|----------|-------------|
| PostgreSQL | `localhost:5432` | user: `messenger`, pass: `devpassword` |
| ScyllaDB | `localhost:9042` | No auth (CQL) |
| Redis | `localhost:6379` | No auth |
| Kafka | `localhost:9092` | No auth |
| MinIO S3 | `localhost:9000` | user: `minioadmin`, pass: `minioadmin` |
| MinIO Console | `http://localhost:9001` | user: `minioadmin`, pass: `minioadmin` |

## Connecting to Services

### PostgreSQL
```bash
# Via Docker
docker exec -it postgres psql -U messenger -d messenger

# Local psql (if installed)
psql -h localhost -U messenger -d messenger
```

### ScyllaDB
```bash
# Via Docker (always works)
docker exec -it scylladb cqlsh

# Local cqlsh (if installed)
cqlsh localhost
```

### Redis
```bash
docker exec -it redis redis-cli
```

### Kafka Topics
```bash
# List topics
docker exec kafka kafka-topics.sh --bootstrap-server localhost:9092 --list

# Consume from topic
docker exec kafka kafka-console-consumer.sh \
  --bootstrap-server localhost:9092 \
  --topic messages.inbound \
  --from-beginning
```

## CI/CD Integration

These scripts can be used in CI pipelines:

```yaml
# Example GitHub Actions
- name: Setup local environment
  run: ./scripts/setup-local.sh

- name: Seed test data
  run: ./scripts/seed-data.sh

- name: Run integration tests
  run: cd server && cargo test --workspace
```

## Future Scripts

Planned additions:
- `load-test.js`: k6 load testing script (10k concurrent WebSocket connections)
- `benchmark.sh`: Performance benchmarking suite
- `migrate.sh`: Database migration management
- `cleanup.sh`: Full environment cleanup

## Notes

- All scripts use `set -euo pipefail` for strict error handling
- Scripts are designed to be idempotent (safe to run multiple times)
- Fixed UUIDs in seed data ensure reproducibility across environments
- Seed data uses UUIDv7 format (time-sortable) as per project spec
