# mobile/ios/ — iOS App (SwiftUI)

## Current Status: 0% — Not Started
- Directory created, no implementation yet
- Planned for Phase 7 (after web-client and desktop-client)
- iOS-first: developer uses iPhone for testing

## Purpose
Native iOS messaging client using SwiftUI. Communicates directly with the backend via REST API + WebSocket (no KMP shared layer — standalone Swift).

## Tech Stack
- **SwiftUI** for UI (iOS 17+)
- **Swift Protobuf** (apple/swift-protobuf) for encoding/decoding Envelope messages
- **URLSession** for REST API calls
- **URLSessionWebSocketTask** for real-time messaging
- **SwiftData** or Core Data for local message cache
- **Keychain** for secure token storage

## Architecture: MVVM
```
SwiftUI View → ViewModel (@Observable) → Service Layer → REST API / WebSocket
```

No KMP shared module — all logic is native Swift for simplicity and faster iteration.

## Screen Structure
```
Messenger/
├── MessengerApp.swift          # @main, navigation root
├── Views/
│   ├── Auth/
│   │   └── LoginView.swift     # Phone + OTP flow
│   ├── Conversations/
│   │   ├── ConversationListView.swift
│   │   └── ConversationRow.swift
│   ├── Chat/
│   │   ├── ChatView.swift
│   │   ├── MessageBubble.swift
│   │   └── ChatInputBar.swift
│   ├── Group/
│   │   ├── GroupInfoView.swift
│   │   └── GroupCreateView.swift
│   └── Profile/
│       └── ProfileView.swift
├── ViewModels/
│   ├── ConversationListViewModel.swift
│   ├── ChatViewModel.swift
│   └── AuthViewModel.swift
├── Services/
│   ├── APIClient.swift         # REST calls to api-gateway
│   ├── WebSocketClient.swift   # Binary WS to connection-server
│   ├── ProtoHelper.swift       # Protobuf encode/decode
│   └── AuthManager.swift       # Token storage + refresh
└── Resources/
```

## Connection to Backend
```
REST:      http://localhost:9090/api/v1/*       → api-gateway
WebSocket: ws://localhost:9091/ws               → connection-server
Media:     http://localhost:9000/*              → MinIO (presigned URLs)
```

## Commands
```bash
# Build via Xcode
open mobile/ios/Messenger.xcodeproj

# Or command line
cd mobile/ios
xcodebuild -scheme Messenger -sdk iphonesimulator build
```

## IMPORTANT
- Minimum deployment target: iOS 17
- Use @Observable (Swift 5.9+) instead of ObservableObject
- Binary WebSocket frames for Protobuf (not Text frames)
- JWT stored in Keychain (not UserDefaults)
- Test on iPhone simulator and physical device
