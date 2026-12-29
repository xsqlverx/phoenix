# Phoenix

Phoenix is an offline study planner for Windows and Android. Schedule study tasks by date and time, mark them complete on either device and exchange changes without a server or subscription.

## Daily review (0.6.4)

Open Command on Windows or the Android home screen for up to three questions per local day. The 30 offline warm-ups cover C, maths and discrete maths. These are practice questions, not a claim about class coverage. Try answering from memory, then reveal the answer. Tomorrow schedules a retry for the next day. Got it increases the interval to 3, 7, 14 and then 30 days. Missed days do not add to the daily limit.

On Android, **Add a class topic** saves a confirmed topic under the selected subject. Confirmed topics take priority over warm-ups. Check these against your own notes. Predicted lessons stay out until confirmed. If today's round is full, the topic waits for the next available round. Review records sync with the encrypted agenda and survive .phx export. Update both devices for this feature. Reviews never mark assignments complete or add focus minutes.

## Getting started

Use **Phoenix-Native** on Windows and **Phoenix-Android-preview** on Android from a successful [Phoenix builds run](https://github.com/xsqlverx/phoenix/actions/workflows/build.yml). The **Phoenix-Windows** artifact is the Tauri comparison prototype with sample content.

- **Windows** — Quit any previous Phoenix instance from its tray icon first. Run `phoenix-native.exe`. Press **P** or click **Calendar** to pick a day, scroll sessions and add entries. Expand an entry to edit it. Closing sends Phoenix to the tray. Left-click the tray icon to reopen or right-click to quit.
- **Android** — Swipe the week in Calendar or tap the date to jump. Use **+** to add an entry and tap a session to expand it. The top-right **Devices** button shows sync status once paired.
- **Motion** — Both versions retain the violet wave and glass dock. Windows pauses the wave after ten seconds without input. Motion controls are in **Sync** on Windows and **Devices** on Android.

## AISAT CSE semester 2 · Phase 2 source preview

## Stable releases from 0.5.0

Install the matching Android and native Windows files from [Releases](https://github.com/xsqlverx/phoenix/releases/latest). Quit the old desktop tray process first. Today suggests one task when you choose a window. Each device remembers its preferred minutes locally. Class and exam times limit the available window.

Keep your Android preview installed. In its Devices sheet, pair with your own PC if necessary, sync and export an encrypted .phx backup. Keep the matching pairing code private. In the new Phoenix app, enter that code under Devices, choose Import and merge, then pair and sync. Check your calendar and S2 records before disconnecting the old preview. Copy PDFs separately. Local settings and pending suggestions stay in the preview.

Future Android releases keep dev.kenaz.phoenix.stable and the pinned signing certificate. Increase both versionCode and versionName and the matching workflow assertion. Publish the signed artifact as Phoenix-X.Y.Z.apk under vX.Y.Z. Today checks GitHub periodically on entry. Devices also offers a manual check. Android requires approval to install each update.

Open **S2** on either device. Choose the subject, enter faculty, total credited attendance including duty leave, hours held, duty leave, CIA and expected ESE. Save before switching subjects. The standard attendance projection uses 75% without individual relaxations. GP assumes exam eligibility and requires 40% of ESE and 50% overall. SGPA waits for all seven graded courses (22 credits). Health and Wellness earns one credit outside SGPA. Enter whole marks and hours. Concurrent edits to the same course follow the calendar revision rule.

Sources are the [regular CSE curriculum, page 2](https://aisat.ac.in/wp-content/uploads/2026/08/CSE_CURRICULUM_2026.pdf?swcfpc=1), [AISAT 2026 regulations, R 7.10, 7.21 and 9](https://aisat.ac.in/wp-content/uploads/2026/11/5.-AISAT-BTech-Regulation-2026_final-1.pdf) and [syllabus index](https://aisat.ac.in/autonomous/aisat/). S2 modules, staff and dates are unpopulated until supplied. In Android **S2 → subject → Edit course → Paste Linways attendance**, paste seven columns in report order (serial, subject, credited hours, total hours, duty leave, two percentages). Use tabs, simple comma or semicolon separators, or one text row per line. Review the matches before saving. Conflicting totals for one course are skipped. Include duty leave only once. Phoenix does not log into Linways.

- Use **+** to schedule recurring classes, assignments, lab records, submissions and exams. On Windows cycle types with the arrows. New classes and older entries without a duration default to 45 minutes. Set 1–720 minutes per continuous class or weekly slot. Enter separate slots around breaks. Holidays hide classes and estimates until marked done. A completed submission is a local checklist item. Phoenix never submits coursework.
- In Android **S2 → subject → Planner**, paste ordered topics, one per line. Bullets and numbered list prefixes are removed. Preview one estimate per upcoming unplanned class. Use **Confirm predicted topic** only after the lecture. Estimates are snapshots. Check dates after timetable changes.
- On Android share a PDF to Phoenix and choose a subject. On Windows open **S2 → subject → PDF folder** and place a PDF there. The next paired sync copies ordinary PDFs up to 10 MB in both directions. Use only files intended for both devices. The folder under your Windows profile at **Documents/Phoenix/course code** stores readable files. Links and nested folders are excluded. A content hash identifies each file within a subject. Same content under a different name transfers once, different versions are kept, and removing a copy on only one side can restore it on the next sync. Android offers **Save copy** in the course planner. Legacy Windows builds only accept uploads.
- **Devices → WhatsApp groups** accepts individual exact group titles. Android notification access is broad. Filtering runs locally on standard WhatsApp group notifications. Identical group titles cannot be distinguished. Hidden text, missing group metadata and summaries may prevent detection. Removing a group stops new matches. Revoke notification access in Android settings to stop delivery entirely.
- **+** shows pending deadline suggestions with the source group, date, category and detected course code. Phoenix retains no message body. It deduplicates normalized text and date against pending items and the last 512 reviewed fingerprints. Cancel keeps the suggestion. Saving or dismissing removes it. Supported dates include today, tomorrow and day/month/four-digit year. Verify title and time yourself.
- Optional reminders run between 7 am and 8 pm and skip scheduled class intervals. Android may defer the 15-minute background work. Breaks and holidays permit reminders but never guarantee immediate delivery.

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
