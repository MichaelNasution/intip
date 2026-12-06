# Motion and interruption contract

## Existing mechanics to preserve

anim/spring.rs integrates position and velocity in substeps no longer than 1/480 s. OPEN (k=260, c=32.2), CLOSE (520, 45.6), SNAP (700, 52.9); Fast advances simulated time ×1.35. These are current INTIP constants, not new tuning targets. Position/velocity tolerances are 0.002/0.05 by default; geometry uses scaled tolerances. Specify endpoints and tolerances, not fixed durations: travel depends on starting position and velocity.

| Gesture or transition | Required trajectory and completion |
|---|---|
| Open/close/reverse | Retarget live width, height, corner radius, ears and open progress; do not restart from the previous endpoint. Keep top anchor stable. At rest the inactive layer is invisible and cannot act. |
| Compact kind change | Measure the next kind (including clamped lyric width), retarget shell, keep center fixed. Rapid lyric updates must not queue one animation per line. |
| Page morph | Keep geometry continuous when transitioning Standard ↔ Lyrics/Calendar/Ask. Own one content handover: slide and morph must not both swap surfaces. A collapse supersedes pending handovers. |
| Trackpad | Follow live displacement; reverse without a page jump. On release commit once at absolute offset ≥0.22 unless at a blocked edge; otherwise settle to origin with no swap. Pointer-driven tracking is not an autoplay effect. |
| Navigation hover | Retarget dots hover; capsule reserves up to 30 extra DIP. Leaving during reveal reverses instead of starting another delayed reveal. |
| Fullscreen hide | Root fades independently of geometry. Empty the hit region immediately on hide; restoration must respect the current monitor and shell, not a stale region. |

**Compositing baseline:** compact opacity falls over open progress 0–0.30, page opacity rises over 0.28–0.82; the page also scales from 0.94 to 1 and moves from −8 DIP equivalent to rest. A blank-looking interval or soft label is a live review question, not proof of a dropped frame. U4 separates geometry used for tracking the pointer from content allowed to receive actions.

**Reduced motion proposal (U6):** honor Windows' animation preference at startup and when it changes. If disabled, resolve automatic geometry, nav, opacity and blur directly to their terminal values in one update. Preserve direct scrub preview; commit/cancel without an animated tail. If changed mid-slide, resolve the selected page once, publish its hits, then stop the frame clock. No new persistent animation setting. Fast is a speed choice, not an accessibility fallback.

**Scheduling:** the frame loop applies the state machine's settled/slide-finished/morph-finished result, updates dirty surfaces, then stops the clock when settled. Do not add hover polling, rerasterize static text for every geometry tick, or conflate service timers with motion. Compare frame intervals and surface invalidations separately; see [regression protocol](VISUAL_REGRESSION_TEST_PLAN.md).
