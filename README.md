# Phoenix

Personal study assistant for Android (Kotlin and Jetpack Compose) and Windows (Tauri, React and TypeScript). Both entry screens currently show a temporary title.

## Cloud builds

Use GitHub Actions → Phoenix builds → Run workflow after connecting a GitHub repository. Changes to either app or the workflow on main also start builds. Hosted Linux produces Phoenix-Android-debug and hosted Windows compiles React and Rust together to produce Phoenix-Windows. Download artifacts from the run page. The Windows executable requires WebView2. The Android debug signing key is temporary on each clean runner and needs a stable replacement before relying on in-place upgrades.

## Design

Open design/navbar.html directly in a browser for the standalone interaction study. See design/direction.md for reference notes. Original reference files are local to design/references/ and excluded from Git. Keep private study data under private/.
