# Input ownership and event order

The HWND region answers “should this window receive input?” A rendered hit answers “which action?” The current logical page answers neither while two layers occupy the same pixels. Keep these decisions separate (U4).

| Event | Intended visible behavior | Ownership / cancellation |
|---|---|---|
| Enter compact | Hover mode opens immediately except actionable popup; Click mode stays compact. | Cancel pending collapse. No keyboard activation just for hovering. |
| Click compact | Popup action takes priority; otherwise expand once. | Current discrete notch actions dispatch on button down. Do not dispatch them a second time on up. |
| Move between expanded controls | Highlight the current target; opening nav does not switch page by itself. | Union region may sustain hover during motion. Proposed conservative rule: suspend ordinary child actions during unresolved content handover; retain existing captured gesture, shell reversal and tracking. |
| Leave/re-enter | On ordinary unpinned leave allow 250 ms grace; re-entry before expiry keeps current expansion. | Recheck ownership at timer delivery, not only when arming. Pin, captured gestures, active editor and accepted inbound drag take precedence (U3). |
| Edit using keyboard | Explicit editor interaction can take focus. Escape cancels innermost To-do editor or Tools picker before collapsing shell; do not silently discard draft on pointer leave. | Keep existing Tools Tab mode switch and undo semantics. End editor ownership on explicit exit; no global key hook for ordinary navigation. |
| Drag volume/seek | Volume changes live; seek shows a preview. | Capture while dragging. Release commits one seek; capture loss clears preview without seeking. Volume does not roll back an already-applied live change (U1). |
| Shelf drag out | Press arms row; release without drag opens it once. Crossing threshold starts OLE drag, not open. | Existing threshold is >5 device px; verify behavior at mixed DPI before tuning. Lost capture cancels armed row. |
| Shelf drag in | Supported files/text/URLs select Files, show drop affordance; unsupported or copy-disallowed input gets no highlight. | Negotiate COPY at enter/over/drop. Leave/Escape removes affordance without writing; empty/failed drop reports NONE. Keep current page after leave; never invent an item as feedback (U2). |
| Fullscreen / monitor removed | Hidden notch intercepts no clicks. On restore or fallback monitor, repaint and rebuild hits with current scale. | Clear stale hover; do not use screen coordinates as client DIPs. Settings window has its own DPI and capture lifecycle (U7). |

**Precedence at a boundary:** hidden shell → no notch action; active OLE/capture → gesture owner; explicitly focused editor → editor policy; visible popup/control → its action; shell background → configured trigger. Pin suppresses implicit collapse, not explicit dismissal. U3 should re-evaluate leave after an owner releases while the pointer remains outside; do not start a periodic cursor check.

**Three diagnostic sequences:** leave/re-enter/old timer fires → stays open; drag seek/another HWND captures/up elsewhere → no seek; drag unsupported data across several rows/drop → NONE throughout. Run each during a page change as well as at rest. Owners and scope: [change register](FRONTEND_OPTIMIZATION_PLAN.md).
