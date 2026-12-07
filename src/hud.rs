//! 2D heads-up display, menus and overlays drawn on top of the 3D scene.

use macroquad::prelude::*;

use crate::aircraft::{AircraftKind, AircraftSpec};
use crate::camera::CameraMode;
use crate::game::{ControlsScreen, LandingReport};
use crate::input::{self, Action, Keybinds};
use crate::physics::{Body, Controls};

const HUD_WHITE: Color = Color::new(0.95, 0.97, 1.0, 1.0);
const HUD_DIM: Color = Color::new(0.72, 0.78, 0.84, 0.85);
const HUD_GREEN: Color = Color::new(0.45, 1.0, 0.55, 1.0);
const HUD_RED: Color = Color::new(1.0, 0.30, 0.25, 1.0);
const HUD_AMBER: Color = Color::new(1.0, 0.75, 0.2, 1.0);
const PANEL: Color = Color::new(0.02, 0.04, 0.07, 0.55);

fn text_shadow(txt: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text(txt, x + 1.5, y + 1.5, size, Color::new(0.0, 0.0, 0.0, 0.55));
    draw_text(txt, x, y, size, color);
}

fn text_centered(txt: &str, cx: f32, y: f32, size: f32, color: Color) {
    let w = measure_text(txt, None, size as u16, 1.0).width;
    text_shadow(txt, cx - w * 0.5, y, size, color);
}

/// Soft darkening towards the screen edges.
fn vignette() {
    let (w, h) = (screen_width(), screen_height());
    let layers = 26;
    for i in 0..layers {
        let inset = i as f32 * 5.0;
        draw_rectangle_lines(
            inset,
            inset,
            w - inset * 2.0,
            h - inset * 2.0,
            10.0,
            Color::new(0.0, 0.0, 0.0, 0.010),
        );
    }
}

fn panel(x: f32, y: f32, w: f32, h: f32, border: Color) {
    draw_rectangle(x, y, w, h, PANEL);
    draw_rectangle_lines(x, y, w, h, 1.5, border);
}

pub struct HudState<'a> {
    pub body: &'a Body,
    pub spec: &'a AircraftSpec,
    pub controls: &'a Controls,
    pub throttle: f32,
    pub stalled: bool,
    pub on_ground: bool,
    pub camera: CameraMode,
    pub time: f32,
    pub trim: f32,
    pub flaps: f32,
    pub flight_time: f32,
    pub max_altitude: f32,
    pub landing: Option<&'a LandingReport>,
    pub landing_age: f32,
}

pub fn draw_flight_hud(s: &HudState) {
    vignette();
    let (w, h) = (screen_width(), screen_height());
    let (cx, cy) = (w * 0.5, h * 0.5);
    let accent = s.spec.accent;
    let speed_kt = s.body.speed_kt();
    let alt_ft = s.body.altitude_ft();
    let vs_fpm = s.body.vertical_speed() * 196.85;

    // ---- title / throttle ----
    text_shadow(s.spec.name, 26.0, 40.0, 22.0, HUD_WHITE);
    text_shadow(s.spec.class, 26.0, 60.0, 13.0, HUD_DIM);
    text_shadow("POWER", 26.0, 88.0, 12.0, HUD_DIM);
    draw_rectangle(26.0, 96.0, 170.0, 10.0, Color::new(0.0, 0.0, 0.0, 0.4));
    draw_rectangle(26.0, 96.0, 170.0 * s.throttle.clamp(0.0, 1.0), 10.0, accent);
    text_shadow(
        &format!("{:.0}%", s.throttle * 100.0),
        202.0,
        106.0,
        12.0,
        HUD_DIM,
    );

    // ---- flight timer, flaps, trim ----
    let mins = (s.flight_time / 60.0) as u32;
    let secs = (s.flight_time % 60.0) as u32;
    text_shadow(
        &format!(
            "T+ {mins:02}:{secs:02}   MAX {:.0} ft",
            s.max_altitude * 3.280_84
        ),
        26.0,
        130.0,
        13.0,
        HUD_DIM,
    );
    if !s.spec.dynamics.is_helicopter() {
        let flap_color = if s.flaps > 0.05 { HUD_AMBER } else { HUD_DIM };
        text_shadow(
            &format!("FLAPS {:>3.0}°", s.flaps * 30.0),
            26.0,
            150.0,
            13.0,
            flap_color,
        );
        text_shadow(
            &format!("TRIM {:+.2}", s.trim),
            26.0,
            170.0,
            13.0,
            if s.trim.abs() > 0.05 { HUD_AMBER } else { HUD_DIM },
        );
    }
    let aoa = s.body.alpha_rel(s.controls.wind).to_degrees();
    text_shadow(
        &format!("AOA {aoa:+5.1}°"),
        26.0,
        190.0,
        13.0,
        if s.stalled { HUD_RED } else { HUD_DIM },
    );

    // ---- wind ----
    let wind = s.controls.wind;
    let wind_speed = vec2(wind.x, wind.z).length();
    if wind_speed > 0.3 {
        // Meteorological convention: the direction the wind blows FROM.
        let toward = wind.x.atan2(-wind.z).to_degrees();
        let from = (toward + 180.0).rem_euclid(360.0);
        let label = format!("WIND {from:03.0}°  {wind_speed:.1} m/s");
        let lw = measure_text(&label, None, 12, 1.0).width;
        text_shadow(&label, w - lw - 30.0, 40.0, 12.0, HUD_DIM);
        let a = toward.to_radians();
        let (ax, ay) = (w - lw - 48.0, 79.0);
        draw_line(ax, ay, ax + a.sin() * 14.0, ay - a.cos() * 14.0, 2.0, HUD_DIM);
        draw_circle(ax + a.sin() * 14.0, ay - a.cos() * 14.0, 2.5, HUD_DIM);
    }

    // ---- heading ----
    text_centered(&format!("{:03.0}°", s.body.heading_deg()), cx, 44.0, 26.0, HUD_WHITE);
    text_centered("HDG", cx, 60.0, 11.0, HUD_DIM);

    // ---- attitude indicator ----
    draw_attitude(s.body, cx, cy);

    // ---- speed / altitude panels ----
    let bw = 168.0;
    let bh = 92.0;
    let by = h - bh - 26.0;
    panel(26.0, by, bw, bh, Color::new(1.0, 1.0, 1.0, 0.18));
    text_shadow("AIRSPEED", 38.0, by + 22.0, 12.0, HUD_DIM);
    text_shadow(&format!("{speed_kt:>3.0}"), 38.0, by + 62.0, 42.0, HUD_WHITE);
    text_shadow("KT", 132.0, by + 62.0, 14.0, HUD_DIM);
    text_shadow(
        &format!("{:.0} m/s", s.body.speed()),
        38.0,
        by + 82.0,
        12.0,
        HUD_DIM,
    );

    panel(w - bw - 26.0, by, bw, bh, Color::new(1.0, 1.0, 1.0, 0.18));
    text_shadow("ALTITUDE", w - bw - 14.0, by + 22.0, 12.0, HUD_DIM);
    let alt_txt = format!("{alt_ft:>5.0}");
    let alt_w = measure_text(&alt_txt, None, 40, 1.0).width;
    text_shadow(&alt_txt, w - 26.0 - 30.0 - alt_w, by + 62.0, 40.0, HUD_WHITE);
    text_shadow("FT", w - 68.0, by + 62.0, 14.0, HUD_DIM);
    let vs_color = if vs_fpm > 80.0 {
        HUD_GREEN
    } else if vs_fpm < -800.0 {
        HUD_AMBER
    } else {
        HUD_DIM
    };
    text_shadow(
        &format!("V/S {vs_fpm:+.0} fpm"),
        w - bw - 14.0,
        by + 82.0,
        12.0,
        vs_color,
    );

    // ---- status strip ----
    let gnd = if s.on_ground { "GND" } else { "AIR" };
    text_centered(
        &format!("CAM {}   ·   {}   ·   {}", s.camera.label(), gnd, s.spec.kind_label()),
        cx,
        h - 40.0,
        14.0,
        HUD_DIM,
    );

    // ---- warnings ----
    let blink = (s.time * 3.0) as i32 % 2 == 0;
    if s.stalled && blink {
        text_centered("STALL", cx, cy - 130.0, 40.0, HUD_RED);
        text_centered("LOWER THE NOSE · ADD POWER", cx, cy - 96.0, 15.0, HUD_RED);
    }
    if s.on_ground && s.spec.rotate_speed > 0.0 && speed_kt < s.spec.rotate_speed * 1.943 {
        text_centered(
            &format!("ROTATE AT {:.0} KT", s.spec.rotate_speed * 1.943),
            cx,
            cy + 150.0,
            14.0,
            HUD_AMBER,
        );
    }
    if s.on_ground && s.spec.rotate_speed == 0.0 {
        text_centered("PULL COLLECTIVE TO LIFT OFF", cx, cy + 150.0, 14.0, HUD_AMBER);
    }

    // ---- brake indicator ----
    if s.controls.brake && s.on_ground {
        text_shadow("BRAKES", w - 110.0, h - 150.0, 14.0, HUD_AMBER);
    }

    // ---- touchdown debrief ----
    if let Some(report) = s.landing {
        draw_landing(report, s.landing_age);
    }
}

fn draw_landing(report: &LandingReport, age: f32) {
    let fade = (1.0 - age / 5.0).clamp(0.0, 1.0);
    if fade <= 0.0 {
        return;
    }
    let (w, h) = (screen_width(), screen_height());
    let pw = 390.0;
    let ph = 124.0;
    let px = (w - pw) * 0.5;
    let py = h * 0.60;
    let color = match report.rating() {
        3 => HUD_GREEN,
        2 => HUD_GREEN,
        1 => HUD_AMBER,
        _ => HUD_RED,
    };
    let alpha = fade * 0.9;
    draw_rectangle(
        px,
        py,
        pw,
        ph,
        Color::new(0.02, 0.04, 0.07, 0.75 * fade),
    );
    draw_rectangle_lines(
        px,
        py,
        pw,
        ph,
        1.5,
        Color::new(color.r, color.g, color.b, alpha),
    );
    text_centered(
        "TOUCHDOWN",
        w * 0.5,
        py + 28.0,
        14.0,
        Color::new(HUD_DIM.r, HUD_DIM.g, HUD_DIM.b, fade),
    );
    text_centered(
        report.grade,
        w * 0.5,
        py + 58.0,
        30.0,
        Color::new(color.r, color.g, color.b, alpha),
    );
    text_centered(
        &format!(
            "{:.0} fpm  ·  {:.0} kt  ·  bank {:.1}°",
            report.sink_mps * 196.85,
            report.speed_kt,
            report.bank_deg
        ),
        w * 0.5,
        py + 84.0,
        15.0,
        Color::new(HUD_WHITE.r, HUD_WHITE.g, HUD_WHITE.b, fade),
    );
    if let Some(offset) = report.centerline_m {
        text_centered(
            &format!("runway centreline offset {offset:.1} m"),
            w * 0.5,
            py + 106.0,
            13.0,
            Color::new(HUD_DIM.r, HUD_DIM.g, HUD_DIM.b, fade),
        );
    } else {
        text_centered(
            "off-runway touchdown",
            w * 0.5,
            py + 106.0,
            13.0,
            Color::new(HUD_AMBER.r, HUD_AMBER.g, HUD_AMBER.b, fade),
        );
    }
}

fn draw_attitude(body: &Body, cx: f32, cy: f32) {
    let pitch_deg = body.pitch().to_degrees();
    let bank = body.bank();
    let ppd = 7.0f32;
    let range = 130.0f32;

    // horizon + pitch ladder
    for deg in (-90i32..=90).step_by(10) {
        let offset = (pitch_deg - deg as f32) * ppd;
        if offset.abs() > range {
            continue;
        }
        let half = if deg == 0 { 120.0 } else { 62.0 };
        let dir = vec2(bank.cos(), -bank.sin());
        let center = vec2(cx, cy + offset);
        let p1 = center - dir * half;
        let p2 = center + dir * half;
        let color = if deg == 0 {
            Color::new(0.9, 0.95, 1.0, 0.9)
        } else {
            Color::new(0.85, 0.9, 0.95, 0.55)
        };
        draw_line(p1.x, p1.y, p2.x, p2.y, 2.0, color);
        if deg != 0 {
            // small end ticks
            let tick = vec2(-dir.y, dir.x) * 5.0;
            draw_line(p1.x, p1.y, p1.x + tick.x, p1.y + tick.y, 2.0, color);
            draw_line(p2.x, p2.y, p2.x + tick.x, p2.y + tick.y, 2.0, color);
            if deg % 20 == 0 {
                let label = format!("{}", deg.abs());
                let lw = measure_text(&label, None, 12, 1.0).width;
                draw_text(&label, p2.x + 6.0, p2.y + 4.0, 12.0, color);
                draw_text(&label, p1.x - 6.0 - lw, p1.y + 4.0, 12.0, color);
            }
        }
    }

    // boresight
    draw_line(cx - 58.0, cy, cx - 22.0, cy, 2.5, HUD_WHITE);
    draw_line(cx + 22.0, cy, cx + 58.0, cy, 2.5, HUD_WHITE);
    draw_circle(cx, cy, 3.0, HUD_WHITE);

    // bank arc
    let r = 148.0;
    let arc_color = Color::new(1.0, 1.0, 1.0, 0.35);
    let steps = 28;
    let span = 70f32.to_radians();
    for i in 0..steps {
        let a0 = -std::f32::consts::FRAC_PI_2 - span
            + 2.0 * span * i as f32 / steps as f32;
        let a1 = -std::f32::consts::FRAC_PI_2 - span
            + 2.0 * span * (i + 1) as f32 / steps as f32;
        draw_line(
            cx + r * a0.cos(),
            cy + r * a0.sin(),
            cx + r * a1.cos(),
            cy + r * a1.sin(),
            1.5,
            arc_color,
        );
    }
    for tick in [-60, -45, -30, -20, -10, 0, 10, 20, 30, 45, 60] {
        let a = -std::f32::consts::FRAC_PI_2 + (tick as f32).to_radians();
        let len = if tick == 0 { 12.0 } else if tick % 30 == 0 { 9.0 } else { 6.0 };
        draw_line(
            cx + r * a.cos(),
            cy + r * a.sin(),
            cx + (r + len) * a.cos(),
            cy + (r + len) * a.sin(),
            2.0,
            Color::new(1.0, 1.0, 1.0, 0.6),
        );
    }
    // bank marker
    let a = -std::f32::consts::FRAC_PI_2 + bank;
    let tip = vec2(cx + (r - 12.0) * a.cos(), cy + (r - 12.0) * a.sin());
    let b1 = vec2(cx + (r - 24.0) * a.cos() + 5.0 * a.sin(), cy + (r - 24.0) * a.sin() - 5.0 * a.cos());
    let b2 = vec2(cx + (r - 24.0) * a.cos() - 5.0 * a.sin(), cy + (r - 24.0) * a.sin() + 5.0 * a.cos());
    draw_triangle(tip, b1, b2, HUD_AMBER);
}

pub fn draw_menu(selected: AircraftKind, time: f32, keybinds: &Keybinds) {
    vignette();
    let (w, h) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.01, 0.02, 0.04, 0.45));

    text_centered("SUBQ FLIGHT", w * 0.5, 100.0, 56.0, HUD_WHITE);
    text_centered("RUST FLIGHT SIMULATOR", w * 0.5, 128.0, 17.0, HUD_DIM);
    draw_rectangle(
        w * 0.5 - 120.0,
        144.0,
        240.0,
        3.0,
        selected.spec().accent,
    );

    let card_w = 292.0;
    let card_h = 224.0;
    let gap = 26.0;
    let total = 3.0 * card_w + 2.0 * gap;
    let x0 = (w - total) * 0.5;
    let y0 = h * 0.30;

    for (i, kind) in AircraftKind::ALL.iter().enumerate() {
        let spec = kind.spec();
        let x = x0 + i as f32 * (card_w + gap);
        let sel = *kind == selected;
        let accent = spec.accent;
        draw_rectangle(
            x,
            y0,
            card_w,
            card_h,
            if sel {
                Color::new(0.05, 0.07, 0.10, 0.92)
            } else {
                Color::new(0.02, 0.03, 0.05, 0.70)
            },
        );
        draw_rectangle_lines(
            x,
            y0,
            card_w,
            card_h,
            if sel { 2.5 } else { 1.0 },
            if sel {
                accent
            } else {
                Color::new(1.0, 1.0, 1.0, 0.18)
            },
        );
        if sel {
            draw_rectangle(x, y0, card_w, 4.0, accent);
        }
        text_shadow(
            &format!("{}", i + 1),
            x + 18.0,
            y0 + 32.0,
            20.0,
            if sel { accent } else { HUD_DIM },
        );
        text_shadow(spec.name, x + 18.0, y0 + 66.0, 21.0, HUD_WHITE);
        text_shadow(spec.class, x + 18.0, y0 + 88.0, 14.0, HUD_DIM);

        let mass = spec.dynamics.mass();
        let mass_str = if mass >= 10000.0 {
            format!("{:.1} t", mass / 1000.0)
        } else {
            format!("{mass:.0} kg")
        };
        let rows = [
            ("CRUISE", format!("{:.0} kt", spec.cruise_kt)),
            ("MASS", mass_str),
            ("CEILING", format!("{:.0} ft", spec.ceiling_ft)),
        ];
        for (r, (label, val)) in rows.iter().enumerate() {
            let yy = y0 + 120.0 + r as f32 * 24.0;
            text_shadow(label, x + 18.0, yy, 13.0, HUD_DIM);
            let vw = measure_text(val, None, 13, 1.0).width;
            text_shadow(val, x + card_w - 18.0 - vw, yy, 13.0, HUD_WHITE);
        }
        if sel {
            let pulse = (time * 2.5).sin() * 0.25 + 0.75;
            text_centered(
                "PRESS ENTER TO FLY",
                x + card_w * 0.5,
                y0 + card_h - 20.0,
                14.0,
                Color::new(accent.r, accent.g, accent.b, pulse),
            );
        }
    }

    text_centered(
        selected.spec().description,
        w * 0.5,
        y0 + card_h + 48.0,
        17.0,
        HUD_DIM,
    );
    text_centered(
        &format!(
            "{} pitch up · {} pitch down · {} / {} roll · {} / {} rudder · {} / {} throttle · {} brakes",
            keybinds.label(Action::PitchUp),
            keybinds.label(Action::PitchDown),
            keybinds.label(Action::RollLeft),
            keybinds.label(Action::RollRight),
            keybinds.label(Action::YawLeft),
            keybinds.label(Action::YawRight),
            keybinds.label(Action::ThrottleUp),
            keybinds.label(Action::ThrottleDown),
            keybinds.label(Action::Brake),
        ),
        w * 0.5,
        h - 74.0,
        13.0,
        HUD_DIM,
    );
    text_centered(
        "↑/↓ select aircraft · 1-3 quick pick · ENTER fly · K controls · ESC quit",
        w * 0.5,
        h - 46.0,
        16.0,
        HUD_WHITE,
    );
}

pub fn draw_crash(reason: &str) {
    vignette();
    let (w, h) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.25, 0.0, 0.0, 0.30));
    text_centered("AIRCRAFT DESTROYED", w * 0.5, h * 0.42, 46.0, HUD_RED);
    text_centered(reason, w * 0.5, h * 0.42 + 38.0, 20.0, HUD_WHITE);
    text_centered(
        "R  respawn        ESC  main menu",
        w * 0.5,
        h * 0.42 + 84.0,
        18.0,
        HUD_DIM,
    );
}

pub fn draw_pause() {
    vignette();
    let (w, h) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.0, 0.0, 0.0, 0.35));
    text_centered("PAUSED", w * 0.5, h * 0.45, 44.0, HUD_WHITE);
    text_centered(
        "P  resume        K  controls        ESC  main menu",
        w * 0.5,
        h * 0.45 + 40.0,
        18.0,
        HUD_DIM,
    );
}

pub fn draw_help(kind: AircraftKind, keybinds: &Keybinds) {
    let h = screen_height();
    let heli = matches!(kind.spec().dynamics, crate::physics::Dynamics::Helicopter(_));
    let both = |a: Action, b: Action| format!("{} / {}", keybinds.label(a), keybinds.label(b));
    let lines: Vec<(String, &str)> = if heli {
        vec![
            (keybinds.label(Action::PitchUp), "cyclic back (nose up)"),
            (keybinds.label(Action::PitchDown), "cyclic forward (nose down)"),
            (
                both(Action::RollLeft, Action::RollRight),
                "cyclic left / right",
            ),
            (both(Action::YawLeft, Action::YawRight), "pedals (yaw)"),
            (
                both(Action::ThrottleUp, Action::ThrottleDown),
                "collective up / down",
            ),
            (keybinds.label(Action::Brake), "wheel brakes"),
            ("C".into(), "camera mode"),
            ("M".into(), "mute audio"),
            ("P / R / ESC".into(), "pause / reset / menu"),
        ]
    } else {
        vec![
            (keybinds.label(Action::PitchUp), "pitch up (pull)"),
            (keybinds.label(Action::PitchDown), "pitch down (push)"),
            (
                both(Action::RollLeft, Action::RollRight),
                "roll left / right",
            ),
            (both(Action::YawLeft, Action::YawRight), "rudder left / right"),
            (
                both(Action::ThrottleUp, Action::ThrottleDown),
                "throttle up / down",
            ),
            (both(Action::TrimDown, Action::TrimUp), "pitch trim down / up"),
            (keybinds.label(Action::Flaps), "flaps"),
            (keybinds.label(Action::Brake), "wheel brakes"),
            ("C".into(), "camera mode"),
            ("M".into(), "mute audio"),
            ("P / R / ESC".into(), "pause / reset / menu"),
        ]
    };
    let pw = 380.0;
    let ph = 40.0 + lines.len() as f32 * 26.0;
    let px = 26.0;
    let py = h * 0.5 - ph * 0.5;
    panel(px, py, pw, ph, Color::new(1.0, 1.0, 1.0, 0.18));
    text_shadow("CONTROLS", px + 18.0, py + 26.0, 16.0, HUD_WHITE);
    for (i, (key, action)) in lines.iter().enumerate() {
        let yy = py + 52.0 + i as f32 * 26.0;
        text_shadow(key, px + 18.0, yy, 14.0, HUD_AMBER);
        text_shadow(action, px + 180.0, yy, 14.0, HUD_DIM);
    }
}

pub fn draw_controls(keybinds: &Keybinds, screen: &ControlsScreen, from_flight: bool) {
    vignette();
    let (w, h) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, w, h, Color::new(0.01, 0.02, 0.04, 0.55));

    text_centered("CONTROLS", w * 0.5, 92.0, 44.0, HUD_WHITE);
    text_centered(
        if from_flight {
            "REBIND FLIGHT KEYS · ESC RETURNS TO THE COCKPIT"
        } else {
            "REBIND FLIGHT KEYS"
        },
        w * 0.5,
        122.0,
        15.0,
        HUD_DIM,
    );

    let row_h = 34.0;
    let pw = 560.0;
    let ph = 34.0 + Action::COUNT as f32 * row_h;
    let px = (w - pw) * 0.5;
    let py = h * 0.5 - ph * 0.5 + 16.0;
    panel(px, py, pw, ph, Color::new(1.0, 1.0, 1.0, 0.18));

    for (i, action) in Action::ALL.iter().enumerate() {
        let yy = py + 34.0 + i as f32 * row_h;
        let selected = i == screen.selected;
        let rebinding = screen.rebinding == Some(*action);
        if selected {
            draw_rectangle(
                px + 8.0,
                yy - 21.0,
                pw - 16.0,
                row_h - 2.0,
                Color::new(1.0, 1.0, 1.0, 0.07),
            );
            draw_rectangle(px + 8.0, yy - 21.0, 3.0, row_h - 2.0, HUD_AMBER);
        }
        let row_color = if selected { HUD_WHITE } else { HUD_DIM };
        text_shadow(action.label(), px + 26.0, yy, 16.0, row_color);
        let value = if rebinding {
            "PRESS A KEY…".to_string()
        } else {
            keybinds.label(*action)
        };
        let vw = measure_text(&value, None, 16, 1.0).width;
        let value_color = if rebinding || selected { HUD_AMBER } else { HUD_DIM };
        text_shadow(&value, px + pw - 26.0 - vw, yy, 16.0, value_color);
    }

    if !screen.message.is_empty() {
        text_centered(&screen.message, w * 0.5, py + ph + 30.0, 15.0, HUD_AMBER);
    }
    text_centered(
        "↑/↓ select · ENTER rebind · R reset defaults · ESC back",
        w * 0.5,
        h - 72.0,
        15.0,
        HUD_DIM,
    );
    text_centered(
        &format!("Saved to {}", input::config_path().display()),
        w * 0.5,
        h - 46.0,
        12.0,
        Color::new(0.72, 0.78, 0.84, 0.6),
    );
}
