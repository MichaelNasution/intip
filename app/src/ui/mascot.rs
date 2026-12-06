#![allow(dead_code)]

use crate::platform::gfx::{rgba, D2dCanvas};

/// Draws Intip's living notch companion:
/// responsive gaze following cursor hover, periodic natural blinks, gentle music bobbing,
/// and optional alternate styles (`Classic`, `Cat`, `Ghost`, `Orb`).
pub fn draw_mascot(
    canvas: &D2dCanvas<'_>,
    kind: &str,
    cx: f32,
    cy: f32,
    hover_x: f32,
    hover_y: f32,
    is_playing: bool,
    phase_ms: u64,
) {
    // Look direction vector clamped smoothly within [-1.4, 1.4] DIP
    let (look_x, look_y) = if hover_x > -20.0 && hover_y > -20.0 {
        let dx = (hover_x - cx).clamp(-60.0, 60.0) / 60.0;
        let dy = (hover_y - cy).clamp(-40.0, 40.0) / 40.0;
        (dx * 1.15, dy * 0.85)
    } else {
        (0.0, 0.0)
    };

    // Subtle music bounce (~2 Hz beat) or breathing
    let bob_y = if is_playing {
        (((phase_ms % 600) as f32 / 600.0) * std::f32::consts::TAU).sin() * 0.8
    } else {
        0.0
    };
    let cy = cy + bob_y;

    // Natural blink every ~4.6 seconds for ~140 ms
    let blink_cycle = phase_ms % 4600;
    let blinking = blink_cycle < 140;

    match kind {
        "Cat" => {
            let fur = rgba(226, 232, 240, 0.94);
            let ear_in = rgba(244, 114, 182, 0.88);
            let eye = rgba(15, 23, 42, 1.0);
            canvas.fill_triangle((cx - 6.5, cy - 1.5), (cx - 5.2, cy - 7.8), (cx - 1.4, cy - 4.0), fur);
            canvas.fill_triangle((cx + 6.5, cy - 1.5), (cx + 5.2, cy - 7.8), (cx + 1.4, cy - 4.0), fur);
            canvas.fill_triangle((cx - 5.3, cy - 2.6), (cx - 4.7, cy - 6.0), (cx - 2.5, cy - 4.0), ear_in);
            canvas.fill_triangle((cx + 5.3, cy - 2.6), (cx + 4.7, cy - 6.0), (cx + 2.5, cy - 4.0), ear_in);
            canvas.fill_rounded_rect(cx - 7.0, cy - 4.5, 14.0, 11.0, 5.2, fur);
            if blinking {
                canvas.draw_line(cx - 3.6, cy + 0.5, cx - 1.5, cy + 0.5, 1.1, eye);
                canvas.draw_line(cx + 1.5, cy + 0.5, cx + 3.6, cy + 0.5, 1.1, eye);
            } else {
                canvas.fill_circle(cx - 2.6 + look_x * 0.6, cy + 0.5 + look_y * 0.5, 1.25, eye);
                canvas.fill_circle(cx + 2.6 + look_x * 0.6, cy + 0.5 + look_y * 0.5, 1.25, eye);
            }
            canvas.fill_circle(cx, cy + 2.6, 0.85, ear_in);
        }
        "Ghost" => {
            let body = rgba(224, 242, 254, 0.94);
            let eye = rgba(15, 23, 42, 1.0);
            canvas.fill_circle(cx, cy - 1.0, 6.2, body);
            canvas.fill_rounded_rect(cx - 6.2, cy - 1.0, 12.4, 7.0, 2.0, body);
            canvas.fill_circle(cx - 4.0, cy + 5.6, 2.2, body);
            canvas.fill_circle(cx, cy + 5.6, 2.2, body);
            canvas.fill_circle(cx + 4.0, cy + 5.6, 2.2, body);
            if blinking {
                canvas.draw_line(cx - 3.3, cy - 0.5, cx - 1.2, cy - 0.5, 1.1, eye);
                canvas.draw_line(cx + 1.2, cy - 0.5, cx + 3.3, cy - 0.5, 1.1, eye);
            } else {
                canvas.fill_circle(cx - 2.2 + look_x * 0.6, cy - 0.5 + look_y * 0.5, 1.2, eye);
                canvas.fill_circle(cx + 2.2 + look_x * 0.6, cy - 0.5 + look_y * 0.5, 1.2, eye);
            }
        }
        "Orb" => {
            canvas.fill_circle(cx, cy, 6.8, rgba(56, 189, 248, 0.22));
            canvas.fill_circle(cx, cy, 4.8, rgba(96, 165, 250, 1.0));
            canvas.fill_circle(cx - 1.4 + look_x * 0.5, cy - 1.5 + look_y * 0.5, 1.6, rgba(255, 255, 255, 0.78));
        }
        "None" => {}
        _ => {
            // Default Intip living companion: dark translucent rounded buddy
            // with warm glowing expressive eyes & tiny music blush when playing.
            let body = rgba(38, 42, 54, 0.96);
            let rim = rgba(168, 217, 255, 0.24);
            let eye_col = if is_playing {
                rgba(255, 168, 76, 1.0)
            } else {
                rgba(168, 217, 255, 0.98)
            };
            canvas.fill_rounded_rect(cx - 8.0, cy - 5.5, 16.0, 11.2, 5.4, body);
            canvas.draw_rounded_rect(cx - 8.0, cy - 5.5, 16.0, 11.2, 5.4, 0.9, rim);
            if blinking {
                canvas.draw_line(cx - 4.4, cy - 0.2, cx - 1.8, cy - 0.2, 1.3, eye_col);
                canvas.draw_line(cx + 1.8, cy - 0.2, cx + 4.4, cy - 0.2, 1.3, eye_col);
            } else {
                canvas.fill_rounded_rect(cx - 4.2 + look_x, cy - 2.2 + look_y, 2.4, 3.6, 1.2, eye_col);
                canvas.fill_rounded_rect(cx + 1.8 + look_x, cy - 2.2 + look_y, 2.4, 3.6, 1.2, eye_col);
            }
            if is_playing {
                canvas.fill_circle(cx - 5.2, cy + 2.4, 1.0, rgba(255, 140, 90, 0.55));
                canvas.fill_circle(cx + 5.2, cy + 2.4, 1.0, rgba(255, 140, 90, 0.55));
            }
        }
    }
}
