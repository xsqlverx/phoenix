# Phoenix

Phoenix is an offline study planner for Windows and Android. Schedule study tasks by date and time, mark them complete on either device and exchange changes without a server or subscription.

## Getting started

Use **Phoenix-Native** on Windows and **Phoenix-Android-preview** on Android from a successful [Phoenix builds run](https://github.com/xsqlverx/phoenix/actions/workflows/build.yml). The **Phoenix-Windows** artifact is the Tauri comparison prototype with sample content.

- **Windows** — Quit any previous Phoenix instance from its tray icon first. Run `phoenix-native.exe`. Press **P** or click **Calendar** to pick a day, scroll sessions and add entries. Expand an entry to edit it. Closing sends Phoenix to the tray. Left-click the tray icon to reopen or right-click to quit.
- **Android** — Swipe the week in Calendar or tap the date to jump. Use **+** to add an entry and tap a session to expand it. The top-right **Devices** button shows sync status once paired.
- **Motion** — Both versions retain the violet wave and glass dock. Windows pauses the wave after ten seconds without input. Motion controls are in **Sync** on Windows and **Devices** on Android.

## Keep your 0.2.1 entries

The 0.3.0 Android calendar preview installs separately. GitHub runners use temporary preview signing keys. Keep the old installation, APK, backup and private code until you've confirmed your entries. Windows reuses the same user profile.

1. If the old phone app is paired, use **Plan → Sync → Export encrypted file** there. If unpaired, first make a **Backup** in Windows Sync, transfer it to the phone and import it into the old app with the PC code to enable export.
2. In the new phone app, enter the original code in **Devices** and choose **Import and merge** for the phone export. Then connect to the PC below. Skip the file transfer if all your entries are already on Windows.

## Semester 2 preview

Choose **S2 class**, enter a subject, select the first class date and time and set the number of weeks from 1 to 24. Add one series per weekly time slot. Each occurrence becomes a separately completable calendar entry. An identical class or deadline on the same date at the same time is skipped. Choose **Deadline** for a single due item. The Review card prioritizes unfinished deadlines.

The timetable starts empty. Subject names come from your entries. Check the date and count before adding a series, as this preview does not yet support bulk editing or cancellation. Use the same preview version on both devices to retain subject metadata.

## Pair once over Tailscale

1. Connect both devices to your existing tailnet. On Windows open **Sync → Enable Tailscale sync**. Wait for the PC address, then choose **Show private code**.
2. In Android **Devices**, enter the PC’s Tailscale IPv4 address and both lines of the code as one 32-character value. Tap **Pair and sync**. If you already imported a backup using this code, leave the code field blank.
3. Leave Phoenix running on Windows, including in the tray. Android requests a two-way merge when opened, after edits and every 30 seconds in the foreground. Background sync is scheduled every 15 minutes and Android can defer it. Tap the status at the top and choose **Sync now** for an immediate exchange.

The PC listens on its Tailscale IPv4 address on TCP 47163. Keep that port private. If sync stalls, check Tailscale connectivity, firewall and tailnet permissions, and close any open PC editor. The first authenticated phone address is remembered. **Revoke & change code** clears it and turns off sync. Keep the original code separately for older backups.

For offline transfer use **Backup** and **Restore** on PC or **Export backup** and **Import and merge** on Android. Transfer the encrypted `.phx` file yourself. Imports merge independent tasks by identifier. Repeating an import is safe. For the same task, the greater revision wins. Equal revisions use a per-edit identifier to make both devices choose the same result. Dates and times are local wall-clock values. The preview accepts up to 2,000 tasks and years 2000–2099.

The pairing code represents a randomly generated 128-bit shared key. Files use AES-GCM with a fresh 12-byte nonce and authenticated format label. Windows protects local state with user-scoped DPAPI. Android uses an Android Keystore key and atomic app-private storage. Network exchanges authenticate a fresh PC challenge and bind the reply to the request.

## Engineering

- `desktop/native` contains the Windows client built with Rust, Win32, Direct2D and DirectWrite. `desktop/study` contains its calendar and exchange code.
- `android/app` contains the Kotlin Compose client. The animated background and dock build on the v0.1.1 design.
- `desktop/src-tauri` and `desktop/src` contain the earlier comparison prototype. The native client was selected after measuring process-tree memory, CPU, GPU and startup under the same workload.
- `design/navbar.html` and `design/agenda.html` are standalone visual references. Keep private material and test profiles out of Git.
- All compilation runs on GitHub-hosted runners through `.github/workflows/build.yml`. CI tests synthetic Rust–Kotlin file exchange in both directions, Windows storage protection and APK signatures. Device and live sync testing are manual.

For local artifact measurements on Windows, use `python -B desktop/measure.py PATH_TO_VERIFIED_EXE private/windows/UNUSED_RUN_NAME` with Python, pywin32, psutil and Pillow available. Keep the window visible until the automated run exits. The native benchmark uses an empty in-memory agenda. Keep all results private.
