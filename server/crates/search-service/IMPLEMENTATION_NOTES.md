# Search Service — Implementation Notes

## What Was Built
- **models.rs**: Request/response types:
  - `SearchRequest` — conversation_id, query, before_seq (cursor), limit
  - `SearchHit` — message_id, sender_id, sequence_num, content_preview, server_timestamp
  - `SearchResult` — hits, total_scanned, conversation_id
- **service.rs**: SearchService with decrypt-and-scan search:
  - Validates user membership in conversation (ScyllaDB query)
  - Queries messages_by_conversation in descending sequence order (up to MAX_SCAN_LIMIT=1000 messages)
  - Skips deleted messages (is_deleted) and messages deleted for the requesting user (deleted_for set)
  - Decrypts each message's AES-256-GCM encrypted content
  - Decodes Protobuf Envelope, extracts text from MessageContent payload
  - Performs case-insensitive text matching (to_lowercase + find)
  - Returns hits with content previews (MAX_PREVIEW_LEN=200 chars, centered on match)
  - Default result limit: 50, max: 200
  - `build_preview()` helper handles short text (return full), long text with match at start/middle/end (adds "..." prefix/suffix)
  - `validate_membership()` — checks conversation_members table
- Library crate — used as dependency by api-gateway

## Design Decisions
- **Decrypt-and-scan approach**: Since messages use server-side encryption (AES-256-GCM, not E2EE), the server can decrypt and search. This is a brute-force approach that decrypts up to 1000 messages per query.
- **Conversation-scoped search**: All searches require a conversation_id. This limits scan scope and ensures membership authorization.
- **Cursor-based pagination**: Uses `before_seq` parameter to paginate through results (sequence_num < before_seq)
- **Case-insensitive matching**: Query and text both lowercased before comparison
- **Preview generation**: Centered on match position, respects char boundaries (ceil_char_boundary/floor_char_boundary for Unicode safety)

## Resolved Issues (Phases 1-4)
- [x] Full search implementation (Phase 3) — conversation-scoped decrypt-and-scan
- [x] Membership validation before search
- [x] Deleted message filtering (both delete-for-everyone and delete-for-me)
- [x] Content preview generation with Unicode-safe char boundary handling

## Remaining TODOs
- [ ] P1: Global search across all user conversations (currently only single-conversation search)
- [ ] P2: Dedicated search index (Elasticsearch or Meilisearch) for better performance at scale — current approach scans up to 1000 messages per query
- [ ] P2: Rate limiting (max 10 searches per minute per user)
- [ ] P2: Search result caching in Redis
- [ ] P2: Highlight matched terms in preview (wrap in markers)

## Test Coverage
- 4 tests in service.rs:
  - test_build_preview_short_text — returns full text when under MAX_PREVIEW_LEN
  - test_build_preview_long_text_match_at_start — no prefix "...", has suffix "..."
  - test_build_preview_long_text_match_in_middle — both prefix and suffix "...", match visible
  - test_build_preview_match_at_end — has prefix "...", match visible
