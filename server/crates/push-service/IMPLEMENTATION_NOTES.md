# Push Service — Implementation Notes

## What Was Built
- **models.rs**: Data models and request/response types:
  - `PushNotification` — recipient_id, title, body, data (PushData)
  - `PushData` — conversation_id, message_id, sender_id, notification_type ("message", "group_invite", "call")
  - `DeviceInfo` — id, user_id, device_name, platform, push_token, created_at, last_active_at
  - `RegisterDeviceRequest` — device_name, platform, push_token
  - `DeviceResponse` — serializable response with From<DeviceInfo> impl (timestamps as RFC 3339 strings)
- **db.rs**: 5 PostgreSQL operations for device management:
  - `get_user_devices` — list all devices for a user, ordered by created_at DESC
  - `register_device` — insert new device with UUIDv7 id
  - `update_push_token` — update push token for an existing device
  - `remove_device` — delete device, validates user ownership (WHERE user_id=$2)
  - `list_devices` — alias for get_user_devices
- **service.rs**: PushService with dev-mode push logging:
  - `send_notification()` — looks up user devices, logs push payload via `tracing::info` in dev mode (production FCM/APNs is TODO)
  - `register_device()` — delegates to db, logs registration
  - `unregister_device()` — delegates to db, logs unregistration
  - `list_devices()` — delegates to db
  - `dev_mode` flag controls whether push is logged or sent to real provider
- Library crate — used as dependency by api-gateway for device management routes

## Design Decisions
- **Dev-mode logging**: In development, push notifications are logged via `tracing::info` instead of sent to FCM/APNs. No external credentials needed for local development.
- **Device ownership enforcement**: remove_device validates user_id ownership at the SQL level (AND user_id = $2) to prevent cross-user device deletion.
- **Platform-agnostic model**: DeviceInfo stores platform as optional string ("android", "ios", "web") — production push would dispatch to FCM or APNs based on this value.
- **UUIDv7 for device IDs**: Time-sortable, consistent with all other IDs in the system.

## Resolved Issues (Phases 1-4)
- [x] Device registration, listing, and unregistration via PostgreSQL (Phase 4)
- [x] Dev-mode push logging implemented (Phase 4)
- [x] PushData model with notification_type for different push scenarios

## Remaining TODOs
- [ ] P1: Production FCM integration (HTTP v1 API, service account JSON auth)
- [ ] P1: Production APNs integration (HTTP/2 with token-based .p8 key auth)
- [ ] P1: Kafka consumer for `notifications.pending` topic (message-router writes here for offline users)
- [ ] P2: Handle FCM/APNs errors — INVALID_TOKEN should delete device from devices table
- [ ] P2: Batch FCM sends (up to 500 per request)
- [ ] P2: Rate limit push notifications (max 1 per conversation per 30 seconds)
- [ ] P2: Badge count management in Redis (unread:{user_id} -> INT for iOS badge number)
- [ ] P2: Silent push support (data-only) for background sync
- [ ] P2: Integration tests

## Test Coverage
- 3 tests in models.rs:
  - test_device_info_to_response — verifies DeviceInfo -> DeviceResponse conversion with all fields
  - test_device_info_to_response_no_platform — handles None platform gracefully (defaults to "")
  - test_push_data_serialization — verifies PushData serializes to expected JSON format
