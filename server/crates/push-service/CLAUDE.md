# server/crates/push-service/ — Push Notifications (FCM/APNs)

## Current Status: 90% — Dev Mode Complete
- Device registration, listing, and unregistration via PostgreSQL
- Dev-mode push logging (logs push payload instead of sending to FCM/APNs)
- Library crate — used as a dependency by api-gateway for device management routes
- 3 passing tests
- TODO: Production FCM/APNs integration, Kafka consumer for notifications.pending

### What Exists
- `models.rs`: PushNotification, DeviceInfo (platform, push_token, device_name), DeviceResponse — 3 tests
- `db.rs`: Device CRUD operations (register_device, list_devices, unregister_device) via PostgreSQL
- `service.rs`: PushService with dev-mode push logging (tracing::info instead of real push), device management methods

## Purpose
Send push notifications to offline users when they receive messages. Consumes from Kafka, sends via FCM (Android) and APNs (iOS).

## Flow
```
1. MessageRouter determines user is offline
2. Writes to offline_queue + publishes to Kafka topic: notifications.pending
3. PushService consumes from notifications.pending
4. Looks up device push tokens from PostgreSQL (devices table)
5. Sends push via FCM or APNs based on device platform
6. Handles token invalidation (remove expired/invalid tokens)
```

## Push Payload
```json
{
  "title": "sender_display_name",
  "body": "message_preview (truncated to 100 chars)",
  "data": {
    "conversation_id": "uuid",
    "message_id": "uuid",
    "sender_id": "uuid",
    "type": "message" | "group_invite" | "call"
  }
}
```

## Platform Specifics
- **FCM (Android)**: HTTP v1 API, service account JSON auth
- **APNs (iOS)**: HTTP/2 with token-based auth (.p8 key)
- Both support silent push (data-only) for background sync

## Badge Count
Maintain per-user unread count in Redis:
```
unread:{user_id} → INT
```
Include in push payload for iOS badge number.

## Dependencies
```toml
[dependencies]
common = { path = "../common" }
rdkafka = { workspace = true }
sqlx = { workspace = true }
reqwest = { version = "0.12", features = ["json"] }
```

## IMPORTANT
- Batch FCM sends (up to 500 per request)
- Handle FCM/APNs errors: INVALID_TOKEN → delete from devices table
- Rate limit: max 1 push per conversation per 30 seconds (avoid spam)
- In dev mode, log push instead of sending (no FCM/APNs keys needed)
