use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::services::LyricsState;
use crate::ui::icons;
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;

fn fmt_mmss(sec: f64) -> String {
    let s = sec.max(0.0).floor() as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
}

pub fn draw(
    canvas: &D2dCanvas<'_>,
    state: &AppState,
    rt: &NotchRuntime,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let show_lyrics = rt.show_lyrics_inline && state.settings.show_lyrics;
    let left_w = if show_lyrics { (w * 0.46).max(200.0) } else { w };
    let lx = x;

    // Top row: 56x56 album art (WIC decoded or #1C1C1E Nusa empty state) + track metadata
    let art_y = y + 4.0;
    let art_size = 56.0;
    if let Some((aw, ah, ref pixels)) = rt.album_art_bgra {
        canvas.draw_bgra_rounded(aw, ah, pixels, lx, art_y, art_size, art_size, 12.0);
        canvas.draw_rounded_rect(lx, art_y, art_size, art_size, 12.0, 1.0, rgba(255, 255, 255, 0.14));
    } else {
        canvas.fill_rounded_rect(lx, art_y, art_size, art_size, 12.0, rgba(28, 28, 30, 1.0));
        canvas.draw_rounded_rect(lx, art_y, art_size, art_size, 12.0, 1.0, rgba(255, 255, 255, 0.08));
        canvas.draw_fluent_icon(icons::MUSIC, lx, art_y, art_size, art_size, 20.0, rgba(113, 113, 122, 1.0));
    }

    let tx = lx + 68.0;
    let tw = (left_w - 72.0).max(60.0);
    canvas.draw_text(
        &rt.track_title,
        tx,
        art_y + 4.0,
        tw,
        18.0,
        ThemeTokens::FONT_BASE,
        FontWeight::SemiBold,
        TextAlign::Left,
        false,
        ThemeTokens::text_primary(),
    );
    canvas.draw_text(
        &rt.track_artist,
        tx,
        art_y + 23.0,
        tw,
        16.0,
        ThemeTokens::FONT_SM,
        FontWeight::Normal,
        TextAlign::Left,
        false,
        ThemeTokens::text_secondary(),
    );
    if !rt.track_source.is_empty() {
        canvas.draw_text(
            &rt.track_source,
            tx,
            art_y + 39.0,
            tw,
            14.0,
            ThemeTokens::FONT_XS,
            FontWeight::Normal,
            TextAlign::Left,
            false,
            ThemeTokens::text_muted(),
        );
    }

    // Middle row: Volume slider popover (when speaker toggled) OR Nusa progress scrubber
    let mid_y = art_y + 64.0;
    if rt.show_volume_popover {
        let mute_hov = hit_hover(rt, lx, mid_y - 2.0, 22.0, 20.0);
        canvas.draw_fluent_icon(
            if rt.muted || rt.volume_pct == 0 { icons::MUTE } else { icons::VOLUME },
            lx,
            mid_y - 2.0,
            22.0,
            20.0,
            12.0,
            if mute_hov { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() },
        );
        hits.push(HitRegion {
            x: lx,
            y: mid_y - 3.0,
            w: 22.0,
            h: 22.0,
            action: NotchAction::ToggleMute,
        });

        let sl_x = lx + 26.0;
        let sl_w = (left_w - 66.0).max(60.0);
        let sl_cy = mid_y + 8.0;
        let ratio = (rt.volume_pct as f32 / 100.0).clamp(0.0, 1.0);
        canvas.fill_rounded_rect(sl_x, sl_cy - 2.0, sl_w, 4.0, 2.0, rgba(255, 255, 255, 0.16));
        canvas.fill_rounded_rect(sl_x, sl_cy - 2.0, sl_w * ratio, 4.0, 2.0, ThemeTokens::accent_green());
        canvas.fill_circle(sl_x + sl_w * ratio, sl_cy, 4.5, rgba(255, 255, 255, 1.0));
        hits.push(HitRegion {
            x: sl_x - 4.0,
            y: mid_y - 4.0,
            w: sl_w + 8.0,
            h: 24.0,
            action: NotchAction::VolumeSlider { bar_x: sl_x, bar_w: sl_w },
        });
        canvas.draw_text(
            &format!("{}%", rt.volume_pct),
            sl_x + sl_w + 4.0,
            mid_y,
            34.0,
            16.0,
            ThemeTokens::FONT_XS,
            FontWeight::Normal,
            TextAlign::Right,
            false,
            ThemeTokens::text_secondary(),
        );
    } else {
        let pos = rt.estimated_track_pos_sec();
        let dur = rt.track_duration_sec;
        let ratio = rt
            .scrub_preview_ratio
            .unwrap_or_else(|| if dur > 0.5 { (pos / dur) as f32 } else { 0.0 })
            .clamp(0.0, 1.0);
        let disp_pos = if dur > 0.5 && rt.scrub_preview_ratio.is_some() {
            (ratio as f64) * dur
        } else {
            pos
        };
        let left_lbl = if rt.has_media_session { fmt_mmss(disp_pos) } else { "00:00".into() };
        let right_lbl = if rt.has_media_session && dur > 0.5 {
            format!("-{}", fmt_mmss((dur - disp_pos).max(0.0)))
        } else {
            "--:--".into()
        };

        canvas.draw_text(
            &left_lbl,
            lx,
            mid_y,
            34.0,
            16.0,
            ThemeTokens::FONT_XS,
            FontWeight::Normal,
            TextAlign::Left,
            false,
            ThemeTokens::text_muted(),
        );
        let bar_x = lx + 36.0;
        let bar_w = (left_w - 78.0).max(50.0);
        let bar_cy = mid_y + 8.0;
        let hov_bar = hit_hover(rt, bar_x - 4.0, mid_y - 4.0, bar_w + 8.0, 22.0);
        canvas.fill_rounded_rect(bar_x, bar_cy - 1.5, bar_w, 3.0, 1.5, rgba(255, 255, 255, 0.18));
        if ratio > 0.0 {
            canvas.fill_rounded_rect(bar_x, bar_cy - 1.5, bar_w * ratio, 3.0, 1.5, rgba(241, 245, 249, 0.92));
            canvas.fill_circle(
                bar_x + bar_w * ratio,
                bar_cy,
                if hov_bar { 5.0 } else { 3.8 },
                rgba(255, 255, 255, 1.0),
            );
        }
        hits.push(HitRegion {
            x: bar_x - 4.0,
            y: mid_y - 4.0,
            w: bar_w + 8.0,
            h: 22.0,
            action: NotchAction::MediaScrub { bar_x, bar_w },
        });
        canvas.draw_text(
            &right_lbl,
            bar_x + bar_w + 4.0,
            mid_y,
            38.0,
            16.0,
            ThemeTokens::FONT_XS,
            FontWeight::Normal,
            TextAlign::Right,
            false,
            ThemeTokens::text_muted(),
        );
    }

    // Bottom row: 5 Nusa controls centered across left_w ([Lyrics] << Play/Pause >> [Volume])
    let ctrl_y = (mid_y + 22.0).min(y + h - 30.0);
    let slots = 5.0;
    let step = (left_w / slots).min(56.0);
    let group_w = step * slots;
    let gx0 = lx + (left_w - group_w) * 0.5;

    let lyr_x = gx0;
    let lyr_hov = hit_hover(rt, lyr_x, ctrl_y, step, 28.0);
    if show_lyrics || lyr_hov {
        canvas.fill_circle(lyr_x + step * 0.5, ctrl_y + 14.0, 13.0, rgba(255, 255, 255, if show_lyrics { 0.14 } else { 0.08 }));
    }
    canvas.draw_fluent_icon(
        icons::LYRICS,
        lyr_x,
        ctrl_y,
        step,
        28.0,
        12.5,
        if show_lyrics { ThemeTokens::accent_rose() } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x: lyr_x, y: ctrl_y, w: step, h: 28.0, action: NotchAction::ToggleLyrics });

    let prev_x = gx0 + step;
    if hit_hover(rt, prev_x, ctrl_y, step, 28.0) {
        canvas.fill_circle(prev_x + step * 0.5, ctrl_y + 14.0, 13.0, rgba(255, 255, 255, 0.10));
    }
    canvas.draw_fluent_icon(icons::PREV, prev_x, ctrl_y, step, 28.0, 13.0, ThemeTokens::text_primary());
    hits.push(HitRegion { x: prev_x, y: ctrl_y, w: step, h: 28.0, action: NotchAction::MediaPrev });

    let play_x = gx0 + step * 2.0;
    let play_hov = hit_hover(rt, play_x, ctrl_y, step, 28.0);
    canvas.fill_circle(
        play_x + step * 0.5,
        ctrl_y + 14.0,
        15.0,
        if play_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() },
    );
    canvas.draw_fluent_icon(
        if rt.is_playing { icons::PAUSE } else { icons::PLAY },
        play_x + if rt.is_playing { 0.0 } else { 1.0 },
        ctrl_y,
        step,
        28.0,
        13.5,
        ThemeTokens::cta_fg(),
    );
    hits.push(HitRegion { x: play_x, y: ctrl_y, w: step, h: 28.0, action: NotchAction::MediaPlayPause });

    let next_x = gx0 + step * 3.0;
    if hit_hover(rt, next_x, ctrl_y, step, 28.0) {
        canvas.fill_circle(next_x + step * 0.5, ctrl_y + 14.0, 13.0, rgba(255, 255, 255, 0.10));
    }
    canvas.draw_fluent_icon(icons::NEXT, next_x, ctrl_y, step, 28.0, 13.0, ThemeTokens::text_primary());
    hits.push(HitRegion { x: next_x, y: ctrl_y, w: step, h: 28.0, action: NotchAction::MediaNext });

    let vol_x = gx0 + step * 4.0;
    let vol_hov = hit_hover(rt, vol_x, ctrl_y, step, 28.0);
    if rt.show_volume_popover || vol_hov {
        canvas.fill_circle(vol_x + step * 0.5, ctrl_y + 14.0, 13.0, rgba(255, 255, 255, if rt.show_volume_popover { 0.14 } else { 0.08 }));
    }
    canvas.draw_fluent_icon(
        if rt.muted || rt.volume_pct == 0 { icons::MUTE } else { icons::VOLUME },
        vol_x,
        ctrl_y,
        step,
        28.0,
        12.5,
        if rt.show_volume_popover { ThemeTokens::accent_green() } else { ThemeTokens::text_secondary() },
    );
    hits.push(HitRegion { x: vol_x, y: ctrl_y, w: step, h: 28.0, action: NotchAction::ToggleVolumePopover });

    // Right column: Nusa vertical divider + synced lyrics or honest empty/loading state
    if show_lyrics {
        let div_x = lx + left_w + 6.0;
        canvas.draw_line(div_x, y + 6.0, div_x, y + h - 6.0, 1.0, rgba(255, 255, 255, 0.09));

        let rx = div_x + 12.0;
        let rw = (w - left_w - 18.0).max(80.0);
        let mid = y + h * 0.5;

        match rt.lyrics_state {
            LyricsState::Synced | LyricsState::Plain if !rt.lyrics.is_empty() => {
                let cur = rt.lyric_index.min(rt.lyrics.len().saturating_sub(1));
                let prev_txt = if cur > 0 { rt.lyrics[cur - 1].text.as_str() } else { "" };
                let cur_txt = rt.lyrics.get(cur).map(|l| l.text.as_str()).unwrap_or("");
                let next_txt = rt.lyrics.get(cur + 1).map(|l| l.text.as_str()).unwrap_or("");
                canvas.draw_text(
                    prev_txt,
                    rx,
                    mid - 42.0,
                    rw,
                    20.0,
                    ThemeTokens::FONT_SM,
                    FontWeight::Normal,
                    TextAlign::Center,
                    false,
                    rgba(203, 213, 225, 0.34),
                );
                canvas.draw_text(
                    cur_txt,
                    rx,
                    mid - 19.0,
                    rw,
                    38.0,
                    ThemeTokens::FONT_BASE + 0.5,
                    FontWeight::SemiBold,
                    TextAlign::Center,
                    true,
                    rgba(255, 255, 255, 1.0),
                );
                canvas.draw_text(
                    next_txt,
                    rx,
                    mid + 21.0,
                    rw,
                    20.0,
                    ThemeTokens::FONT_SM,
                    FontWeight::Normal,
                    TextAlign::Center,
                    false,
                    rgba(203, 213, 225, 0.48),
                );
                hits.push(HitRegion {
                    x: rx,
                    y: y + 4.0,
                    w: rw,
                    h: h - 8.0,
                    action: NotchAction::NextLyricLine,
                });
            }
            LyricsState::Loading => {
                canvas.draw_text("Searching lyrics...", rx, mid - 10.0, rw, 20.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_secondary());
            }
            LyricsState::NotFound => {
                canvas.draw_text("No synced lyrics found", rx, mid - 10.0, rw, 20.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
            }
            LyricsState::Offline => {
                canvas.draw_text("Offline: lyrics unavailable", rx, mid - 10.0, rw, 20.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
            }
            _ => {
                canvas.draw_text("Play a track to sync lyrics", rx, mid - 10.0, rw, 20.0, ThemeTokens::FONT_SM, FontWeight::Normal, TextAlign::Center, false, ThemeTokens::text_muted());
            }
        }
    }
}
