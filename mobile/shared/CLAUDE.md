# mobile/shared/ — Kotlin Multiplatform Shared Module

## Purpose
60-70% of mobile logic shared between Android and iOS via KMP.
This module contains ALL business logic, data layer, and sync engine.

## What's Shared (commonMain)
- **Domain models**: Message, Conversation, User, Group (Kotlin data classes)
- **Repository interfaces + implementations**: MessageRepository, UserRepository, etc.
- **WebSocket client**: Ktor WebSocket → connect, send/receive Protobuf Envelopes
- **Protobuf serialization**: Using kotlinx-serialization-protobuf or wire
- **Local database**: SQLDelight (cross-platform SQLite)
- **Sync engine**: Delta sync logic (track last_sequence, reconcile offline queue)
- **Use cases**: SendMessage, EditMessage, DeleteMessage, SyncConversation, etc.
- **Auth token management**: Store, refresh, attach to requests

## What's Platform-Specific
- **androidMain**: FCM push token registration, WorkManager for background sync, Android Keystore
- **iosMain**: APNs push token, BGTaskScheduler for background sync, iOS Keychain

## Module Structure
```
shared/
├── build.gradle.kts
├── src/
│   ├── commonMain/kotlin/com/messenger/shared/
│   │   ├── domain/
│   │   │   ├── model/         # Message, Conversation, User, Group
│   │   │   └── usecase/       # SendMessage, EditMessage, SyncMessages
│   │   ├── data/
│   │   │   ├── repository/    # MessageRepositoryImpl, UserRepositoryImpl
│   │   │   ├── remote/        # WebSocketClient, ApiClient (Ktor)
│   │   │   ├── local/         # SQLDelight DAOs
│   │   │   └── mapper/        # Proto ↔ Domain model mappers
│   │   ├── sync/
│   │   │   └── SyncEngine.kt  # Delta sync orchestration
│   │   └── di/
│   │       └── SharedModule.kt # Koin DI module
│   ├── androidMain/kotlin/com/messenger/shared/
│   │   ├── platform/          # AndroidPlatform.kt (push, background, keystore)
│   │   └── di/
│   └── iosMain/kotlin/com/messenger/shared/
│       ├── platform/          # IosPlatform.kt (push, background, keychain)
│       └── di/
│   └── commonTest/            # Shared tests
```

## Key Libraries
```kotlin
// build.gradle.kts
kotlin {
    sourceSets {
        commonMain.dependencies {
            implementation("io.ktor:ktor-client-core:3.0.0")
            implementation("io.ktor:ktor-client-websockets:3.0.0")
            implementation("io.ktor:ktor-client-content-negotiation:3.0.0")
            implementation("app.cash.sqldelight:runtime:2.0.0")
            implementation("org.jetbrains.kotlinx:kotlinx-coroutines-core:1.9.0")
            implementation("org.jetbrains.kotlinx:kotlinx-serialization-protobuf:1.7.0")
            implementation("io.insert-koin:koin-core:4.0.0")
            implementation("com.squareup.wire:wire-runtime:5.0.0")  // Protobuf
        }
        androidMain.dependencies {
            implementation("io.ktor:ktor-client-okhttp:3.0.0")
            implementation("app.cash.sqldelight:android-driver:2.0.0")
        }
        iosMain.dependencies {
            implementation("io.ktor:ktor-client-darwin:3.0.0")
            implementation("app.cash.sqldelight:native-driver:2.0.0")
        }
    }
}
```

## WebSocket Client Pattern
```kotlin
class WebSocketClient(private val tokenProvider: TokenProvider) {
    private val client = HttpClient { install(WebSockets) }

    suspend fun connect(url: String) = client.webSocketSession(url) {
        // First message: auth token
        send(Frame.Text(tokenProvider.getAccessToken()))
    }

    // Send Protobuf envelope as binary frame
    suspend fun send(session: WebSocketSession, envelope: Envelope) {
        session.send(Frame.Binary(true, envelope.encode()))
    }

    // Receive loop with reconnection
    suspend fun receiveLoop(session: WebSocketSession, onMessage: (Envelope) -> Unit) {
        for (frame in session.incoming) {
            when (frame) {
                is Frame.Binary -> onMessage(Envelope.ADAPTER.decode(frame.data))
                is Frame.Close -> break
                else -> {}
            }
        }
    }
}
```

## Local SQLite Schema (SQLDelight)
```sql
-- messages.sq
CREATE TABLE MessageEntity (
    message_id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL,
    sender_id TEXT NOT NULL,
    content_type INTEGER NOT NULL,
    text_content TEXT,
    media_url TEXT,
    sequence_num INTEGER NOT NULL,
    edit_version INTEGER DEFAULT 0,
    is_deleted INTEGER DEFAULT 0,
    server_timestamp INTEGER NOT NULL,
    local_status TEXT DEFAULT 'PENDING'  -- PENDING, SENT, DELIVERED, READ, FAILED
);

CREATE INDEX idx_messages_conv ON MessageEntity(conversation_id, sequence_num DESC);
```

## Sync Engine
```kotlin
class SyncEngine(
    private val localDb: MessengerDatabase,
    private val wsClient: WebSocketClient
) {
    suspend fun syncConversation(convId: String) {
        val lastSeq = localDb.messagesQueries
            .lastSequence(convId).executeAsOneOrNull() ?: 0

        wsClient.sendSyncRequest(convId, lastSeq)
        // Response arrives via WebSocket → applied in receiveLoop
    }

    fun applyDelta(envelope: Envelope) {
        when (envelope.type) {
            SEND -> localDb.messagesQueries.insert(envelope.toEntity())
            EDIT -> localDb.messagesQueries.updateContent(...)
            DELETE -> localDb.messagesQueries.markDeleted(...)
            // ...
        }
    }
}
```

## Commands
```bash
./gradlew :shared:check              # Run tests
./gradlew :shared:build              # Build all targets
./gradlew :shared:generateSqlDelightInterface  # Regen DB code
```

## IMPORTANT
- ALL network calls must go through the shared module — platform UI should NEVER call APIs directly
- Coroutine scope: use viewModelScope (Android) / Task (iOS) — never GlobalScope
- UUIDv7 generation: use `com.benasher44:uuid` library for KMP-compatible UUID
- Offline-first: always write to local DB first, then sync to server
- Binary WebSocket frames for Protobuf — never JSON over WebSocket
