# INTIP desktop interaction audit

**Scope:** static review of the current working tree, including local edits; not a usability session, screenshot comparison, or performance measurement. A native input path can be demonstrably wrong without knowing how often users encounter it. Findings below distinguish that evidence from risks that need a device.

## Evidence and boundaries

The requested CURRENT_ARCHITECTURE.md, OPTIMIZATION_PLAN.md, FRONTEND_HANDOFF.md and MASTER_ROADMAP.md were not available in this checkout. Reconcile ownership and scheduling with them before implementation. The two [UI](plans/PLAN-UI-ANIMASI.md) and [parity](plans/PLAN-PARITY-NUSA.md) briefs are historical context, not a current architecture contract. The read-only reference at D:\Projects\Nusa-Remake\reference includes product/help material and executable metadata (1.3.2.0); the old briefs discuss 1.3.1. Do not treat those versions as interchangeable or their pixels/assets as goldens. INTIP is the baseline for its own design.

**Observed pipeline:** Win32 messages in main.rs update runtime state and dispatch page actions. The notch state machine retargets geometry; Direct2D draws dirty compact/page surfaces and builds hit lists; the compositor transforms those surfaces. The window region expands for motion and is tightened on settle. Input ownership, content visibility, and the HWND region are therefore three distinct things.

| ID | Evidence and user consequence |
|---|---|
| U1 | **Confirmed:** in main.rs the shared WM_LBUTTONUP / WM_CAPTURECHANGED branch consumes the scrub preview and calls media_seek on both paths. Losing capture can change playback without a release. Live volume changes, by contrast, are intentional. |
| U2 | **Confirmed:** ole_dnd.rs checks supported formats at DragEnter, but DragOver advertises COPY unconditionally. Drop posts leave for an empty result yet still returns COPY. The cursor/source can report a successful transfer with no Shelf item. |
| U3 | **Confirmed guard gap:** the 250 ms collapse timer excludes volume, scrub and pin, but does not test todo_adding, tools_focused or shelf_drag_over. Its body clears editor flags. Verify actual ordering of leave, OLE enter and keyboard focus before changing policy. |
| U4 | **Risk:** expanded shell state switches before the page is fully opaque. Pointer mapping uses target size scale; compositor content has a live transform during opening. A union region prevents hover churn but does not prove an invisible child cannot trigger. Test reversals and monitor changes. |
| U5 | **Observed inconsistency:** Shelf uses inline indigo, a 9.5-DIP Clear label and smaller extension badges alongside theme tokens. Settings has a separate canvas. Existing contrast tests composite against black, not a real bright backdrop. Inspect readability and hit spacing, not just RGB values. |
| U6 | **Policy gap:** the frame loop selects Fast vs normal; neither is reduced motion. Opening scales/translates and optionally blurs content. Verify system animation preference handling and avoid changing spring feel for users who prefer motion. |
| U7 | **Platform risk:** notch WM_DPICHANGED updates scale, window placement, surfaces and region together; settings has a separate size/paint/input path. Offscreen tests cannot prove correct alignment after moving settings between monitors or disconnecting the notch monitor mid-animation. |

**Keep:** compact content-specific widths, calendar-dependent height, interruptible geometry springs, click vs hover configuration, dirty surfaces, and a stopped frame clock at rest. No measured evidence supports replacing the renderer or adding a new scheduler.

Follow the IDs into the [change register](FRONTEND_OPTIMIZATION_PLAN.md) for owners, cost and acceptance, and the [regression plan](VISUAL_REGRESSION_TEST_PLAN.md) for reproduction. No live behavior or CPU/GPU result is asserted here.
