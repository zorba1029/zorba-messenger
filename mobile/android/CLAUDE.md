# mobile/android/ — Android App (Kotlin + Jetpack Compose)

## Current Status: 0% — Not Started
- Directory created, no implementation yet
- Standalone Kotlin app — NO KMP shared layer
- Testing via Android Emulator (developer uses iPhone)

## Purpose
Native Android messaging client using Jetpack Compose. Communicates directly with the backend via REST API + WebSocket. Fully independent from the iOS codebase.

## Tech Stack
- **Kotlin** with Coroutines + Flow
- **Jetpack Compose** for UI
- **Retrofit** + OkHttp for REST API calls
- **OkHttp WebSocket** for real-time messaging (binary frames)
- **Wire** or **protobuf-javalite** for Protobuf encoding/decoding
- **Room** for local message cache
- **DataStore** for preferences (tokens, settings)
- **Hilt** for dependency injection
- **Coil** for image loading

## Architecture: MVVM + Repository
```
Compose UI → ViewModel (StateFlow) → Repository → REST API / WebSocket / Room DB
```

No KMP shared module — all logic is native Kotlin for simplicity.

## Package Structure
```
com.zorba.messenger/
├── MessengerApp.kt                # Application class, Hilt entry
├── ui/
│   ├── auth/
│   │   ├── LoginScreen.kt         # Phone + OTP flow
│   │   └── LoginViewModel.kt
│   ├── conversations/
│   │   ├── ConversationListScreen.kt
│   │   ├── ConversationListViewModel.kt
│   │   └── ConversationItem.kt
│   ├── chat/
│   │   ├── ChatScreen.kt
│   │   ├── ChatViewModel.kt
│   │   ├── MessageBubble.kt
│   │   └── ChatInputBar.kt
│   ├── group/
│   │   ├── GroupInfoScreen.kt
│   │   └── GroupCreateScreen.kt
│   ├── profile/
│   │   └── ProfileScreen.kt
│   └── theme/
│       └── Theme.kt
├── data/
│   ├── api/
│   │   ├── ApiClient.kt           # Retrofit service
│   │   └── AuthInterceptor.kt     # JWT header injection
│   ├── ws/
│   │   ├── WebSocketClient.kt     # OkHttp WebSocket (binary frames)
│   │   └── ProtoHelper.kt         # Protobuf encode/decode
│   ├── db/
│   │   ├── AppDatabase.kt         # Room database
│   │   └── MessageDao.kt
│   └── repository/
│       ├── AuthRepository.kt
│       ├── ChatRepository.kt
│       └── ConversationRepository.kt
├── di/
│   └── AppModule.kt               # Hilt modules
└── service/
    └── MessagingService.kt         # Firebase Cloud Messaging
```

## Connection to Backend
```
REST:      http://10.0.2.2:8080/api/v1/*       → api-gateway (10.0.2.2 = host from emulator)
WebSocket: ws://10.0.2.2:8081/ws               → connection-server
Media:     http://10.0.2.2:9000/*              → MinIO (presigned URLs)
```

## Build Commands
```bash
cd mobile/android
./gradlew assembleDebug           # Build debug APK
./gradlew installDebug            # Install on connected device/emulator
./gradlew test                    # Run unit tests
./gradlew connectedAndroidTest    # Run instrumented tests
```

## IMPORTANT
- Minimum SDK: API 26 (Android 8.0)
- Target SDK: API 34 (Android 14)
- Use `10.0.2.2` instead of `localhost` in Android Emulator
- Binary WebSocket frames for Protobuf (not Text frames)
- JWT stored in EncryptedSharedPreferences (not plain SharedPreferences)
- Test on emulator (developer doesn't have Android phone)
