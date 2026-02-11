# mobile/ios/ — iOS App (SwiftUI)

## Purpose
Native iOS UI using SwiftUI. All business logic from `mobile/shared/` KMP module accessed via generated Objective-C/Swift bridging.

## Architecture: MVVM + KMP Bridging
```
SwiftUI View → ViewModel (ObservableObject) → KMP shared module (via SKIE or KMP-NativeCoroutines)
      ↑                                                          │
      └──── @Published properties ←───────────────────────────────┘
```

## KMP → Swift Interop
Use SKIE (by Touchlab) for seamless Kotlin coroutine → Swift async/await bridging:
```swift
// Kotlin Flow → Swift AsyncSequence
for await message in sharedRepository.observeMessages(conversationId).asyncSequence {
    self.messages = message
}
```

## Screen Structure
```
Messenger/
├── MessengerApp.swift          # @main, navigation root
├── Views/
│   ├── Auth/
│   │   └── LoginView.swift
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
│   ├── PushNotificationHandler.swift  # APNs
│   └── BackgroundSyncManager.swift    # BGTaskScheduler
├── Extensions/
│   └── KMPBridge.swift               # KMP type adapters
└── Resources/
```

## Push Notifications (APNs)
```swift
class PushNotificationHandler: NSObject, UNUserNotificationCenterDelegate {
    func registerForPush() {
        UNUserNotificationCenter.current().requestAuthorization(options: [.alert, .badge, .sound])
        UIApplication.shared.registerForRemoteNotifications()
    }

    func application(_ app: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        let tokenString = token.map { String(format: "%02.2hhx", $0) }.joined()
        // Send to server
    }
}
```

## iOS-Specific Features
- **Notification Service Extension**: Decrypt/modify notifications before display
- **CallKit**: For incoming VoIP call UI integration (Phase 4)
- **Share Extension**: Share content from other apps to messenger (Phase 4+)
- **Keychain**: Secure storage for auth tokens (via KMP iosMain)

## Commands
```bash
cd mobile/ios
xcodebuild -scheme Messenger -sdk iphonesimulator build
# Or open Messenger.xcodeproj in Xcode
```

## IMPORTANT
- Minimum deployment target: iOS 16
- KMP shared framework is embedded via SPM or CocoaPods
- Use @MainActor for all ViewModel classes
- Follow Apple Human Interface Guidelines
- Test on both iPhone and iPad layouts
