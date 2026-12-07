//! Procedural audio.
//!
//! Every sound is synthesised in memory at startup as 16-bit PCM WAV and fed
//! to macroquad's mixer, so the project still needs no audio assets.
//!
//! Continuous sounds (engine, rotor, wind) are seamless 2 s loops that are
//! started once and then mixed by changing their volume every frame.
//! One-shots (horn, touchdown, crash, click) are triggered on state changes.

use std::f32::consts::TAU;

use macroquad::audio::{
    load_sound_from_bytes, play_sound, play_sound_once, set_sound_volume, PlaySoundParams, Sound,
};
use macroquad::prelude::*;

use crate::aircraft::AircraftKind;
use crate::game::{Game, Mode};

const SR: u32 = 22050;
const LOOP_SECS: f32 = 2.0;

// ------------------------------------------------------------------ synthesis

fn render(secs: f32, f: impl Fn(f32) -> f32) -> Vec<i16> {
    let n = (secs * SR as f32) as usize;
    (0..n)
        .map(|i| (f(i as f32 / SR as f32).clamp(-1.0, 1.0) * 30_000.0) as i16)
        .collect()
}

/// Render a seamless loop: the tail crossfades into the head.
fn loop_render(f: impl Fn(f32) -> f32) -> Vec<i16> {
    let mut samples = render(LOOP_SECS, f);
    let fade = (0.06 * SR as f32) as usize;
    let n = samples.len();
    for i in 0..fade {
        let t = i as f32 / fade as f32;
        let head = samples[i] as f32;
        let tail = samples[n - fade + i] as f32;
        samples[n - fade + i] = (tail * (1.0 - t) + head * t) as i16;
    }
    samples
}

/// Encode mono 16-bit PCM samples as a RIFF/WAVE byte stream.
pub fn wav_bytes(samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&SR.to_le_bytes());
    out.extend_from_slice(&(SR * 2).to_le_bytes()); // byte rate
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Piston engine: harmonic stack with a prop beat and a little mechanical grit.
/// All component frequencies are integers, so the loop is seamless.
fn prop_engine(t: f32, base: f32, bright: f32) -> f32 {
    let mut x = 0.0;
    for (k, amp) in [(1.0f32, 0.55f32), (2.0, 0.28), (3.0, 0.16), (4.0, 0.09), (5.0, 0.05)] {
        x += (TAU * base * k * t).sin() * amp * (1.0 + bright * (k - 1.0) * 0.12);
    }
    let beat = 0.8 + 0.2 * (TAU * 9.0 * t).sin();
    let grit = (TAU * base * 7.5 * t).sin() * 0.05;
    (x * beat + grit) * 0.55
}

/// Turbofan: low rumble, broadband-ish noise and a whine.
fn jet_engine(t: f32, bright: f32) -> f32 {
    let rumble = (TAU * 38.0 * t).sin() * 0.35 + (TAU * 76.0 * t).sin() * 0.12;
    let mut noise = 0.0;
    for k in 1..=10 {
        let f = 200.0 + k as f32 * 173.0;
        noise += (TAU * f * t + k as f32 * 0.7).sin() / k as f32;
    }
    let whine = (TAU * (900.0 + bright * 500.0) * t).sin() * 0.04;
    (rumble + noise * 0.22 + whine) * 0.5
}

/// Helicopter: blade slap pulses plus rotor whoosh and a low body tone.
fn rotor(t: f32, rate: f32) -> f32 {
    let phase = (t * rate).fract();
    let env = (-phase * 14.0).exp();
    let slap = (TAU * 27.0 * t).sin() * env;
    let whoosh = (TAU * 93.0 * t + (TAU * 3.0 * t).sin() * 1.5).sin() * 0.12;
    let low = (TAU * 19.0 * t).sin() * (0.7 + 0.3 * (TAU * rate * t).sin()) * 0.3;
    (slap * 0.6 + whoosh + low) * 0.7
}

/// Airflow noise: a swarm of incommensurate (but loop-safe) sines.
fn wind(t: f32) -> f32 {
    let mut x = 0.0;
    for k in 1..=12 {
        let f = 40.0 + k as f32 * 37.0;
        x += (TAU * f * t + (k as f32 * 1.7).sin()).sin() / k as f32;
    }
    let swell = 0.7 + 0.3 * (TAU * 0.5 * t).sin();
    x * swell * 0.16
}

fn stall_horn(t: f32) -> f32 {
    let dur = 0.5;
    let env = (t * 20.0).min(1.0) * (1.0 - (t / dur).min(1.0)).powf(0.6);
    let vib = (TAU * 6.0 * t).sin() * 20.0;
    let x = (TAU * (430.0 + vib) * t).sin().signum() * 0.4 + (TAU * 860.0 * t).sin() * 0.15;
    x * env * 0.5
}

fn touchdown(t: f32) -> f32 {
    let env = (-t * 8.0).exp();
    let thud = (TAU * 52.0 * t).sin() * 1.3;
    let rubber = (TAU * 820.0 * t).sin() * (TAU * 1230.0 * t).sin() * 0.3;
    (thud + rubber) * env * 0.75
}

fn crash(t: f32) -> f32 {
    let env = (-t * 2.0).exp();
    let boom = (TAU * 41.0 * t).sin() * 0.9;
    let mut noise = 0.0;
    for k in 1..=10 {
        noise += (TAU * 113.0 * k as f32 * t + k as f32).sin() / k as f32;
    }
    let crackle = (0.5 + 0.5 * (TAU * 17.0 * t).sin()) * noise * 0.25;
    (boom + noise * 0.45 + crackle) * env * 0.7
}

fn click(t: f32) -> f32 {
    let env = (-t * 70.0).exp();
    ((TAU * 1400.0 * t).sin() * 0.5 + (TAU * 2100.0 * t).sin() * 0.2) * env * 0.4
}

// -------------------------------------------------------------------- runtime

async fn load(samples: Vec<i16>) -> Option<Sound> {
    load_sound_from_bytes(&wav_bytes(&samples)).await.ok()
}

pub struct Audio {
    prop_low: Sound,
    prop_high: Sound,
    jet_low: Sound,
    jet_high: Sound,
    rotor_low: Sound,
    rotor_high: Sound,
    wind: Sound,
    horn: Sound,
    touchdown: Sound,
    crash: Sound,
    click: Sound,
    horn_timer: f32,
    last_mode: Mode,
    last_on_ground: bool,
    last_selected: AircraftKind,
    muted: bool,
}

impl Audio {
    pub async fn new() -> Option<Self> {
        let prop_low = load(loop_render(|t| prop_engine(t, 42.0, 0.4))).await?;
        let prop_high = load(loop_render(|t| prop_engine(t, 64.0, 1.0))).await?;
        let jet_low = load(loop_render(|t| jet_engine(t, 0.0))).await?;
        let jet_high = load(loop_render(|t| jet_engine(t, 1.0))).await?;
        let rotor_low = load(loop_render(|t| rotor(t, 11.0))).await?;
        let rotor_high = load(loop_render(|t| rotor(t, 15.0))).await?;
        let wind_snd = load(loop_render(wind)).await?;
        let horn = load(render(0.5, stall_horn)).await?;
        let touchdown_snd = load(render(0.6, touchdown)).await?;
        let crash_snd = load(render(1.6, crash)).await?;
        let click_snd = load(render(0.08, click)).await?;

        for s in [
            &prop_low, &prop_high, &jet_low, &jet_high, &rotor_low, &rotor_high, &wind_snd,
        ] {
            play_sound(
                s,
                PlaySoundParams {
                    looped: true,
                    volume: 0.0,
                },
            );
        }

        Some(Self {
            prop_low,
            prop_high,
            jet_low,
            jet_high,
            rotor_low,
            rotor_high,
            wind: wind_snd,
            horn,
            touchdown: touchdown_snd,
            crash: crash_snd,
            click: click_snd,
            horn_timer: 0.0,
            last_mode: Mode::Menu,
            last_on_ground: true,
            last_selected: AircraftKind::Cessna,
            muted: false,
        })
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
    }

    /// Play a short click - used by the `--audio-test` diagnostic.
    pub fn test_click(&self) {
        play_sound_once(&self.click);
    }

    /// Drive the mixer from the current game state.
    pub fn update(&mut self, game: &Game, dt: f32) {
        // one-shot edges
        if game.mode == Mode::Crashed && self.last_mode != Mode::Crashed {
            play_sound_once(&self.crash);
        }
        if game.mode == Mode::Menu
            && self.last_mode == Mode::Menu
            && game.selected != self.last_selected
        {
            play_sound_once(&self.click);
        }
        if game.mode == Mode::Flying
            && game.player.on_ground
            && !self.last_on_ground
            && !game.player.crashed
        {
            play_sound_once(&self.touchdown);
        }

        let heli = game.player.kind.spec().dynamics.is_helicopter();
        let jet = matches!(game.player.kind, AircraftKind::Boeing);
        let throttle = game.player.throttle.clamp(0.0, 1.0);
        let speed = game.player.body.speed();
        let live = matches!(game.mode, Mode::Flying | Mode::Paused) && !game.player.crashed;

        let (mut prop_l, mut prop_h) = (0.0, 0.0);
        let (mut jet_l, mut jet_h) = (0.0, 0.0);
        let (mut rot_l, mut rot_h) = (0.0, 0.0);

        if live {
            if heli {
                let base = 0.10 + throttle * 0.40;
                rot_l = base * (1.0 - throttle * 0.6);
                rot_h = base * (0.4 + throttle * 0.6);
            } else if jet {
                let base = 0.06 + throttle * 0.38;
                jet_l = base * (1.0 - throttle * 0.5);
                jet_h = base * (0.35 + throttle * 0.65);
            } else {
                let base = 0.05 + throttle * 0.35;
                prop_l = base * (1.0 - throttle * 0.5);
                prop_h = base * (0.3 + throttle * 0.7);
            }
        }

        let wind_vol = if live {
            (speed / 75.0).clamp(0.0, 1.0).powf(1.3) * 0.25
        } else if game.mode == Mode::Menu {
            0.05
        } else {
            0.0
        };

        if self.muted {
            set_sound_volume(&self.prop_low, 0.0);
            set_sound_volume(&self.prop_high, 0.0);
            set_sound_volume(&self.jet_low, 0.0);
            set_sound_volume(&self.jet_high, 0.0);
            set_sound_volume(&self.rotor_low, 0.0);
            set_sound_volume(&self.rotor_high, 0.0);
            set_sound_volume(&self.wind, 0.0);
        } else {
            set_sound_volume(&self.prop_low, prop_l);
            set_sound_volume(&self.prop_high, prop_h);
            set_sound_volume(&self.jet_low, jet_l);
            set_sound_volume(&self.jet_high, jet_h);
            set_sound_volume(&self.rotor_low, rot_l);
            set_sound_volume(&self.rotor_high, rot_h);
            set_sound_volume(&self.wind, wind_vol);
        }

        // repeating stall horn
        if game.player.stalled && live && !self.muted {
            self.horn_timer -= dt;
            if self.horn_timer <= 0.0 {
                play_sound_once(&self.horn);
                self.horn_timer = 0.55;
            }
        } else {
            self.horn_timer = 0.0;
        }

        self.last_mode = game.mode;
        self.last_on_ground = game.player.on_ground;
        self.last_selected = game.selected;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wav_header_is_valid() {
        let samples = vec![0i16, 1000, -1000, 32767, -32768];
        let wav = wav_bytes(&samples);
        assert_eq!(&wav[0..4], b"RIFF");
        assert_eq!(&wav[8..12], b"WAVE");
        assert_eq!(&wav[12..16], b"fmt ");
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(wav.len(), 44 + samples.len() * 2);
        // data length field
        let len = u32::from_le_bytes(wav[40..44].try_into().unwrap());
        assert_eq!(len as usize, samples.len() * 2);
    }

    #[test]
    fn loops_are_seamless_and_audible() {
        let samples = loop_render(|t| prop_engine(t, 42.0, 0.5));
        assert_eq!(samples.len(), (LOOP_SECS * SR as f32) as usize);
        let peak = samples.iter().map(|s| s.abs()).max().unwrap();
        assert!(peak > 1000, "loop is silent");
        // crossfade should make the seam almost continuous
        let seam = (samples[0] as i32 - samples[samples.len() - 1] as i32).abs();
        assert!(seam < 3000, "seam discontinuity {seam}");
    }

    #[test]
    fn all_synths_are_finite_and_in_range() {
        let checks: Vec<Box<dyn Fn(f32) -> f32>> = vec![
            Box::new(|t| prop_engine(t, 42.0, 1.0)),
            Box::new(|t| jet_engine(t, 1.0)),
            Box::new(|t| rotor(t, 13.0)),
            Box::new(wind),
            Box::new(stall_horn),
            Box::new(touchdown),
            Box::new(crash),
            Box::new(click),
        ];
        for f in checks {
            for i in 0..2000 {
                let v = f(i as f32 * 0.013);
                assert!(v.is_finite());
                assert!((-1.5..=1.5).contains(&v), "out of range: {v}");
            }
        }
    }
}
