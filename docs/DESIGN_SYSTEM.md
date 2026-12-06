# INTIP visual system

Use the native silhouette as the identity: Classic attaches to the screen edge with ears; Floating is detached. Keep the outer centerline stable as content changes width. Let information, not decoration, explain expansion. This is a spec for INTIP, not a Nusa style sheet.

| Element | Existing baseline | Design rule (U4/U5/U7) |
|---|---|---|
| Geometry | Peek 56×6, Minimal/Media 150×30, Idle 160×34, HUD 320×36, popup 310×60 DIP | Peek is an affordance, not a miniature toolbar. Reserve leading icon and trailing action space before measuring variable text. Never stretch glyphs to fit. |
| Expanded shell | Standard 396×172, Lyrics 520×172, Calendar 644 wide with 4–6 weeks, Ask 560×276 | Preserve geometry ownership in notch/geometry.rs. Allow internal text to truncate before it collides with a sibling; keep primary actions visible. |
| Type | Segoe UI; theme roles 10, 11.5, 13, 16, 24 DIP | Use 13 for ordinary labels, 11.5 for metadata, 10 only for short badges, 16 for section headings, 24 for a single focal value. Use weight before adding another size. |
| Spacing | Page-local offsets and radii coexist with tokens | Proposed Shelf/settings pilot: 4 DIP icon-label gap, 8 between peer controls, 12 inner inset, 16 between groups. Align by text baseline and optical icon center. Keep existing shell footprint; document dense exceptions. |
| Shape | Control radius 6, card 10/14, notch geometry varies | Use 6 for small controls, 10 for grouped controls, 14 for cards; do not apply the theme's 30-DIP notch radius to every shell state. |
| Color | Primary, secondary, muted, card, border and active-pill tokens; four notch backgrounds | Use blue for interaction, green for completion, amber for attention, rose for destructive intent. Pair meaning with text or glyph. Keep media art and purposeful categorical badges independent. |
| Icons | Native glyph identifiers in ui/icons.rs; settings also has local glyphs | Use the same symbol for the same action in nav and settings. Center glyph inside the target, not vice versa. Check missing-glyph fallback and optical baseline at 125%. |
| Feedback | Native canvas controls and action rectangles | Hover changes fill; selection persists on leave and has a non-color cue. Focus uses a visible inset outline when a control has keyboard ownership. Disabled controls never expose an active action. Opacity must not determine hit testing alone. |

**Review sample:** populated Shelf with long filename, empty Shelf, busy drop target, settings toggle + stepper + search. Keep targets disjoint; aim for at least 24×24 DIP where space permits by enlarging the hit box rather than the glyph. Check primary, secondary and actionable text at ≥4.5:1 against the actual composited surface. If glass fails on a light desktop, increase the local backing opacity rather than brightening all text.

Geometry is in logical DIPs. Apply app scale and monitor DPI once; round at the device boundary. A one-device-pixel raster edge is not license for a one-DIP layout shift. Pilot and acceptance: [U5 and U7](FRONTEND_OPTIMIZATION_PLAN.md).
