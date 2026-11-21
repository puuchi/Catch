# Compact companion contract

Independent review entry: `site/desktop-demo/companion.html` after `node site/tools/build.cjs`.
The production App and native window have not mounted this component.

`CompactCompanion.vue` imports existing Catch Icon/PlantSprite and inherits production CSS variables and fonts. It has no store, IPC, disk, or native dependencies.

## Props and events

- `current?: CompanionTask`: authoritative selected task, explicit running/paused/rest state, session milliseconds and cumulative milliseconds. Omit when there is no selected task.
- `tasks: CompanionTask[]`: authoritative background tasks, already sorted using the main window's ordering; current task is disabled if supplied here.
- `variant: 'plant' | 'timer'`: same actions in both appearances.
- `edge: 'tl' | 'tr' | 'bl' | 'br'`: host chooses the direction facing available display space.
- `draft: string` / `update:draft`: host-owned note draft. Persist draft separately from the component lifecycle before native integration. The sample host only retains it in memory.
- `quote?: string`: omit to remove the quote entry. No built-in quote fallback.
- `command(action): Promise<void>`: action is pause/resume/switch with explicit task ID, or note with exact text. Resolve only after authoritative success, reject on failure. The component locks duplicate submissions and never changes task state optimistically. Host must independently enforce atomic single-running-task and resume rules.
- `expand`, `exit`: requests to the host, with no direct native effects.
- `move(dx,dy)`: pointer movement beyond five pixels, suppresses subsequent body click. Native host must own actual drag/monitor geometry and select the new edge after moving.

The host provides available CSS dimensions through `--companion-space` and `--companion-height` and may override panel width. The sample host constrains its panel to a 360/480/720 by520 simulated work area and applies the selected application zoom. A native host must expand its actual window before panel opening, clamp to the monitor work area, and preserve pointer travel from body to panel. Browser corners do not establish native multi-monitor or Windows DPI correctness.

## Interaction

Hover after220ms or keyboard focus reveals the same stable panel. ArrowDown on the body reveals it immediately. Body click requests the main window. Explicit toolbar controls open mutually exclusive tasks/note/quote content. Input blocks task/quote replacement. Task viewport contains at most three48px rows and shrinks when necessary; wheel scrolling does not switch tasks.

Enter saves, Shift+Enter inserts a newline. Composition and an80ms composition-end boundary do not submit. Escape/outside closes while retaining host draft. Failure retains text and input. Successful note submission clears only the exact submitted draft, closes the panel and shows a short status message. No real IME or native persistence was exercised by the browser prototype.

## Observed verification

- Type checking and companion timer/IME guard unit tests pass.
- Browser: one-click note focus, Escape/outside preservation, component recreation retaining the host draft, save failure preserving input, Shift+Enter newline, success collapse/clear, and two consecutive collected notes.
- Browser: explicit task switch updates the selected task; note/quote/task modes do not overlap; pure timer rest state exposes the same entries; no-task state shows zero timers and an empty task list while retaining note access.
- Browser:360px simulated area at150% application zoom, long two-line title,100:02:03 session and996:34:49 cumulative duration. All four corner panel bounds remain inside the simulated work area. The task viewport shrinks below three full rows at this size and remains scrollable.
- Screenshots and observations: `artifacts/batch-keyboard-ui/companion-360-150-br.png`, `companion-timer-note.png`, `RETEST.txt`.

R11 collection management, R14 custom quote persistence/editing, real tray/native window plumbing, crash-safe draft storage and native DPI/monitor movement are outside this isolated prototype and remain unverified.
