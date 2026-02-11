#!/bin/bash
# setup-local.sh — Local Development Environment Setup
# One-click setup for Messenger backend development
# Safe to run multiple times (idempotent)

set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$PROJECT_ROOT"

echo "==> Messenger Local Setup"
echo ""

# ========================================
# 1. Check Prerequisites
# ========================================
echo "==> Checking prerequisites..."

check_command() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "❌ $1 not found"
        echo "   Install: $2"
        exit 1
    else
        echo "✅ $1"
    fi
}

check_command cargo "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
check_command docker "brew install orbstack (or Docker Desktop)"
check_command buf "brew install bufbuild/buf/buf"
check_command psql "brew install postgresql (client only)"

# Check for cqlsh (optional, can use via docker exec)
if ! command -v cqlsh >/dev/null 2>&1; then
    echo "⚠️  cqlsh not installed (will use docker exec instead)"
    echo "   Optional: pip install cqlsh"
fi

echo ""

# ========================================
# 2. Start Infrastructure Services
# ========================================
echo "==> Starting infrastructure services (Docker Compose)..."
docker compose -f docker-compose.dev.yml up -d

echo ""

# ========================================
# 3. Wait for Services to be Healthy
# ========================================
echo "==> Waiting for services to be ready..."

# Wait for PostgreSQL
echo -n "   PostgreSQL: "
until docker exec postgres pg_isready -U messenger >/dev/null 2>&1; do
    echo -n "."
    sleep 1
done
echo " ✅"

# Wait for ScyllaDB (can take 30-60s on first start)
echo -n "   ScyllaDB: "
until docker exec scylladb cqlsh -e "SELECT now() FROM system.local" >/dev/null 2>&1; do
    echo -n "."
    sleep 2
done
echo " ✅"

# Wait for Redis
echo -n "   Redis: "
until docker exec redis redis-cli ping >/dev/null 2>&1; do
    echo -n "."
    sleep 1
done
echo " ✅"

# Wait for Kafka (check broker status)
echo -n "   Kafka: "
until docker exec kafka kafka-broker-api-versions.sh --bootstrap-server localhost:9092 >/dev/null 2>&1; do
    echo -n "."
    sleep 2
done
echo " ✅"

# Wait for MinIO
echo -n "   MinIO: "
until docker exec minio curl -f http://localhost:9000/minio/health/live >/dev/null 2>&1; do
    echo -n "."
    sleep 1
done
echo " ✅"

echo ""

# ========================================
# 4. Initialize Database Schemas
# ========================================
echo "==> Initializing database schemas..."

# ScyllaDB migrations
SCYLLA_MIGRATIONS_DIR="server/migrations/scylla"
if [ -d "$SCYLLA_MIGRATIONS_DIR" ] && [ -n "$(ls -A "$SCYLLA_MIGRATIONS_DIR"/*.cql 2>/dev/null)" ]; then
    echo "   Applying ScyllaDB migrations..."
    for migration in "$SCYLLA_MIGRATIONS_DIR"/*.cql; do
        echo "   - $(basename "$migration")"
        docker exec -i scylladb cqlsh < "$migration"
    done
else
    echo "   ⚠️  No ScyllaDB migrations found (expected if common crate not implemented yet)"
fi

# PostgreSQL migrations
PG_MIGRATIONS_DIR="server/migrations/pg"
if [ -d "$PG_MIGRATIONS_DIR" ] && [ -n "$(ls -A "$PG_MIGRATIONS_DIR"/*.sql 2>/dev/null)" ]; then
    echo "   Applying PostgreSQL migrations..."
    for migration in "$PG_MIGRATIONS_DIR"/*.sql; do
        echo "   - $(basename "$migration")"
        docker exec -i postgres psql -U messenger -d messenger < "$migration"
    done
else
    echo "   ⚠️  No PostgreSQL migrations found (expected if auth-service not implemented yet)"
fi

echo ""

# ========================================
# 5. Create Kafka Topics (explicit creation for better control)
# ========================================
echo "==> Creating Kafka topics..."

create_topic() {
    local topic=$1
    local partitions=${2:-3}
    local replication=${3:-1}

    if docker exec kafka kafka-topics.sh --bootstrap-server localhost:9092 --list 2>/dev/null | grep -q "^${topic}$"; then
        echo "   ✓ $topic (already exists)"
    else
        docker exec kafka kafka-topics.sh \
            --bootstrap-server localhost:9092 \
            --create \
            --topic "$topic" \
            --partitions "$partitions" \
            --replication-factor "$replication" \
            --config retention.ms=604800000 >/dev/null 2>&1  # 7 days retention
        echo "   ✅ $topic (created)"
    fi
}

create_topic "messages.inbound" 6
create_topic "messages.outbound.conn-server-1" 3
create_topic "presence.updates" 3

echo ""

# ========================================
# 6. Generate Protobuf Code
# ========================================
echo "==> Generating Protobuf code..."

if [ -d "proto" ]; then
    cd proto
    if [ -f "buf.yaml" ]; then
        buf generate
        echo "   ✅ Protobuf code generated"
    else
        echo "   ⚠️  buf.yaml not found (expected if proto-engineer hasn't completed Task #2)"
    fi
    cd "$PROJECT_ROOT"
else
    echo "   ⚠️  proto directory not found"
fi

echo ""

# ========================================
# 7. Build Rust Workspace
# ========================================
echo "==> Building Rust workspace..."
cd server
cargo build --workspace
echo "   ✅ Workspace built successfully"
cd "$PROJECT_ROOT"

echo ""

# ========================================
# 8. Summary
# ========================================
echo "=========================================="
echo "✅ Local environment is ready!"
echo "=========================================="
echo ""
echo "Services running:"
echo "  • PostgreSQL:  localhost:5432  (user: messenger, pass: devpassword)"
echo "  • ScyllaDB:    localhost:9042  (CQL)"
echo "  • Redis:       localhost:6379"
echo "  • Kafka:       localhost:9092"
echo "  • MinIO:       localhost:9000  (console: http://localhost:9001)"
echo "    - Credentials: minioadmin / minioadmin"
echo ""
echo "Next steps:"
echo "  1. Run seed data:     ./scripts/seed-data.sh"
echo "  2. Start API Gateway: cd server && cargo run --bin api-gateway"
echo "  3. Start Connection:  cd server && cargo run --bin connection-server"
echo ""
echo "To stop services:   docker compose -f docker-compose.dev.yml down"
echo "To view logs:       docker compose -f docker-compose.dev.yml logs -f"
echo ""
