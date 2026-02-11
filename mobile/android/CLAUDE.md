# mobile/android/ — Android App (Jetpack Compose)

## Purpose
Native Android UI using Jetpack Compose. All business logic comes from `mobile/shared/` KMP module.

## Architecture: MVVM + Unidirectional Data Flow
```
Compose UI → ViewModel → Use Cases (shared) → Repository (shared) → WebSocket/API/LocalDB
     ↑                                                                        │
     └──── StateFlow<UiState> ←─────────────────────────────────────────────────┘
```

## Key Dependencies
```kotlin
// app/build.gradle.kts
dependencies {
    implementation(project(":shared"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.navigation:navigation-compose")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose")
    implementation("io.insert-koin:koin-androidx-compose")
    implementation("io.coil-kt:coil-compose")        // image loading
    implementation("com.google.firebase:firebase-messaging")  // FCM
    implementation("com.google.accompanist:accompanist-permissions")
}
```

## Screen Structure
```
app/src/main/kotlin/com/messenger/android/
├── MessengerApp.kt          # NavHost, theme
├── ui/
│   ├── auth/
│   │   ├── LoginScreen.kt
│   │   └── LoginViewModel.kt
│   ├── conversations/
│   │   ├── ConversationListScreen.kt
│   │   └── ConversationListViewModel.kt
│   ├── chat/
│   │   ├── ChatScreen.kt           # Message list + input
│   │   ├── ChatViewModel.kt
│   │   ├── MessageBubble.kt        # Single message composable
│   │   └── MediaPicker.kt
│   ├── group/
│   │   ├── GroupInfoScreen.kt
│   │   └── GroupCreateScreen.kt
│   ├── profile/
│   │   ├── ProfileScreen.kt
│   │   └── SettingsScreen.kt
│   └── components/                  # Reusable composables
│       ├── Avatar.kt
│       ├── TypingIndicator.kt
│       └── ReadReceipt.kt
├── service/
│   ├── MessengerFirebaseService.kt  # FCM token + notification handling
│   └── SyncWorker.kt               # WorkManager for background sync
└── di/
    └── AppModule.kt                 # Koin Android module
```

## Navigation
```kotlin
NavHost(navController, startDestination = "conversations") {
    composable("login") { LoginScreen() }
    composable("conversations") { ConversationListScreen() }
    composable("chat/{conversationId}") { ChatScreen(it.arguments?.getString("conversationId")) }
    composable("group/{groupId}") { GroupInfoScreen(...) }
    composable("profile") { ProfileScreen() }
}
```

## Push Notifications (FCM)
```kotlin
class MessengerFirebaseService : FirebaseMessagingService() {
    override fun onNewToken(token: String) {
        // Send to server: PUT /api/v1/devices/me/push-token
    }
    override fun onMessageReceived(message: RemoteMessage) {
        // Show notification if app in background
        // Trigger sync if app in foreground
    }
}
```

## Background Sync
Use WorkManager for periodic sync:
```kotlin
class SyncWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result {
        val syncEngine = get<SyncEngine>()  // Koin
        syncEngine.syncAll()
        return Result.success()
    }
}
// Schedule: every 15 minutes, requires network
```

## Commands
```bash
./gradlew :android:app:installDebug       # Install on device/emulator
./gradlew :android:app:assembleRelease    # Build release APK
./gradlew :android:app:testDebugUnitTest  # Run unit tests
```

## IMPORTANT
- ALL business logic is in the shared KMP module — ViewModels only handle UI state
- Use `collectAsState()` to observe Flows from shared module
- Follow Material 3 design guidelines
- Handle permission requests (camera, microphone, storage) with Accompanist
- Test on API 26+ (minSdk = 26)
