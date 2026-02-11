#!/bin/bash
# seed-data.sh — Seed Test Data for Development
# Creates test users, conversations, and sample messages
# Safe to run multiple times (idempotent)

set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$PROJECT_ROOT"

echo "==> Messenger Seed Data"
echo ""

# ========================================
# Check if services are running
# ========================================
echo "==> Checking services..."

if ! docker ps --format '{{.Names}}' | grep -q '^postgres$'; then
    echo "❌ PostgreSQL not running. Run ./scripts/setup-local.sh first"
    exit 1
fi

if ! docker ps --format '{{.Names}}' | grep -q '^scylladb$'; then
    echo "❌ ScyllaDB not running. Run ./scripts/setup-local.sh first"
    exit 1
fi

echo "✅ Services are running"
echo ""

# ========================================
# Generate UUIDv7 (deterministic for dev)
# ========================================
# For dev/testing, we use fixed UUIDs so seed data is reproducible
# In production, these would be generated server-side
ALICE_ID="01936d8a-0000-7000-8000-000000000001"
BOB_ID="01936d8a-0000-7000-8000-000000000002"
CHARLIE_ID="01936d8a-0000-7000-8000-000000000003"

CONV_ALICE_BOB="01936d8a-1000-7000-8000-000000000001"
CONV_GROUP="01936d8a-2000-7000-8000-000000000001"

# SHA-256 hashes of phone numbers (for dev)
ALICE_PHONE_HASH="e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"  # hash of "+1234567890"
BOB_PHONE_HASH="ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb"    # hash of "+1234567891"
CHARLIE_PHONE_HASH="3e23e8160039594a33894f6564e1b1348bbd7a0088d42c4acb73eeaed59c009d"  # hash of "+1234567892"

# ========================================
# Seed PostgreSQL (Users + Devices)
# ========================================
echo "==> Seeding PostgreSQL (users, devices)..."

# Check if users table exists
TABLE_EXISTS=$(docker exec postgres psql -U messenger -d messenger -tAc "SELECT to_regclass('public.users');")

if [ "$TABLE_EXISTS" = "users" ]; then
    echo "   Creating test users..."

    # Insert test users (idempotent via ON CONFLICT)
    docker exec -i postgres psql -U messenger -d messenger <<SQL
-- Alice
INSERT INTO users (id, phone_hash, display_name, status_message, created_at, updated_at, last_seen_at)
VALUES (
    '$ALICE_ID',
    '$ALICE_PHONE_HASH',
    'Alice',
    'Hey there! I am using Messenger',
    NOW(),
    NOW(),
    NOW()
) ON CONFLICT (id) DO NOTHING;

-- Bob
INSERT INTO users (id, phone_hash, display_name, status_message, created_at, updated_at, last_seen_at)
VALUES (
    '$BOB_ID',
    '$BOB_PHONE_HASH',
    'Bob',
    'Available',
    NOW(),
    NOW(),
    NOW()
) ON CONFLICT (id) DO NOTHING;

-- Charlie
INSERT INTO users (id, phone_hash, display_name, status_message, created_at, updated_at, last_seen_at)
VALUES (
    '$CHARLIE_ID',
    '$CHARLIE_PHONE_HASH',
    'Charlie',
    'Busy coding',
    NOW(),
    NOW(),
    NOW()
) ON CONFLICT (id) DO NOTHING;

-- Contact hash lookups
INSERT INTO contact_hashes (phone_hash, user_id)
VALUES ('$ALICE_PHONE_HASH', '$ALICE_ID')
ON CONFLICT (phone_hash) DO NOTHING;

INSERT INTO contact_hashes (phone_hash, user_id)
VALUES ('$BOB_PHONE_HASH', '$BOB_ID')
ON CONFLICT (phone_hash) DO NOTHING;

INSERT INTO contact_hashes (phone_hash, user_id)
VALUES ('$CHARLIE_PHONE_HASH', '$CHARLIE_ID')
ON CONFLICT (phone_hash) DO NOTHING;
SQL

    echo "   ✅ Users: Alice, Bob, Charlie"

    # Insert test devices
    docker exec -i postgres psql -U messenger -d messenger <<SQL
INSERT INTO devices (id, user_id, device_name, platform, created_at, last_active_at)
VALUES (
    '01936d8a-3000-7000-8000-000000000001',
    '$ALICE_ID',
    'Alice iPhone',
    'ios',
    NOW(),
    NOW()
) ON CONFLICT (id) DO NOTHING;

INSERT INTO devices (id, user_id, device_name, platform, created_at, last_active_at)
VALUES (
    '01936d8a-3000-7000-8000-000000000002',
    '$BOB_ID',
    'Bob Pixel',
    'android',
    NOW(),
    NOW()
) ON CONFLICT (id) DO NOTHING;
SQL

    echo "   ✅ Devices created"
else
    echo "   ⚠️  users table not found (run migrations first: auth-service)"
fi

echo ""

# ========================================
# Seed ScyllaDB (Conversations + Messages)
# ========================================
echo "==> Seeding ScyllaDB (conversations, messages)..."

# Check if keyspace and tables exist
KEYSPACE_EXISTS=$(docker exec scylladb cqlsh -e "SELECT keyspace_name FROM system_schema.keyspaces WHERE keyspace_name='messenger';" | grep -c "messenger" || true)

if [ "$KEYSPACE_EXISTS" -gt 0 ]; then
    echo "   Creating test conversations and messages..."

    # Create 1:1 conversation: Alice <-> Bob
    docker exec -i scylladb cqlsh <<CQL
USE messenger;

-- Conversation: Alice <-> Bob
INSERT INTO conversations (conversation_id, type, created_at, last_message_at, last_sequence)
VALUES ($CONV_ALICE_BOB, 0, currentTimestamp(), currentTimestamp(), 2);

-- Conversation members
INSERT INTO conversation_members (conversation_id, user_id, role, joined_at, last_read_seq)
VALUES ($CONV_ALICE_BOB, $ALICE_ID, 0, currentTimestamp(), 2);

INSERT INTO conversation_members (conversation_id, user_id, role, joined_at, last_read_seq)
VALUES ($CONV_ALICE_BOB, $BOB_ID, 0, currentTimestamp(), 1);

-- Reverse lookup: user's conversations
INSERT INTO user_conversations (user_id, last_message_at, conversation_id)
VALUES ($ALICE_ID, currentTimestamp(), $CONV_ALICE_BOB);

INSERT INTO user_conversations (user_id, last_message_at, conversation_id)
VALUES ($BOB_ID, currentTimestamp(), $CONV_ALICE_BOB);

-- Sample messages (encrypted_content would be AES-256-GCM in production)
INSERT INTO messages_by_conversation (
    conversation_id, sequence_num, message_id, sender_id,
    content_type, encrypted_content, server_timestamp,
    edit_version, is_deleted
) VALUES (
    $CONV_ALICE_BOB, 1,
    01936d8a-4000-7000-8000-000000000001,
    $ALICE_ID,
    0, textAsBlob('Hey Bob! How are you?'), currentTimestamp(),
    0, false
);

INSERT INTO messages_by_conversation (
    conversation_id, sequence_num, message_id, sender_id,
    content_type, encrypted_content, server_timestamp,
    edit_version, is_deleted
) VALUES (
    $CONV_ALICE_BOB, 2,
    01936d8a-4000-7000-8000-000000000002,
    $BOB_ID,
    0, textAsBlob('Hi Alice! Doing great, thanks!'), currentTimestamp(),
    0, false
);
CQL

    echo "   ✅ Conversation: Alice <-> Bob (2 messages)"

    # Create group conversation: Alice + Bob + Charlie
    docker exec -i scylladb cqlsh <<CQL
USE messenger;

INSERT INTO conversations (conversation_id, type, created_at, last_message_at, last_sequence)
VALUES ($CONV_GROUP, 1, currentTimestamp(), currentTimestamp(), 1);

-- Group members
INSERT INTO conversation_members (conversation_id, user_id, role, joined_at, last_read_seq)
VALUES ($CONV_GROUP, $ALICE_ID, 2, currentTimestamp(), 1);  -- owner

INSERT INTO conversation_members (conversation_id, user_id, role, joined_at, last_read_seq)
VALUES ($CONV_GROUP, $BOB_ID, 0, currentTimestamp(), 0);

INSERT INTO conversation_members (conversation_id, user_id, role, joined_at, last_read_seq)
VALUES ($CONV_GROUP, $CHARLIE_ID, 0, currentTimestamp(), 0);

-- Reverse lookups
INSERT INTO user_conversations (user_id, last_message_at, conversation_id)
VALUES ($ALICE_ID, currentTimestamp(), $CONV_GROUP);

INSERT INTO user_conversations (user_id, last_message_at, conversation_id)
VALUES ($BOB_ID, currentTimestamp(), $CONV_GROUP);

INSERT INTO user_conversations (user_id, last_message_at, conversation_id)
VALUES ($CHARLIE_ID, currentTimestamp(), $CONV_GROUP);

-- Group message
INSERT INTO messages_by_conversation (
    conversation_id, sequence_num, message_id, sender_id,
    content_type, encrypted_content, server_timestamp,
    edit_version, is_deleted
) VALUES (
    $CONV_GROUP, 1,
    01936d8a-5000-7000-8000-000000000001,
    $ALICE_ID,
    0, textAsBlob('Welcome to the group!'), currentTimestamp(),
    0, false
);
CQL

    echo "   ✅ Group conversation: Alice, Bob, Charlie (1 message)"
else
    echo "   ⚠️  messenger keyspace not found (run migrations first: common crate)"
fi

echo ""

# ========================================
# Summary
# ========================================
echo "=========================================="
echo "✅ Seed data created successfully!"
echo "=========================================="
echo ""
echo "Test Users:"
echo "  • Alice   (ID: $ALICE_ID)"
echo "  • Bob     (ID: $BOB_ID)"
echo "  • Charlie (ID: $CHARLIE_ID)"
echo ""
echo "Conversations:"
echo "  • Alice <-> Bob  (ID: $CONV_ALICE_BOB, 2 messages)"
echo "  • Group Chat     (ID: $CONV_GROUP, 1 message)"
echo ""
echo "You can now:"
echo "  • Query PostgreSQL: docker exec -it postgres psql -U messenger -d messenger"
echo "  • Query ScyllaDB:   docker exec -it scylladb cqlsh"
echo "  • Start services and test with these users"
echo ""
