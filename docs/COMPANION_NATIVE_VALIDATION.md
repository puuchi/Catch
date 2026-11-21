# Unified companion native validation

Status: implementation checks passed; selected native interaction checks passed.

The production companion entry is `frontend/companion.html`, with the same
`CompactCompanion.vue` used by the isolated interaction prototype. It uses a
dedicated Tauri WebView and the guarded companion commands. Persistent draft,
collected records, custom quotes and rest settings share
`catch-companion.json` version 1, activated with generation 2. Invalid or missing
primary files with existing backups block initialization; failed reads never
produce an empty successful document. Full profile backup/restore includes the
sidecar. Record-to-todo conversion uses the application transaction journal.

## Isolated Windows acceptance entry

Set both `CATCH_DATA_DIR` to a disposable synthetic profile and
`CATCH_ACCEPTANCE_COMPANION_MODE` to `note`, `tasks` or `view`. The application
opens the production companion WebView directly, with its taskbar entry exposed
so Windows automation can enumerate it. Without `CATCH_DATA_DIR`, this mode is
ignored; the normal production startup and taskbar policy remain unchanged.

This entry tests the real Vue component, persistence and native IPC, but bypasses
the plain native HWND hover/click trigger. It does not validate that trigger,
hover focus behavior, Windows tray interaction, or multiple monitors/DPI.

## Executed checks

- `npm --prefix frontend run check`: passed.
- `node --test test/companion.test.ts`: 2 passed.
- `node --test test/ui-contracts.test.ts`: 1 passed after adding quote tooltip.
- `tools/desktop.ps1 -Action check`: passed, including the acceptance entry.
- Workspace Rust tests: passed; existing ignored tests remain unexecuted.
- Companion store tests include corrupt/future/unknown data, retry identity,
  failed writes retaining draft and bytes, external modification refusal,
  exact previous-byte backup, and orphan backup blocking initialization.

## Native observations before acceptance entry

Release 4 opened a synthetic profile copied to the directory recorded in
`artifacts/companion-native-profile.txt`. The main window exposed its current
item, saved working context and isolation indicator. Escape discarded the main
WebView; its process remained responsive with no new error. A second invocation
reopened the main window with the original item and context. Footer exit shut
down the process normally. Stderr contained the previously observed Chromium
window-class unregister warning (1412) on exit.

The Windows automation helper did not enumerate the plain native surface or
system taskbar as targetable windows. The native surface and tray actions were
therefore not operated or reported as passing. An attempt to set the main-window
working-context input through UI Automation returned COM error `0x80040201`;
context editing/pause/switch/resume has not yet passed native acceptance.

Logs: `artifacts/companion-native-{stdout,stderr}.log`.

## Release 5 acceptance entry

The isolated `note` entry exposed the production companion WebView to Windows
automation. Chinese text entry and Shift+Enter produced a two-line draft without
creating a collected record. Clicking the companion's **Exit Catch** action
normally exited PID 43436; the sidecar retained the exact two-line draft at
revision 3, with an empty records array. Stderr contained only the known
Chromium unregister warning 1412.

At Windows 125% and application 115%, the panel's save row was clipped and its
body was outside the visible window. This observation failed native layout
acceptance. `NativeCompanion.vue` now compensates its host bounds for application
zoom and explicitly aligns top-edge bodies; type checking passed. Visual retest
was assigned to the next native candidate (release 6 below). Logs:
`artifacts/companion-native5-{stdout,stderr}.log`.

## Release 6 observations

Windows 125%, application 115%: the plant body, complete note textarea and save
row now fit the 368 by 495 screenshot. The two-line draft from release 5
reappeared exactly. Enter created one record and cleared the draft (revision 5);
the companion closed automatically. A second invocation recovered the main
window.

Positioning the pointer over the future native surface location before Escape
triggered the actual native hover path and opened companion generations 2 and 3.
This observed the native hover trigger, while the acceptance mode still exposed
the WebView in the taskbar for automation. It did not establish focus neutrality
or validate direct native-body clicks, native dragging, tray menus or edge/DPI
coverage.

Active quote viewing and **Next quote** changed only the quote content in the
same panel. Continuing `matter-running` retained its original identity and
working context; a later pause succeeded and froze the displayed time. Editing
context, switching to another item, and linked/local resource continuity were
not operated in this native run.

Two failures were observed in release 6 and subsequently retested in release 7:

- **Start rest** displayed the application validation error that system timing
  operations cannot be invoked from the renderer. Tracking remained running,
  and no rest plan was written. Rest expiry/manual continuation is unverified.
- **Open main window** closed the companion but did not reopen the main window.
  The immediate expansion guard can see the WebView's pending destruction.

After pausing, clicking the visible companion power button exited PID 35900
normally. No Catch process remained; stderr contained only the known Chromium
unregister warning 1412. Logs:
`artifacts/companion-native6-{stdout,stderr}.log`.

## Final release 7 retest

Executable: `artifacts/acceptance-build/catch-next.exe`, SHA256
`268fdad9bf89da45656be2c9cbfbc2b293ec6cef5ee9e3a48d7b6121611de324`.
Synthetic profile: the existing directory recorded in
`artifacts/companion-native-profile.txt`. PID: 39676.

- Clicking **Open main window** in the companion created the main window;
  the release 6 destruction/expansion race did not recur in this observation.
- Continued the original `matter-running` and observed its one-minute work
  reminder. **Start rest** succeeded: tracking became `paused`, pause reason
  `break`, target remained `matter-running`, and the sidecar plan had exactly
  60,000 milliseconds between start and end.
- At least 28 seconds after the stored end time, tracking remained paused and
  the main window displayed **Rest ended**. Total time remained 22:17, equal to
  the time at rest start. The rest interval was not counted and did not
  automatically resume work.
- Clicking **Continue original item** changed the same item to running and
  cleared `breakState`. Its prior working context was unchanged, and the new
  session's progress was empty rather than a duplicate of historical progress.
- Manually paused the test item, collapsed the main window with the pointer
  over the future native surface, and observed the actual hover trigger open
  the companion. Clicking its visible power button normally exited PID 39676;
  a process query confirmed no remaining Catch process.

No business source was changed during this retest. Stderr contained only the
previous Chromium unregister warning 1412. Logs:
`artifacts/companion-native7-{stdout,stderr}.log`.

Remaining native gaps include actual tray menu clicks, direct native surface
clicks and dragging, focus-neutral hover, multiple monitors/DPI, real IME
composition, and complete context/resource fault and recovery scenarios. The
additional basic context/resource checks are recorded below.

## Windows PowerShell 5.1 launcher and native integration smoke

Ran `tools/acceptance.ps1` through `powershell.exe -NoProfile`, passing the final
delivery executable and this pre-created synthetic profile:
`artifacts/acceptance/2403da76c50648c69071610244247d39/profile`. The script returned
PID 45140. The real main window opened, and its title/footer showed the local
preview isolation indicator. This was a normal main-window startup, without
the companion acceptance-mode override.

- **R21:** Selected the working-context input by screenshot coordinates and
  keyboard, replaced it with `R21 原生验收：整理第二页，暂停后从此继续。`, then
  continued, paused and continued the same `matter-running`. Both the screen
  and persisted `currentWork` retained the exact text. Its original session
  progress remained byte-equivalent as a string to the fixed input fixture
  (`Synthetic saved progress before checkpoint`); the latest session progress
  remained empty.
- **R06:** Located the completed `matter-a` in **All matters** and reopened that
  original item. Added `https://example.com/acceptance-shared` through its normal
  resource controls with **Only this item** unchecked. The linked `todo-open`
  contained one matching resource; the matter had no duplicate own resource.
- Checked **Only this item** and added
  `https://example.com/acceptance-local`. The matter contained one own matching
  resource; `todo-open` contained none for that URL. The current item displayed
  five effective resources, with distinct item/todo source markers.
- Paused the running item, collapsed the main window with the pointer over the
  future native surface, and observed the normal production hover entry open
  the companion. Clicking its visible power button normally exited PID 45140;
  the process query returned no remaining Catch instance.

These checks establish the basic native UI/IPC/persistence connections. They do
not cover unlink retention, relocating unavailable resources, write failures,
or editing context followed by a switch to a different item and back. No
business source changed, and no real user profile was used. This launcher run
did not separately capture stderr.
