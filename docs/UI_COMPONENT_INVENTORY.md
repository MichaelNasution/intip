# Native UI component inventory

Paths below are relative to app/src. This is an ownership map, not a request for a new component framework. Pages draw into shared surfaces; actions flow back through the existing hit/action dispatcher.

| Surface | Rust owner(s) | States and review points |
|---|---|---|
| Outer shell and frame | notch/geometry.rs, notch/state.rs, platform/compositor.rs, platform/window.rs | Classic/Floating, hidden, compact, expanded, moving. Geometry owns shape; compositor owns presentation; HWND owns input region. |
| Compact content | render.rs, ui/mascot.rs | Peek, Minimal, Idle, Media, Lyrics, Hud, PopupCard. Inspect empty media, long lyric, transient HUD and popup buttons; popup uses compact coordinates. |
| Page container/navigation | render.rs, ui/pages/mod.rs, main.rs | Active page, dots/capsule, pin, settings, slide/morph layers; hit index is only meaningful against the current list. |
| Music | ui/pages/music.rs | Cover/playback, elapsed time, volume, scrub preview, inline lyrics; missing art and no session. |
| Shelf | ui/pages/shelf.rs, platform/ole_dnd.rs | Files/clipboard, three-item pages, empty/drop-over, pin, clear, open/drag row. Distinguish row action from trailing action. |
| To-do and Calendar | ui/pages/todo.rs, ui/pages/calendar.rs | List, inline title/time editor, calendar grid, selected date and varying week counts. Protect edits and constrain long titles. |
| Pomodoro, Water, Today | ui/pages/pomodoro.rs, ui/pages/water.rs, ui/pages/today.rs | Idle/running timer, daily progress, agenda/empty summary. Numbers can change without moving controls. |
| Widgets | ui/pages/widgets.rs, model.rs | Left/right slots: This week, Next prayer, Water, Focus today, World clock, Battery, Moon, Countdown, Weather. Exercise both slots and missing data. |
| Prayer | ui/pages/prayer.rs | Time rows and next-prayer emphasis; verify localized names and countdown width. |
| Tools and Ask | ui/pages/tools.rs, render.rs, main.rs | Calculator, conversion, translation/picker, OCR and Ask overlay; inspect input focus, error, pending and long output without calling services. |
| Settings | settings_ui.rs, main.rs, platform/gfx.rs | Sidebar, grouped rows, toggles, steppers, selectors, search, keyboard input; settings owns a separate swap surface and hit list. |
| Shared paint primitives | ui/theme.rs, ui/icons.rs, platform/gfx.rs | Typography, colors, radii, glyphs, DirectWrite alignment and canvas operations. Reuse tokens rather than introducing page-local substitutes. |

**Settings coverage (15 tabs):** General, Display, Pages, Appearance, Music and lyrics, Notifications, Widgets, Ask Intip, To-do, Pomodoro, Water, Prayer, Shelf, HUD & popups, About. Start at the existing 654×556 fixture, then move the actual window across monitors. Verify selected row, hover and keyboard focus separately. Never capture real clipboard contents, prayer location, event titles or API keys in baselines.

**Change boundary:** model.rs defines page/widget choices; main.rs owns dispatch and runtime coordination. No proposal changes page IDs, persisted settings, service payloads or the shared action enum. Proposed work is indexed in the [change register](FRONTEND_OPTIMIZATION_PLAN.md).
