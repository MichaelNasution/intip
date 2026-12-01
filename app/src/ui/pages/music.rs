use crate::model::AppState;
use crate::platform::gfx::{rgba, D2dCanvas, FontWeight, TextAlign};
use crate::ui::pages::{hit_hover, HitRegion, NotchAction, NotchRuntime};
use crate::ui::theme::ThemeTokens;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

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
    let left_w = if show_lyrics { w * 0.46 } else { w };
    let lx = x;

    let art_y = y + 4.0;
    canvas.fill_gradient_rounded_rect(lx, art_y, 48.0, 48.0, 11.0, rgba(56, 130, 246, 1.0), rgba(99, 102, 241, 1.0), false);
    draw_music_note_icon(canvas, lx + 24.0, art_y + 24.0, rgba(255, 255, 255, 0.96));

    let tx = lx + 58.0;
    let tw = (left_w - 64.0).max(60.0);
    canvas.draw_text(&rt.track_title, tx, art_y + 1.0, tw, 18.0, 13.5, FontWeight::SemiBold, TextAlign::Left, false, ThemeTokens::text_primary());
    canvas.draw_text(&rt.track_artist, tx, art_y + 20.0, tw, 16.0, 11.5, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_secondary());
    canvas.draw_text(&rt.track_source, tx, art_y + 36.0, tw, 14.0, 10.0, FontWeight::Normal, TextAlign::Left, false, ThemeTokens::text_muted());

    let ctrl_y = art_y + 58.0;
    let prev_hov = hit_hover(rt, lx, ctrl_y + 2.0, 28.0, 28.0);
    canvas.fill_circle(lx + 14.0, ctrl_y + 16.0, 14.0, if prev_hov { rgba(255, 255, 255, 0.18) } else { rgba(255, 255, 255, 0.10) });
    draw_prev_icon(canvas, lx + 14.0, ctrl_y + 16.0, rgba(226, 232, 240, 1.0));
    hits.push(HitRegion { x: lx, y: ctrl_y + 2.0, w: 28.0, h: 28.0, action: NotchAction::MediaPrev });

    let play_x = lx + 36.0;
    let play_hov = hit_hover(rt, play_x, ctrl_y, 32.0, 32.0);
    canvas.fill_circle(play_x + 16.0, ctrl_y + 16.0, 16.0, if play_hov { rgba(255, 255, 255, 1.0) } else { ThemeTokens::cta_bg() });
    draw_play_pause_icon(canvas, play_x + 16.0, ctrl_y + 16.0, rt.is_playing, ThemeTokens::cta_fg());
    hits.push(HitRegion { x: play_x, y: ctrl_y, w: 32.0, h: 32.0, action: NotchAction::MediaPlayPause });

    let next_x = lx + 76.0;
    let next_hov = hit_hover(rt, next_x, ctrl_y + 2.0, 28.0, 28.0);
    canvas.fill_circle(next_x + 14.0, ctrl_y + 16.0, 14.0, if next_hov { rgba(255, 255, 255, 0.18) } else { rgba(255, 255, 255, 0.10) });
    draw_next_icon(canvas, next_x + 14.0, ctrl_y + 16.0, rgba(226, 232, 240, 1.0));
    hits.push(HitRegion { x: next_x, y: ctrl_y + 2.0, w: 28.0, h: 28.0, action: NotchAction::MediaNext });

    let lyr_w = 50.0;
    let lyr_x = lx + left_w - lyr_w - 8.0;
    let lyr_y = ctrl_y + 4.0;
    canvas.fill_rounded_rect(lyr_x, lyr_y, lyr_w, 24.0, 9.0, if show_lyrics { ThemeTokens::pill_bg_active() } else { rgba(255, 255, 255, 0.06) });
    canvas.draw_text("Lyrics", lyr_x, lyr_y, lyr_w, 24.0, 10.5, FontWeight::SemiBold, TextAlign::Center, false, if show_lyrics { ThemeTokens::text_primary() } else { ThemeTokens::text_secondary() });
    hits.push(HitRegion { x: lyr_x, y: lyr_y, w: lyr_w, h: 24.0, action: NotchAction::ToggleLyrics });

    let vol_y = (ctrl_y + 40.0).min(y + h - 18.0);
    draw_speaker_icon(canvas, lx + 8.0, vol_y + 8.0, rt.muted || rt.volume_pct == 0, ThemeTokens::text_secondary());
    hits.push(HitRegion { x: lx, y: vol_y, w: 20.0, h: 18.0, action: NotchAction::ToggleMute });

    // Continuous draggable volume slider
    let sl_x = lx + 26.0;
    let sl_w = (left_w - 68.0).max(50.0);
    let sl_cy = vol_y + 8.0;
    let ratio = (rt.volume_pct as f32 / 100.0).clamp(0.0, 1.0);
    canvas.fill_rounded_rect(sl_x, sl_cy - 2.0, sl_w, 4.0, 2.0, rgba(255, 255, 255, 0.16));
    canvas.fill_rounded_rect(sl_x, sl_cy - 2.0, sl_w * ratio, 4.0, 2.0, rgba(226, 232, 240, 1.0));
    canvas.fill_circle(sl_x + sl_w * ratio, sl_cy, 5.0, rgba(255, 255, 255, 1.0));
    hits.push(HitRegion {
        x: sl_x - 4.0,
        y: vol_y - 3.0,
        w: sl_w + 8.0,
        h: 22.0,
        action: NotchAction::VolumeSlider { bar_x: sl_x, bar_w: sl_w },
    });
    canvas.draw_text(&format!("{}%", rt.volume_pct), sl_x + sl_w + 4.0, vol_y, 32.0, 16.0, 10.0, FontWeight::Normal, TextAlign::Right, false, ThemeTokens::text_muted());

    if show_lyrics {
        let rx = lx + left_w + 6.0;
        let rw = w - left_w - 6.0;
        let rh = (h - 6.0).max(80.0);
        canvas.fill_rounded_rect(rx, y + 3.0, rw, rh, 13.0, ThemeTokens::card_bg());
        canvas.draw_rounded_rect(rx, y + 3.0, rw, rh, 13.0, 1.0, ThemeTokens::card_border());

        let cur = rt.lyric_index.min(rt.lyrics.len().saturating_sub(1));
        let prev_txt = if cur > 0 { rt.lyrics[cur - 1].text.as_str() } else { "" };
        let cur_txt = rt.lyrics.get(cur).map(|l| l.text.as_str()).unwrap_or("");
        let next_txt = rt.lyrics.get(cur + 1).map(|l| l.text.as_str()).unwrap_or("");

        let mid_y = y + 3.0 + rh * 0.5;
        canvas.draw_text(prev_txt, rx + 12.0, mid_y - 36.0, rw - 24.0, 18.0, 10.5, FontWeight::Normal, TextAlign::Left, false, rgba(203, 213, 225, 0.28));
        canvas.draw_text(cur_txt, rx + 12.0, mid_y - 13.0, rw - 24.0, 26.0, 13.0, FontWeight::SemiBold, TextAlign::Left, true, rgba(255, 255, 255, 1.0));
        canvas.draw_text(next_txt, rx + 12.0, mid_y + 15.0, rw - 24.0, 18.0, 11.0, FontWeight::Normal, TextAlign::Left, false, rgba(203, 213, 225, 0.44));
        hits.push(HitRegion { x: rx, y: y + 3.0, w: rw, h: rh, action: NotchAction::NextLyricLine });
    }
}

fn draw_music_note_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: D2D1_COLOR_F) {
    canvas.fill_circle(cx - 5.0, cy + 6.0, 3.2, col);
    canvas.fill_circle(cx + 4.5, cy + 4.5, 3.2, col);
    canvas.draw_line(cx - 2.2, cy + 5.5, cx - 2.2, cy - 6.5, 2.0, col);
    canvas.draw_line(cx + 7.2, cy + 4.0, cx + 7.2, cy - 8.0, 2.0, col);
    canvas.draw_line(cx - 2.2, cy - 6.5, cx + 7.2, cy - 8.0, 2.6, col);
}

fn draw_prev_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: D2D1_COLOR_F) {
    canvas.fill_rounded_rect(cx - 5.0, cy - 4.0, 1.6, 8.0, 0.7, col);
    canvas.fill_triangle((cx + 4.5, cy - 4.2), (cx - 2.6, cy), (cx + 4.5, cy + 4.2), col);
}

fn draw_next_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, col: D2D1_COLOR_F) {
    canvas.fill_triangle((cx - 4.5, cy - 4.2), (cx + 2.6, cy), (cx - 4.5, cy + 4.2), col);
    canvas.fill_rounded_rect(cx + 3.4, cy - 4.0, 1.6, 8.0, 0.7, col);
}

fn draw_play_pause_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, playing: bool, col: D2D1_COLOR_F) {
    if playing {
        canvas.fill_rounded_rect(cx - 4.2, cy - 5.0, 2.8, 10.0, 1.0, col);
        canvas.fill_rounded_rect(cx + 1.4, cy - 5.0, 2.8, 10.0, 1.0, col);
    } else {
        canvas.fill_triangle((cx - 3.5, cy - 5.2), (cx + 5.2, cy), (cx - 3.5, cy + 5.2), col);
    }
}

fn draw_speaker_icon(canvas: &D2dCanvas<'_>, cx: f32, cy: f32, muted: bool, col: D2D1_COLOR_F) {
    canvas.fill_rounded_rect(cx - 5.0, cy - 2.2, 3.0, 4.4, 0.8, col);
    canvas.fill_triangle((cx - 2.5, cy - 2.2), (cx + 1.5, cy - 4.8), (cx + 1.5, cy + 4.8), col);
    if muted {
        canvas.draw_line(cx + 3.5, cy - 2.5, cx + 7.0, cy + 2.5, 1.3, col);
        canvas.draw_line(cx + 7.0, cy - 2.5, cx + 3.5, cy + 2.5, 1.3, col);
    } else {
        canvas.draw_line(cx + 4.0, cy - 2.6, cx + 5.2, cy, 1.2, col);
        canvas.draw_line(cx + 5.2, cy, cx + 4.0, cy + 2.6, 1.2, col);
    }
}
