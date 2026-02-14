# Infrastructure & Local Development

## Quick Start

```bash
# 1. Start all infrastructure services
docker compose -f docker-compose.dev.yml up -d

# 2. Apply PostgreSQL migrations (in order)
for f in server/migrations/pg/*.sql; do
  docker exec -i postgres psql -U messenger -d messenger < "$f"
done

# 3. Apply ScyllaDB migrations (in order)
docker exec -i scylladb cqlsh < server/migrations/scylla/001_create_keyspace.cql
docker exec -i scylladb cqlsh < server/migrations/scylla/002_create_tables.cql

# 4. Build and run server
cd server && cargo build --workspace
cargo run --bin api-gateway &
cargo run --bin connection-server &
cargo run --bin message-router &

# 5. Start web client
cd web-client && npm install && npm run proto:gen && npm run dev
```

## Docker Compose Services

All services are defined in `docker-compose.dev.yml`. Data is persisted to `.data/` bind mounts (gitignored).

| Service | Image | Ports | Data Directory |
|---------|-------|-------|----------------|
| ScyllaDB | `scylladb/scylla:6.2` | 9042 (CQL), 9180 (Prometheus) | `.data/scylla` |
| PostgreSQL | `postgres:17-alpine` | 5432 | `.data/postgres` |
| Redis | `redis:7-alpine` | 6379 | `.data/redis` |
| Kafka | `apache/kafka:3.9.0` | 9092 | `.data/kafka` |
| MinIO | `minio/minio:latest` | 9000 (S3 API), 9001 (Console) | `.data/minio` |

### ScyllaDB

Message store (conversations, messages, offline queue). Runs with `--smp 2 --memory 1G --overprovisioned 1` for local dev. Health check via `cqlsh`.

### PostgreSQL

User database (accounts, groups, media metadata, auth). Credentials: `messenger` / `devpassword`, database `messenger`.

### Redis

Cache and presence. Configured with 128MB max memory, LRU eviction, AOF persistence.

### Kafka

Message broker in KRaft mode (no ZooKeeper). Single-node with auto-topic creation enabled. Cluster ID: `dev-kafka-cluster-01`.

### MinIO

S3-compatible object storage for media uploads. Console at `http://localhost:9001`, credentials: `minioadmin` / `minioadmin`.

## Application Service Ports

| Service | Port | Protocol | Notes |
|---------|------|----------|-------|
| web-client | 3000 | HTTP | Vite dev server, proxies `/api` and `/ws` |
| api-gateway | 9090 | HTTP | REST API |
| connection-server | 9091 | WebSocket | Real-time messaging |
| message-router | (none) | Kafka consumer | No HTTP listener |

## PostgreSQL Migrations

Located in `server/migrations/pg/`. Apply in order.

| Migration | Description |
|-----------|-------------|
| `001_create_users.sql` | Users table (UUIDv7 ID, phone_hash, display_name) |
| `002_create_devices.sql` | Devices table (multi-device per user) |
| `003_create_refresh_tokens.sql` | JWT refresh token storage |
| `004_create_contact_hashes.sql` | Privacy-preserving contact sync via hashed phone numbers |
| `005_create_groups.sql` | Groups, group_members, group_invites tables |
| `006_create_media.sql` | Media upload metadata (presigned URL flow) |
| `007_add_password_auth.sql` | Email hash, password hash (Argon2id), nickname, registration_complete columns on users |
| `008_add_masked_contact.sql` | phone_masked, email_masked columns for UI display |

## ScyllaDB Migrations

Located in `server/migrations/scylla/`. Apply in order.

| Migration | Description |
|-----------|-------------|
| `001_create_keyspace.cql` | `messenger` keyspace (SimpleStrategy, RF=1 for dev) |
| `002_create_tables.cql` | 5 tables: `messages_by_conversation`, `offline_queue`, `conversations`, `conversation_members`, `user_conversations` |

## Data Directory

All persistent data lives under `.data/` (gitignored). Each Docker service has its own subdirectory:

```
.data/
├── scylla/    # ScyllaDB data files
├── postgres/  # PostgreSQL data files
├── redis/     # Redis AOF + RDB
├── kafka/     # KRaft combined logs
└── minio/     # Object storage buckets
```

**Reset everything**: `rm -rf .data/` then re-run `docker compose up -d` and re-apply migrations.

## Important Notes

- **Kafka image**: Use `apache/kafka:3.9.0`, not bitnami. The bitnami Kafka image was removed from Docker Hub.
- **ScyllaDB CQL**: No `DEFAULT` keyword on non-primary-key columns (causes SyntaxException). Omit defaults in CQL schemas.
- **PG password**: The password in server config files must match `POSTGRES_PASSWORD` in docker-compose (`devpassword`).
- **Ports**: Changed from 80xx to 90xx to avoid conflicts with OrbStack's built-in services.
- **Migrations**: Applied manually for now. TODO: `sqlx migrate` for PG, CQL script runner for ScyllaDB.
