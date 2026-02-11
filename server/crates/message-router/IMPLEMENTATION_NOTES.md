# Message Router — Implementation Notes

## What Was Built
- **router.rs**: MessageRouter with Kafka consumer (messages.inbound), event type dispatch (SEND, ACK, DELIVERY_ACK, READ_RECEIPT)
- **sequence.rs**: Atomic Redis INCR per conversation for sequence numbers
- **persistence.rs**: ScyllaDB writes to messages_by_conversation with AES-256-GCM encryption
- **routing.rs**: Presence lookup in Redis, online routing via Kafka outbound, offline routing to offline_queue
- **schema/messages.cql**: All 5 ScyllaDB tables (messages_by_conversation, offline_queue, conversations, conversation_members, user_conversations)
- 0 tests

## Critical Issues (P0)

### 1. No Recipient Resolution
**File**: `router.rs:156-161`
Messages route back to sender (echo). Does not query conversation_members for actual recipients.
**Fix**: Query conversation_members table, iterate over all members except sender, route to each.

### 2. ACK/DELIVERY_ACK/READ_RECEIPT Not Processed
**File**: `router.rs:122-131`
Events are logged and discarded. No persistence, no routing to other participants, no last_read_seq update.
**Fix**: Implement proper handling — update conversation_members.last_read_seq for READ_RECEIPT, route ACKs to sender.

### 3. CQL Syntax Error
**File**: `schema/messages.cql:48`
Extra trailing comma in `conversations` table definition before closing parenthesis.
**Fix**: Remove the comma.

### 4. No Sender/Conversation Validation
**File**: `router.rs:140-168`
No checks that sender exists, conversation exists, or sender is a member. Anyone can send to any conversation.
**Fix**: Validate membership before processing.

## Moderate Issues

### 5. No SYNC_REQUEST Implementation
Delta sync for offline users is not implemented. Critical for reconnection flow.

### 6. No EDIT/DELETE Implementation
Spec requires handling within 48h window, version tracking, deleted_for sets. Not implemented.

### 7. No Push Notification Trigger
Offline messages written to queue but push notification service never invoked.

### 8. No Conversation Metadata Updates
Should update conversations.last_message_at/last_sequence and user_conversations on new messages.

## TODOs
- [ ] P0: Implement recipient resolution from conversation_members
- [ ] P0: Fix CQL syntax error in conversations table
- [ ] P0: Add sender/conversation membership validation
- [ ] P1: Implement ACK/DELIVERY_ACK/READ_RECEIPT processing
- [ ] P1: Implement SYNC_REQUEST/SYNC_RESPONSE for delta sync
- [ ] P1: Update conversation metadata on new messages
- [ ] P2: Implement EDIT/DELETE handling
- [ ] P2: Trigger push notifications for offline messages
- [ ] P2: Add ephemeral message TTL support
- [ ] P2: Integration tests
