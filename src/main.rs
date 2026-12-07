//! SubQ Flight - a small flight simulator in Rust.

mod aircraft;
mod audio;
mod camera;
mod game;
mod hud;
mod input;
mod mesh_util;
mod models;
mod noise;
mod physics;
mod world;

use macroquad::prelude::*;

use game::{Game, GameArgs};

fn main() {
    let screenshot = std::env::args().any(|a| a == "--screenshot");
    let base = Conf {
        window_title: "SubQ Flight - Rust Flight Simulator".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        sample_count: if screenshot { 1 } else { 4 },
        ..Default::default()
    };
    // The terrain mesh has ~26k vertices, far above the default per-draw-call
    // capacity (10k verts / 5k indices), which silently truncates it.
    // Indices are u16 offset per draw call, so vertex capacity must stay < 65535.
    let mut conf: macroquad::conf::Conf = base.into();
    conf.draw_call_vertex_capacity = 65_000;
    conf.draw_call_index_capacity = 400_000;
    macroquad::Window::from_config(conf, async_main());
}

async fn async_main() {
    let args = GameArgs::parse();

    // Diagnostic: initialise the audio device, play a click and exit.
    if std::env::args().any(|a| a == "--audio-test") {
        match audio::Audio::new().await {
            Some(a) => {
                a.test_click();
                println!("audio: ok - device initialised, sounds synthesised and loaded");
            }
            None => println!("audio: unavailable - no output device or sound loading failed"),
        }
        for _ in 0..40 {
            next_frame().await;
        }
        return;
    }

    let mut game = Game::new(&args);
    // Audio is synthesised at startup; skip it for automated screenshot runs.
    let mut audio = if args.screenshot.is_some() {
        None
    } else {
        audio::Audio::new().await
    };

    loop {
        let dt = if args.screenshot.is_some() {
            1.0 / 60.0
        } else {
            get_frame_time().min(0.05)
        };
        game.update(dt);
        if is_key_pressed(KeyCode::M)
            && let Some(a) = &mut audio
        {
            a.toggle_mute();
        }
        if let Some(a) = &mut audio {
            a.update(&game, dt);
        }
        game.draw();
        game.frames += 1;

        // Capture before presenting: get_screen_data flushes the pending draw
        // calls, while after the buffer swap the framebuffer is undefined.
        if game.frames >= args.frames
            && let Some(path) = &args.screenshot
        {
            let img = get_screen_data();
            img.export_png(path);
            return;
        }
        next_frame().await;
    }
}
