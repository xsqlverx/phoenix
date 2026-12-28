# Phoenix — Vision, Architecture & Masterplan

> **Goal:** Make Phoenix the best personal academic & life execution system on the planet—one that knows your entire college reality, keeps working seamlessly when you miss a schedule, turns your Windows PC into a genuine command center, stays invisible in your pocket on Android, and never sells you a subscription or sends your life to a cloud server.

---

## 1. Why Phoenix Beats Everything Else in This Category

Most student/productivity apps fail for one of four reasons:

| App Category | Why It Fails Real College Life |
| --- | --- |
| **Blank-canvas suites** (Notion, Obsidian) | You spend 6 hours designing dashboards and 0 hours studying. Zero real scheduling, attendance, or recovery math. |
| **Cloud AI schedulers** (Motion, Reclaim) | Expensive subscriptions, slow web apps, privacy-invasive, zero understanding of college attendance cliffs, CIA/ESE grading, labs, or syllabus modules. |
| **Generic to-do apps** (Todoist, TickTick) | Flat lists with red "OVERDUE" guilt piles. Miss two days and you declare task bankruptcy and stop opening the app. |
| **College ERPs** (Linways, etc.) | Hostile, slow, read-only tables you only check after it's too late to save your 75% attendance. |

**Phoenix's unfair advantage** is combining four things nobody else puts together:

1. **College-native math** — attendance cliffs, duty leave, remaining-semester skip budgets, credit-weighted CIA/ESE/SGPA ROI, lab records, exam crunches, and syllabus mastery.
2. **Self-healing scheduling** — missing a morning, skipping a lecture, or taking a sick day never breaks your plan; Phoenix deterministically reflows it without guilt.
3. **Asymmetric devices** — **Android is the reflex** (1-tap capture, attendance, Lock-In, briefing, alerts). **Windows PC is the war room** (deep planning, keyboard speed, syllabus, PDFs, analytics, global command bar).
4. **Local-first, sovereign engineering** — zero mandatory cloud, zero accounts, zero tracking, AES-128-GCM encrypted sync over private Tailscale P2P, DPAPI/Android Keystore at rest, and a ~1 MB native Win32/Direct2D Windows client.

---

## 2. Five Non-Negotiable Laws

1. **Zero Guilt, Zero Doom-Debt.** Overdue work never piles up into a wall of shame. Missed tasks *reflow*, shrink, or prompt a calm decision (*keep / shrink / defer / drop*).
2. **Deterministic First.** Attendance math, SGPA projections, deadline alerts, conflict detection, and schedule reflow are pure, testable, deterministic algorithms. They never hallucinate and work in airplane mode.
3. **One Exact Brain Across Devices.** Phone and PC never disagree on streaks, deletions, focus minutes, course state, or filenames.
4. **Speed Is a Feature.** Opening Phoenix should feel like flicking a light switch. Never trade native Windows efficiency for WebView/Electron bloat.
5. **You Own Everything.** Encrypted `.phx` backups, plain `.ics` calendars, readable PDFs in normal folders, and zero dependency on AURA or any hosted backend.

---

## 3. Starting Point (Verified Snapshot)

Before building new layers, remember where the repo actually stands today:

- **`main` (`v0.5.0`, released):** Stable baseline with encrypted `.phx` backup/restore, Tailscale P2P sync, bidirectional PDF v2 sync, basic Today `Now` card, AISAT S2 attendance/SGPA, Linways paste (Android), topic predictor (Android), WhatsApp group notification filtering (Android), and verified Android self-updates.
- **`codex/morning-briefing` (`v0.6.1`, unmerged, CI green):** Major leap (+10,779 lines)—obsidian/sky/amber redesign, launcher icons, radial `CommandWheel`, Lock-In tunnel (optional pin + DND), 28-day consistency grid, streaks, 7-day momentum curve, natural-language quick capture, offline Android TTS morning briefing + boot-safe alarm, and a 5-tab Windows desktop shell (`Command`, `Day Timeline`, `S2 Academics`, `Briefing`, `Settings`) with PDF folder scanning.
- **`codex/windows-scroll-fix` (unmerged, CI green):** Contains Windows scroll stability, clock/date fixes, draft protection, and local removal not yet merged into `codex/morning-briefing`.

**Critical gaps on `0.6.1` right now:**
- No automatic rescheduling / missed-day recovery.
- No entry deletion or sync tombstones.
- `focusDays` / `focusMinutes` (`focus_minutes_log`) **do not sync** between PC and phone.
- Android `CaptureView` regressed recurring weekly `class` series, class duration chips, and `predicted`/`confirmed` topic creation.
- Hardcoded to one semester (AISAT CSE S2 2026) in both Rust and Kotlin.
- Windows lacks Linways import, topic/syllabus planning, spoken briefing, PDF filename preservation/preview, clipboard paste/cursor movement, global hotkey, and self-update.
- Single-slot `PENDING` request buffer in `desktop/native/src/link.rs` can drop concurrent incoming sync/PDF requests.
- `v0.6.1` is not on `main` or GitHub Releases, so Android's in-app updater cannot see it.

---

## 4. The Seven Pillars of a 10/10 Phoenix

### Pillar 1 — One Unbreakable Brain (Sync v2 & Data Model)

The sync layer must be boringly airtight before adding smarter planners.

- **Tombstones for deletion:** Never hard-delete synced entries. Add `deleted: bool` (or `deleted_at`) reconciled by the existing `(rev, stamp)` CRDT rule so deletes stick permanently across PC, phone, and offline `.phx` imports—with periodic garbage collection only after long retention.
- **Sync ALL execution telemetry:** Merge `focus_log` (per-day sessions: date, minutes, optional `entry_id` / `subject` / `area`) inside the authenticated sync envelope. Phone and PC must render identical streaks, 28-day grids, and 7-day momentum curves.
- **Series identity (`series_id`):** Every recurring class generated from one timetable slot shares a `series_id`. Enable *"Edit this occurrence"*, *"Edit this and future"*, and *"Cancel entire series"*—solving timetable changes in seconds.
- **Rich, backward-compatible `Entry` fields (all defaulted):**
  - `minutes`: preserve actual duration for *every* task type (stop resetting non-class edits to `45`).
  - `energy`: `deep` | `light` | `admin`
  - `area`: `academic` | `career` | `health` | `life`
  - `priority`: `critical` | `high` | `normal` | `low`
  - `module_id`: links classes, tasks, revisions, and PDFs to a syllabus unit.
  - `reschedules`: integer count tracking how many times an item slipped.
  - `locked`: boolean pin for fixed anchors (classes, exams, appointments) the reflow engine must never move.
  - `actual_minutes`: optional logged completion time for calibration.
- **Dynamic Semester & Regulation Profiles:** Move courses, credits, CIA/ESE split, pass floors, attendance threshold, and grading scale out of hardcoded constants into a synced **Academic Profile** (`profiles[]`). Ship `AISAT CSE 2026 · S2` as a preset, and let you create/archive S3, S4, …, S8 or import a JSON profile with zero code changes.
- **Resilient pairing & backups:**
  - Replace the single-slot `PENDING` buffer in `desktop/native/src/link.rs` with a bounded queue.
  - Bind peer identity to the shared cryptographic key (not just a hardcoded first Tailscale IPv4) so a reassigned tailnet IP never forces a full key rotation.
  - Keep automatic rolling encrypted local snapshots (last 7 days + pre-migration backup) before any destructive schema upgrade or restore.
- **Preserve PDF metadata across sync:** Include original sanitized filename + module tag in the PDF v2 manifest so Windows no longer drops incoming Android filenames to `{sha256}.pdf`, while still keeping content-hash deduplication and strict path safety.

---

### Pillar 2 — The Self-Healing Schedule (Reflow Engine)

**This is the signature feature.** Life breaks schedules every week. Phoenix should be the first student app that handles that *gracefully and instantly*.

- **Deterministic constraint solver** (implemented identically in Rust `desktop/study` and Kotlin, validated against shared golden test fixtures):
  - **Fixed anchors (immovable):** lectures, labs, exams, personal appointments, sleep window, configured meal/commute buffers.
  - **Flexible work (movable):** study blocks, assignments, lab records, revision check-ins, coding/project blocks, errands.
  - **Energy matching:** put `deep` tasks (C, Math, Discrete, DSA) inside your peak window; put `light`/`admin` tasks (formatting records, organizing PDFs, emails) in low-energy slots.
  - **Safety margins:** target completion **24 hours before** a submission/exam deadline whenever capacity permits.
- **One-tap *"Rebuild My Day"*:**
  - Triggered when you wake up late, skip a block, finish early, or add an unexpected lab.
  - Shows a **clean before → after diff preview** with a 1-line reason for each change (*"Moved Discrete practice to 18:30 — Maths class ran over; buffer preserved"*).
  - Requires one confirm tap to apply—never silently scrambles your day behind your back.
- **Three Pacing Modes (Switch Anytime):**
  - **Standard** — balanced academics + career + health anchors.
  - **Crunch (Exam / Submission Week)** — protects sleep floor, pauses low-priority habits, reallocates free hours to highest-ROI exam modules and approaching deadlines.
  - **Recovery (Sick / Burned Out / Zero Energy)** — cuts today down to the **1–2 survival moves** (protecting attendance cliffs + anything due within 24h) and spreads remaining work gently across the next 4–7 days.
- **Auto-Chunking:** Tasks estimated > 60 min can be split automatically into focused blocks (`45m` / `50m`) across available days before the deadline, instead of looming as an intimidating 4-hour block.
- **Slip-Count Honesty (`reschedules >= 3`):** If a task keeps getting pushed, Phoenix stops silently moving it and offers four calm buttons:
  - *Shrink to a 10-minute starter*
  - *Break into smaller steps*
  - *Park in backlog / next weekend*
  - *Drop it*
- **Time-Reality Calibration:** Track `estimated_minutes` vs `actual_minutes` from Lock-In sessions. Once enough samples exist per task kind/subject, gently suggest smarter defaults (*"Lab records average 82 min, not 45 min — update future estimates?"*).

---

### Pillar 3 — Total Academic Intelligence (The "Cook College" Engine)

Everything a serious engineering student needs to stay ahead *all semester*, not panic the night before internals.

- **Attendance War Room:**
  - Current `%`, exact hours to reach `75%` (or custom profile threshold), exact buffer hours, and duty/medical leave tracked cleanly without double-counting.
  - **Remaining-semester skip budget:** Using your actual scheduled recurring classes until semester end, compute *"You can still miss N Physics classes and stay ≥ 75%."*
  - **"What-If" Simulator:** Toggle hypothetical future days/classes (*"What happens if I take Friday off?"*) and see every affected course light up immediately.
  - **Exact-time parity:** Linways 7-column paste import on **both Android and Windows**.
  - **1-tap Class-End Check-in (Android):** Two minutes after a scheduled lecture ends (never during!), one quiet notification: `Maths II ended — [Attended] [Missed] [Cancelled]`. Zero manual tracking drift all semester.
- **Syllabus & Mastery Graph:**
  - Each course contains **Modules → Topics** (populated by pasting a syllabus list once, or editing manually).
  - Each topic moves through clear states: `Untaught` → `Taught` → `Notes Ready` → `Practiced` → `Mastered`.
  - Classes link forward to topics (real coverage tracking—not just snapshots); PDFs, PYQs, and lab manuals tag directly to modules.
- **Credit-Weighted SGPA / Grade-ROI Optimizer:**
  - Combine locked CIA marks, expected ESE, pass floors (40% ESE / 50% total), credit weight, and remaining unmastered modules.
  - Answer the single highest-value question during exam prep: **"Where does my next 2 hours give the biggest SGPA jump?"**
  - Clearly flag *pass-risk courses* (danger of missing 40% ESE or 50% overall) before *grade-bump courses*.
- **Built-in Spaced Revision (FSRS-lite, 100% local):**
  - When a topic becomes `Taught` or `Practiced`, schedule tiny 10–15 minute recall check-ins (e.g., Day 1 → Day 3 → Day 7 → Pre-Internal → Pre-ESE) fed right into the Reflow Engine.
  - One tap rates recall (`Blank` / `Fuzzy` / `Solid`) and updates the next interval + topic mastery state.
- **Exam Blueprint Mode:**
  - Attach an exam date + covered modules to any subject.
  - Phoenix computes **total free study hours available** before the exam (respecting classes, sleep, and other exams), compares it against unmastered topics, auto-generates a paced countdown schedule (learn → practice → PYQ → light final review), and warns early if your plan is mathematically impossible.
- **20-Second Onboarding Importers:**
  - Bulk timetable paste/CSV importer (define a whole week's classes in one paste).
  - Standard `.ics` calendar import & export.
  - Keep WhatsApp local group notification filtering (opt-in, zero message bodies stored) and add *"Create event from selected text"* / Android Share-Sheet text capture.

---

### Pillar 4 — Windows PC as the Unfair-Advantage Command Center

The laptop should feel *radically* more powerful than the phone—worth opening every single day.

- **Global Command Bar (`Ctrl+Alt+Space`):** A tiny, instant, frosted-glass palette over *any* Windows app:
  - Quick capture (`"discrete assignment friday 11pm"`)
  - Jump to any course, PDF, or syllabus module
  - Start a Lock-In timer on your top task
  - Trigger *"Rebuild My Day"*
  - Log attendance (`"att c+"`, `"miss phy"`)
  - Search everything offline in milliseconds
- **Full Desktop Ergonomics:** Real clipboard (`Ctrl+V` / `Ctrl+C`), arrow-key cursor + selection, `Ctrl+Z` / `Ctrl+Y` undo/redo, date editing on every task, **Copy** button for the pairing code, and mouse + keyboard parity across all 5 tabs (`Ctrl+K` command palette, `1–5` views, arrow navigation).
- **Floating Lock-In Mini-HUD:** An ultra-light, optional always-on-top corner pill during focus sessions (task title + countdown + pause/done/extend). Zero clutter while coding or reading PDFs.
- **Opt-In Focus Environment (Zero Spyware):** During Windows Lock-In, optionally enable Windows Focus Assist / Do Not Disturb and warn gently if a user-listed distraction app/window stays focused for > 15 seconds. Everything stays local and user-configured.
- **Time-Block Week View & 16-Week Crunch Heatmap:**
  - **Week Canvas:** Drag tasks onto time slots, drag bottom edges to resize durations, see free gaps and commute/break buffers visually.
  - **Semester Heatmap:** One glance across the next 16 weeks showing exact collision weeks (internals + 3 lab records + hackathon) *weeks before they hit*.
- **Real PDF Study Workspace:**
  - Preserved filenames, course + module filters, full-text local search/indexing (optional on demand, never polling idle disk), open directly in your preferred viewer or lightweight built-in preview, and track last-read page / status (`Unread` / `In progress` / `Reviewed`).
- **Full Feature Parity + PC Exclusives:**
  - Linways paste importer on Windows.
  - Full syllabus/module editor + topic coverage manager on Windows.
  - Offline spoken morning briefing using Windows OneCore / SAPI TTS.
  - Verified Windows self-updater (`SHA-256` digest check + GitHub Releases, matching Android's `Updates.kt`, with atomic swap & rollback).

---

### Pillar 5 — Android as the Zero-Friction Reflex

Fast, calm, battery-sipping, thumb-friendly.

- **Restore full scheduling in `CaptureView`:** Fix the `0.6.1` regression immediately—bring back `class` creation, weekly repeat count (`1–24`), duration presets (`45/90/135/180`), and `predicted`/`confirmed` topic actions without losing the sleek natural-language input.
- **Sub-2-second surfaces:**
  - Home-screen widgets: *Next Class + Riskiest Attendance*, *Today's Top Move + Lock-In*, *Quick Capture*.
  - Quick Settings tile to launch Lock-In from anywhere.
  - Share sheet for PDFs *and* plain text/links (turn a forwarded message into a task in 1 tap).
- **Smart Morning Briefing (Read or Offline Audio):** Tight, ~45-second structure:
  1. Today's fixed lectures & duration.
  2. Attendance alerts (only courses below threshold or ≤ 1 safe skip left).
  3. Deadlines/exams today & next 72 hours.
  4. *What slipped yesterday* (and the 1-tap reflow suggestion).
  5. *One realistic intention* for today.
- **Silent, Respectful Triggers:**
  - Class-end 1-tap attendance check-in.
  - Reminders strictly in your active hours, always quiet during scheduled classes/exams/Lock-In.
  - Keep `RECEIVE_BOOT_COMPLETED`, `MY_PACKAGE_REPLACED`, `TIME_SET`, and `TIMEZONE_CHANGED` handling so alarms never silently die.
- **Zero idle drain:** No polling loops when backgrounded; clean WorkManager scheduling + exact alarm only for the opt-in briefing.

---

### Pillar 6 — The "Whole Life" Operating System (Without Bloat)

College isn't just GPA—you want Phoenix to keep *your life* on track too, without turning into a sprawling mess.

- **Four Crisp Life Areas (filterable everywhere):**
  - `Academics` — classes, attendance, CIA/ESE, syllabus, labs, exams.
  - `Career & Build` — side projects, DSA/coding, internships, hackathons, portfolios.
  - `Health & Body` — workouts, sleep anchor, walking/sports, medical reminders.
  - `Life & Admin` — errands, bills, family, reading, personal commitments.
- **Non-Negotiable Anchors (3–6 Habits Max) with *"Never Miss Twice"*:**
  - Track only the few habits that actually change your life (e.g., *Sleep by 11:30*, *Code 45m*, *Train*, *Read 15m*).
  - Missing **one** day never zeroes a streak—Phoenix marks it as a neutral *grace day* and makes Day 2 the gentle priority. That single rule eliminates the #1 reason people quit habit trackers.
- **5-Minute Sunday Weekly Reset:**
  - Guided 4-card flow (on PC or Android):
    1. **Reality Check:** Planned vs completed hours, total Lock-In minutes, attendance delta per course, top slipped task.
    2. **Sweep:** Triage leftovers (`Do this week` / `Shrink` / `Defer` / `Drop`) so Monday starts *100% clean*.
    3. **Look Ahead:** Next 14 days' crunch points (exams, lab submissions, attendance risk).
    4. **Top 3 Outcomes:** Pick 3 concrete wins across Academics + Career + Health for the coming week.
- **Capacity-Aware Life Balancing:** Career projects and optional goals schedule cleanly into *remaining* free capacity after academic deadlines and sleep anchors are protected—so you make steady progress on side projects *without* bombing exams, and pull back automatically during Crunch Mode.

---

### Pillar 7 — Engineering Discipline, Quality & Performance

What separates a cool personal project from software that feels indestructible for 4 years of college.

- **Single source of truth on `main`:** Merge feature branches cleanly, cut real versioned GitHub Releases (`vX.Y.Z`) matching both APKs and EXEs so auto-update works reliably, and retire or move the unused Tauri comparison prototype out of CI.
- **Cross-Platform Golden Fixture Tests (CI):**
  - One folder of shared JSON test vectors tested by **both** Rust (`cargo test`) and Kotlin (`:app:testDebugUnitTest`):
    - Entry validation & serialization
    - Merge + tombstone conflict resolution
    - `focus_log` merge & streak calculation
    - Attendance cliff, duty leave, skip budget, & SGPA math
    - Reflow solver scenarios (late wake, holiday override, crunch mode, recovery mode, chunking, impossible exam plan)
    - Natural-language quick capture parsing
    - FSRS-lite revision intervals
- **Dedicated tests for currently untested modules:**
  - `desktop/native/src/link.rs` (concurrent requests, challenge binding, replay rejection, peer rebind)
  - `desktop/native/src/materials.rs` (PDF v2 RPC, manifest filename metadata, symlink/reparse rejection, traversal safety)
  - `android/.../Updates.kt` (semver comparison, downgrade rejection, digest/cert validation)
- **Performance Budgets (Enforced, Never Assumed):**
  - Windows Native: single native binary `< 2–3 MB`, idle CPU `~0%`, idle RAM `< 40 MB`, waves sleep when idle, instant startup.
  - Android: smooth 60/120 Hz dock/wheel/scroll, zero ANRs, zero unbounded memory caches, no background battery abuse.
- **Full GitHub CI Build Pipeline:** All compilation stays on GitHub-hosted runners per `AGENTS.md` (Linux for Rust `study` + Android signed APK, Windows for `phoenix-native.exe`), with pinned APK signer verification and release asset hashes.

---

## 5. Optional Local-Only Intelligence Layer (Strictly Opt-In, Never Required)

Once Pillars 1–7 are rock solid, Phoenix can add a **pluggable local AI bridge** (e.g., talking to a local Ollama/llama.cpp server on your own PC—zero cloud keys, zero student records leaving your machine):

- Drop in a **syllabus PDF** → propose structured Modules & Topics for you to approve.
- Drop in **unit notes / PDF** → generate concise active-recall quiz prompts / flashcards linked straight to your FSRS-lite revision queue.
- Paste a messy **WhatsApp announcement or circular** → propose structured timetable shifts / holidays / exam dates (always behind a human review diff!).
- **Golden rule:** If the local AI server is off or uninstalled, **100% of Phoenix keeps working identically.**

---

## 6. Phased Execution Roadmap

| Phase | Target | Focus | Concrete Exit Criteria |
| --- | --- | --- | --- |
| **Phase 0** | `v0.6.2` | **Unify & Fix Regressions** | Reconcile `codex/windows-scroll-fix` + `codex/morning-briefing` → `main`. Restore `class`/duration/weekly repeat/`predicted`/`confirmed` inside Android `CaptureView`. Fix `link.rs` `PENDING` queue, non-class `minutes` reset, UTF-8 `split_at`. Add rolling local backups. Skip/retire Tauri CI job. Publish a real GitHub Release. |
| **Phase 1** | `v0.7.0` | **One Unbreakable Brain** | Tombstone deletes, synced `focus_log`, `series_id` bulk class editing/cancellation, PDF filename metadata sync, dynamic Academic Profile schema (AISAT S2 as preset), key-bound peer pairing, shared Rust↔Kotlin golden tests. |
| **Phase 2** | `v0.8.0` | **Self-Healing Engine** | Deterministic Reflow solver, *"Rebuild My Day"* diff preview, Standard/Crunch/Recovery modes, auto-chunking, slip counter (`reschedules >= 3`), estimated-vs-actual calibration. Windows date editing, clipboard/cursor/undo, pairing code Copy button. |
| **Phase 3** | `v0.9.0` | **Academic Domination** | Syllabus/Module Mastery Graph, credit-weighted SGPA ROI optimizer, remaining-semester skip budget + What-If simulator, FSRS-lite spaced revision, Exam Blueprint, Linways import on Windows, class-end 1-tap attendance check-in, timetable/CSV/`.ics` import. |
| **Phase 4** | `v1.0.0` | **Windows War Room** | Global `Ctrl+Alt+Space` command bar, floating Lock-In Mini-HUD, weekly drag/resize canvas, 16-week crunch heatmap, PDF preview + page resume + module tagging, offline Windows TTS briefing, verified Windows self-updater, opt-in Focus guards. |
| **Phase 5** | `v1.2.0` | **Whole-Life OS** | 4 life areas (`Academics`, `Career`, `Health`, `Life`), *Never Miss Twice* habits/anchors, 5-min Sunday Weekly Reset, career/project milestones, capacity-aware balancing, Android widgets + Quick Settings tile. |
| **Phase 6** | `v2.0.0` | **Opt-In Local AI** | Optional local LLM bridge (Ollama/llama.cpp on user PC) for syllabus PDF → modules, active-recall flashcards, and announcement parsing—100% review-gated and offline. |

---

## 7. Anti-Roadmap (What Phoenix Must *Never* Become)

- **No mandatory cloud, login, or subscription.**
- **No Electron/Chromium bloat** on Windows.
- **No Notion-style blank-canvas configuration spiral.** Opinionated defaults, minimal toggles.
- **No toxic gamification** — no public leaderboards, loot boxes, or brutal streak resets.
- **No surveillance** — no keylogging, no reading non-opted-in notifications, no storing WhatsApp message bodies.
- **No AURA coupling** — Phoenix stays permanently independent.
- **No AI in core math** — attendance, SGPA, deadlines, sync, and reflow remain deterministic.

---

## 8. Definition of "10/10 Complete"

Phoenix earns the title **the best app to ever cross the planet in this field** the day every single one of these is true:

- [ ] You can wake up 4 hours late, tap **Rebuild My Day**, review a 1-screen diff, and immediately have a calm, realistic, conflict-free plan.
- [ ] You can open either phone or PC at any moment and see the **exact same** tasks, deletions, streaks, focus history, attendance, marks, and named PDFs.
- [ ] You can answer *"Can I skip tomorrow's Physics?"*, *"What topic should I study next for max SGPA?"*, and *"Will I finish all 5 modules before the exam?"* in under 3 seconds.
- [ ] You can capture a task, start a Lock-In, check attendance, or open a module PDF from **anywhere on Windows** in under 1 second with `Ctrl+Alt+Space`.
- [ ] Starting a brand-new semester (S3, S4, …) takes under 2 minutes without touching source code.
- [ ] You run a calm 5-minute Sunday Reset each week covering academics, side projects, health, and life—and never abandon the app after a bad week.
- [ ] Everything works offline, private, encrypted, fast, and free—forever.
