# Year Craft — Android Companion (Planned Project-Local Layout)

Status: **Scaffold planned — blocked on project-local Android SDK/JDK/Gradle setup on `D:`.**

## Workspace Isolation Rules
- Keep all Android source files inside `D:\My Projects\YearCraft\android\`.
- Do NOT install Android Studio, SDK, JDK, or Gradle caches on `C:`.
- Reuse `D:\Tools\Rust` for any shared Rust/Tauri 2 Android build targets.
- Never use Accessibility Services to bypass Android overlay restrictions.

## Planned Capabilities
- Native notification channels & scheduled reminders (`WorkManager` / `AlarmManager`).
- Explicit user-authorized floating Sprout overlay (`SYSTEM_ALERT_WINDOW`).
- Offline queue & authenticated sync against the Year Craft backend.
- Optional Health Connect integration with granular consent.
