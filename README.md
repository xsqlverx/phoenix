# Phoenix

Phoenix is an offline study planner for Windows and Android. Schedule study tasks by date and time, mark them complete on either device and exchange changes without a server or subscription.

## Getting started

Use **Phoenix-Native** on Windows and **Phoenix-Android-preview** on Android from a successful [Phoenix builds run](https://github.com/xsqlverx/phoenix/actions/workflows/build.yml). The **Phoenix-Windows** artifact is the Tauri comparison prototype with sample content.

- **Windows** — Run `phoenix-native.exe`. Press **P** or click **Plan +** to open the agenda. Use **1–4** or the arrow keys to switch tabs. Closing the window sends it to the tray. Left-click the tray icon to reopen or right-click it to quit.
- **Android** — Install the preview APK. Tap **Plan** or the dashboard card to add a task. Tap the date to choose a day, use the arrows to move by one day and check a task to complete it.
- **Motion** — Both planners have a motion preference. Windows slows the wave after eight seconds and stops the animation timer after ten seconds. The clock can still update once per minute. Minimize or close to release drawing resources.

The Android study preview uses a separate application ID from the original UI preview. Clean GitHub runners use temporary signing keys. Keep the exact APK you installed. Android can reject an in-place update signed by another runner. Export your data and retain access to the pairing code before changing installations. A stable signing identity is still needed for routine updates.

## Semester 2 preview

Choose **S2 class**, enter a subject, select the first class date and time and set the number of weeks from 1 to 24. Add one series per weekly time slot. Each occurrence becomes a separately completable calendar entry. An identical class or deadline on the same date at the same time is skipped. Choose **Deadline** for a single due item. The Review card prioritizes unfinished deadlines.

The timetable starts empty. Subject names come from your entries. Check the date and count before adding a series, as this preview does not yet support bulk editing or cancellation. Use the same preview version on both devices to retain subject metadata.

## Pair and exchange changes

1. On Windows, open **Plan + → Pair** to display a private 32-character code. Keep it separate from exported files.
2. Choose **Export file**. Move the resulting `.phx` file to your phone using a method you control, such as USB.
3. On Android, open **Plan → Sync**, enter the code and choose **Import and merge**. A successful authenticated import saves the pairing.
4. After editing on the phone, choose **Export encrypted file**. Move it back and select **Import file** on Windows. Export again from Windows and import on Android to bring both copies up to date.

File transfer is manual. Each file is a snapshot. Imports merge independent tasks by identifier. Repeating an import is safe. For the same task, the greater revision wins. Equal revisions use a per-edit identifier to make both devices choose the same result. Dates and times are local wall-clock values. The preview accepts up to 2,000 tasks and years 2000–2099.

The pairing code represents a randomly generated 128-bit shared key. Files use AES-GCM with a fresh 12-byte nonce and authenticated format label. Windows protects local state with user-scoped DPAPI. Android uses an Android Keystore key and atomic app-private storage. **Change code** rotates the shared key. Earlier files still need their original code.

## Engineering

- `desktop/native` contains the Windows client built with Rust, Win32, Direct2D and DirectWrite. `desktop/study` contains its calendar and exchange code.
- `android/app` contains the Kotlin Compose client. The animated background and dock build on the v0.1.1 design.
- `desktop/src-tauri` and `desktop/src` contain the earlier comparison prototype. The native client was selected after measuring process-tree memory, CPU, GPU and startup under the same workload.
- `design/navbar.html` is the standalone visual reference. Keep private material and test profiles out of Git.
- All compilation runs on GitHub-hosted runners through `.github/workflows/build.yml`. CI tests synthetic Rust–Kotlin file exchange in both directions, Windows storage protection, APK signatures and calendar persistence on an Android emulator.

For local artifact measurements on Windows, use `python -B desktop/measure.py PATH_TO_VERIFIED_EXE private/windows/UNUSED_RUN_NAME` with Python, pywin32, psutil and Pillow available. Keep the window visible until the automated run exits. The native benchmark uses an empty in-memory agenda. Keep all results private.
