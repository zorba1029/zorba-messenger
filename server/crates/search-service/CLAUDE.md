# server/crates/search-service/ — Message Search

## Current Status: 100% — Phase 3 Complete
- Full decrypt-and-scan search implementation
- Validates user membership, queries messages, decrypts AES-256-GCM, text matches, returns previews
- 4 unit tests (preview generation)
- Library crate — used as dependency by api-gateway

## Purpose
Server-side full-text message search. Since we use server-side encryption (not E2EE), the server can decrypt and search message content.

## Search Flow
```
1. Client: GET /api/v1/search?q=hello&conversation_id=optional&limit=20&before=seq
2. Server: Query ScyllaDB with CONTAINS or use secondary index
3. Decrypt matching messages
4. Return results with context (surrounding messages)
```

## Strategy
Phase 1: Simple ScyllaDB ALLOW FILTERING queries (works for small scale)
Phase 2: If scale demands, add Elasticsearch/Meilisearch as search index
  - MessageRouter dual-writes: ScyllaDB + search index
  - SearchService queries search index, fetches full messages from ScyllaDB

## ScyllaDB Secondary Index (Phase 1)
```sql
CREATE CUSTOM INDEX ON messages_by_conversation (text_content)
  USING 'org.apache.cassandra.index.sasi.SASIIndex'
  WITH OPTIONS = {
    'mode': 'CONTAINS',
    'analyzer_class': 'org.apache.cassandra.index.sasi.analyzer.StandardAnalyzer',
    'case_sensitive': 'false'
  };
```
Note: SASI indexes have limitations — acceptable for Phase 1.

## Dependencies
```toml
[dependencies]
common = { path = "../common" }
axum = { workspace = true }
scylla = { workspace = true }
```

## IMPORTANT
- Must decrypt message content before text matching if stored encrypted
- Limit search scope: always require conversation_id OR date range
- Paginate results using sequence_num cursor
- Rate limit: max 10 searches per minute per user
