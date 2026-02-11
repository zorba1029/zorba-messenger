-- ScyllaDB schema for message router

-- Keyspace
CREATE KEYSPACE IF NOT EXISTS messenger
WITH replication = {'class': 'SimpleStrategy', 'replication_factor': 1};

USE messenger;

-- Primary message store (partitioned by conversation, ordered by sequence)
CREATE TABLE IF NOT EXISTS messages_by_conversation (
    conversation_id UUID,
    sequence_num    BIGINT,
    message_id      UUID,
    sender_id       UUID,
    content_type    TINYINT,  -- 0=text, 1=image, 2=video, 3=audio, 4=file
    encrypted_content BLOB,    -- AES-256-GCM encrypted
    media_url       TEXT,
    reply_to_msg_id UUID,
    edit_version    INT DEFAULT 0,
    is_deleted      BOOLEAN DEFAULT FALSE,
    deleted_for     SET<UUID>,  -- user IDs who deleted "for me"
    reactions       MAP<TEXT, FROZEN<SET<UUID>>>,  -- emoji → user IDs
    ephemeral_ttl   INT,
    expiry_at       TIMESTAMP,
    link_preview    TEXT,       -- JSON
    server_timestamp TIMESTAMP,
    PRIMARY KEY (conversation_id, sequence_num)
) WITH CLUSTERING ORDER BY (sequence_num DESC)
  AND compaction = {'class': 'TimeWindowCompactionStrategy'};

-- Offline message queue (messages pending delivery)
CREATE TABLE IF NOT EXISTS offline_queue (
    recipient_id    UUID,
    created_at      TIMESTAMP,
    conversation_id UUID,
    envelope_data   BLOB,  -- serialized Protobuf Envelope
    PRIMARY KEY (recipient_id, created_at, conversation_id)
) WITH CLUSTERING ORDER BY (created_at ASC)
  AND default_time_to_live = 2592000;  -- 30 days TTL

-- Conversation metadata
CREATE TABLE IF NOT EXISTS conversations (
    conversation_id UUID PRIMARY KEY,
    type            TINYINT,  -- 0=direct, 1=group
    created_at      TIMESTAMP,
    last_message_at TIMESTAMP,
    last_sequence   BIGINT,
);

-- Conversation members
CREATE TABLE IF NOT EXISTS conversation_members (
    conversation_id UUID,
    user_id         UUID,
    role            TINYINT,  -- 0=member, 1=admin, 2=owner
    joined_at       TIMESTAMP,
    last_read_seq   BIGINT DEFAULT 0,
    muted_until     TIMESTAMP,
    PRIMARY KEY (conversation_id, user_id)
);

-- User's conversations (reverse lookup for "my conversations" list)
CREATE TABLE IF NOT EXISTS user_conversations (
    user_id         UUID,
    last_message_at TIMESTAMP,
    conversation_id UUID,
    PRIMARY KEY (user_id, last_message_at, conversation_id)
) WITH CLUSTERING ORDER BY (last_message_at DESC);
