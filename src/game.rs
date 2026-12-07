//! Game state: menu, flight loop, ground/crash handling and rendering.

use macroquad::prelude::*;
use macroquad::window::get_internal_gl;

use crate::aircraft::AircraftKind;
use crate::camera::{CameraMode, CameraRig};
use crate::hud::{self, HudState};
use crate::input::{self, Action, Keybinds};
use crate::models::{self, AircraftModel};
use crate::physics::*;
use crate::world::World;

pub const FIXED_DT: f32 = 1.0 / 120.0;

#[derive(Clone, Debug)]
pub struct GameArgs {
    pub aircraft: AircraftKind,
    pub demo: bool,
    pub menu: bool,
    pub controls: bool,
    pub camera: CameraMode,
    pub screenshot: Option<String>,
    pub frames: usize,
    pub seed: u32,
}

impl Default for GameArgs {
    fn default() -> Self {
        Self {
            aircraft: AircraftKind::Cessna,
            demo: false,
            menu: false,
            controls: false,
            camera: CameraMode::Chase,
            screenshot: None,
            frames: 90,
            seed: 7,
        }
    }
}

fn next_value(args: &[String], i: &mut usize, inline: Option<String>) -> Option<String> {
    if inline.is_some() {
        return inline;
    }
    *i += 1;
    args.get(*i).cloned()
}

impl GameArgs {
    pub fn parse() -> Self {
        let mut out = Self::default();
        let args: Vec<String> = std::env::args().skip(1).collect();
        let mut i = 0;
        while i < args.len() {
            let (key, inline) = match args[i].split_once('=') {
                Some((k, v)) => (k.to_string(), Some(v.to_string())),
                None => (args[i].clone(), None),
            };
            match key.as_str() {
                "--aircraft" => {
                    if let Some(v) = next_value(&args, &mut i, inline) {
                        out.aircraft = AircraftKind::from_arg(&v).unwrap_or(AircraftKind::Cessna);
                    }
                }
                "--camera" => {
                    if let Some(v) = next_value(&args, &mut i, inline) {
                        out.camera = CameraMode::from_arg(&v).unwrap_or(CameraMode::Chase);
                    }
                }
                "--screenshot" => out.screenshot = next_value(&args, &mut i, inline),
                "--frames" => {
                    out.frames = next_value(&args, &mut i, inline)
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(90)
                }
                "--seed" => {
                    out.seed = next_value(&args, &mut i, inline)
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(7)
                }
                "--demo" => out.demo = true,
                "--menu" => out.menu = true,
                "--controls" => out.controls = true,
                _ => {}
            }
            i += 1;
        }
        out
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Menu,
    Flying,
    Paused,
    Crashed,
    Controls,
}

/// State of the key-binding screen.
#[derive(Clone, Debug, Default)]
pub struct ControlsScreen {
    pub selected: usize,
    pub rebinding: Option<Action>,
    pub message: String,
}

pub struct Player {
    pub kind: AircraftKind,
    pub body: Body,
    pub model: AircraftModel,
    pub controls: Controls,
    pub throttle: f32,
    pub on_ground: bool,
    pub stalled: bool,
    pub crashed: bool,
    pub crash_reason: String,
    pub prop_angle: f32,
    pub rotor_angle: f32,
    /// Pitch trim, -1..=1.
    pub trim: f32,
    /// Flap setting, 0..=1 (fixed wing only).
    pub flaps: f32,
    /// Seconds spent flying since the last spawn.
    pub flight_time: f32,
    /// Highest altitude reached since the last spawn, meters.
    pub max_altitude: f32,
    /// Touchdown report, shown briefly after a landing.
    pub landing: Option<LandingReport>,
    pub landing_age: f32,
}

/// Summary of the last touchdown, shown as an on-screen debrief.
#[derive(Clone, Debug)]
pub struct LandingReport {
    pub sink_mps: f32,
    pub bank_deg: f32,
    /// Lateral offset from the runway centreline, if the touchdown was on a runway.
    pub centerline_m: Option<f32>,
    pub speed_kt: f32,
    pub grade: &'static str,
}

impl LandingReport {
    /// 0 = hard, 3 = butter.
    pub fn rating(&self) -> u8 {
        match self.grade {
            "BUTTER" => 3,
            "SMOOTH" => 2,
            "FIRM" => 1,
            _ => 0,
        }
    }
}

pub struct Game {
    pub world: World,
    pub player: Player,
    pub mode: Mode,
    pub camera: CameraRig,
    pub camera_mode: CameraMode,
    pub selected: AircraftKind,
    pub show_help: bool,
    pub time: f32,
    pub frames: usize,
    pub keybinds: Keybinds,
    pub controls_screen: ControlsScreen,
    controls_return: Mode,
    accumulator: f32,
}

/// Build an orientation from compass heading, pitch and bank (all radians except heading).
pub fn orientation_from(heading_deg: f32, pitch: f32, bank: f32) -> Quat {
    Quat::from_rotation_y(-heading_deg.to_radians())
        * Quat::from_rotation_x(pitch)
        * Quat::from_rotation_z(-bank)
}

impl Game {
    pub fn new(args: &GameArgs) -> Self {
        let world = World::new(args.seed);
        let camera_mode = args.camera;
        let mut game = Self {
            world,
            // placeholder, replaced by spawn_player below
            player: Player {
                kind: args.aircraft,
                body: Body::new(Vec3::ZERO, Quat::IDENTITY),
                model: models::build(args.aircraft),
                controls: Controls::default(),
                throttle: 0.0,
                on_ground: true,
                stalled: false,
                crashed: false,
                crash_reason: String::new(),
                prop_angle: 0.0,
                rotor_angle: 0.0,
                trim: 0.0,
                flaps: 0.0,
                flight_time: 0.0,
                max_altitude: 0.0,
                landing: None,
                landing_age: 0.0,
            },
            mode: Mode::Menu,
            camera: CameraRig::new(CameraMode::Orbit, args.aircraft.spec(), &Body::new(
                Vec3::ZERO,
                Quat::IDENTITY,
            )),
            camera_mode,
            selected: args.aircraft,
            show_help: false,
            time: 0.0,
            frames: 0,
            keybinds: Keybinds::load(&input::config_path()),
            controls_screen: ControlsScreen::default(),
            controls_return: Mode::Menu,
            accumulator: 0.0,
        };

        game.spawn_player(args.aircraft, args.demo);
        if args.demo {
            game.mode = Mode::Flying;
            game.camera = CameraRig::new(camera_mode, args.aircraft.spec(), &game.player.body);
        } else if args.menu || args.controls || args.screenshot.is_none() {
            game.mode = Mode::Menu;
            game.camera = CameraRig::new(CameraMode::Orbit, args.aircraft.spec(), &game.player.body);
        } else {
            game.mode = Mode::Flying;
            game.camera = CameraRig::new(camera_mode, args.aircraft.spec(), &game.player.body);
        }
        if args.controls {
            game.open_controls(Mode::Menu);
        }
        game
    }

    pub fn spawn_player(&mut self, kind: AircraftKind, airborne: bool) {
        let spec = kind.spec();
        let model = models::build(kind);
        let (orient, pos, vel, throttle) = if airborne {
            let (alt, speed, pitch, bank, thr) = match kind {
                AircraftKind::Cessna => (380.0, 50.0, 0.04, 0.28, 0.65),
                AircraftKind::Boeing => (900.0, 140.0, 0.02, 0.16, 0.62),
                AircraftKind::Helicopter => {
                    let hover = match &spec.dynamics {
                        Dynamics::Helicopter(h) => h.hover_collective(),
                        _ => 0.6,
                    };
                    (180.0, 8.0, -0.05, 0.10, hover + 0.03)
                }
            };
            let orient = orientation_from(38.0, pitch, bank);
            (
                orient,
                vec3(220.0, alt, 520.0),
                orient * vec3(0.0, 0.0, -speed),
                thr,
            )
        } else {
            let ground = self.world.ground_y(spec.spawn.x, spec.spawn.y);
            (
                orientation_from(spec.spawn_heading, 0.0, 0.0),
                vec3(spec.spawn.x, ground + spec.gear_height, spec.spawn.y),
                Vec3::ZERO,
                0.0,
            )
        };

        let mut body = Body::new(pos, orient);
        body.vel = vel;
        self.player = Player {
            kind,
            body,
            model,
            controls: Controls {
                throttle,
                ..Default::default()
            },
            throttle,
            on_ground: !airborne,
            stalled: false,
            crashed: false,
            crash_reason: String::new(),
            prop_angle: 0.0,
            rotor_angle: 0.0,
            trim: 0.0,
            flaps: 0.0,
            flight_time: 0.0,
            max_altitude: pos.y,
            landing: None,
            landing_age: 0.0,
        };
        self.accumulator = 0.0;
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
        match self.mode {
            Mode::Menu => {
                self.handle_menu_input();
                if self.mode == Mode::Menu {
                    self.camera.mode = CameraMode::Orbit;
                    self.camera.update(dt, self.selected.spec(), &self.player.body);
                    self.animate(dt * 0.25);
                }
            }
            Mode::Flying => {
                self.handle_flight_input(dt);
                if self.mode == Mode::Flying {
                    self.player.flight_time += dt;
                    if self.player.landing.is_some() {
                        self.player.landing_age += dt;
                        if self.player.landing_age > 5.0 {
                            self.player.landing = None;
                        }
                    }
                    self.accumulator += dt.min(0.1);
                    let mut n = 0;
                    while self.accumulator >= FIXED_DT && n < 12 {
                        self.physics_step(FIXED_DT);
                        self.accumulator -= FIXED_DT;
                        n += 1;
                        if self.mode != Mode::Flying {
                            break;
                        }
                    }
                    self.camera.mode = self.camera_mode;
                    self.camera
                        .update(dt, self.player.kind.spec(), &self.player.body);
                    self.animate(dt);
                    self.update_stall();
                }
            }
            Mode::Paused => self.handle_pause_input(),
            Mode::Crashed => {
                self.handle_crash_input();
                self.camera.mode = CameraMode::Chase;
                self.camera
                    .update(dt, self.player.kind.spec(), &self.player.body);
            }
            Mode::Controls => {
                self.handle_controls_input();
                if self.mode == Mode::Controls {
                    self.camera.mode = CameraMode::Orbit;
                    self.camera
                        .update(dt, self.player.kind.spec(), &self.player.body);
                    self.animate(dt * 0.25);
                }
            }
        }
    }

    fn animate(&mut self, dt: f32) {
        let prop_rate = 10.0 + self.player.throttle * 90.0;
        self.player.prop_angle =
            (self.player.prop_angle + dt * prop_rate) % std::f32::consts::TAU;
        let rotor_rate = 8.0 + self.player.throttle * 30.0;
        self.player.rotor_angle =
            (self.player.rotor_angle + dt * rotor_rate) % std::f32::consts::TAU;
    }

    fn update_stall(&mut self) {
        let spec = self.player.kind.spec();
        let alpha = self.player.body.alpha_rel(self.player.controls.wind);
        self.player.stalled = match &spec.dynamics {
            Dynamics::FixedWing(fw) => {
                !self.player.on_ground
                    && self.player.body.speed() > 5.0
                    && alpha > fw.alpha_stall * 0.92
            }
            Dynamics::Helicopter(_) => false,
        };
        if self.player.stalled {
            // Stall buffet shakes the camera as a warning.
            self.camera.kick(0.04);
        }
    }

    fn physics_step(&mut self, dt: f32) {
        let spec = self.player.kind.spec();
        let mut body = self.player.body.clone();
        step(&mut body, &spec.dynamics, &self.player.controls, dt);

        if !body.pos.is_finite() || !body.vel.is_finite() {
            self.spawn_player(self.player.kind, false);
            return;
        }

        let (x, z) = (body.pos.x, body.pos.z);
        let water = self.world.is_water(x, z);
        let ground = if water {
            0.3
        } else {
            self.world.ground_y(x, z)
        };

        let contact = ground_contact(
            &mut body,
            &spec.dynamics,
            &self.player.controls,
            ground,
            spec.gear_height,
            spec.max_ground_pitch,
            self.player.on_ground,
            dt,
        );

        if contact.just_touched {
            let slope = self.world.slope_at(x, z);
            let flat = self.world.is_on_runway(x, z) || slope < 0.12;
            let reason: Option<String> = if water {
                Some("Ditched into the ocean".to_string())
            } else if contact.impact_speed > spec.landing_limit {
                Some(format!(
                    "Hard landing  ({:.1} m/s descent)",
                    contact.impact_speed
                ))
            } else if body.bank().abs() > 0.6 {
                Some("Wing strike on touchdown".to_string())
            } else if !flat && (contact.impact_speed > 1.5 || body.speed() > 18.0) {
                Some("Terrain impact".to_string())
            } else {
                None
            };
            if let Some(reason) = reason {
                self.player.body = body;
                self.player.on_ground = false;
                self.player.crashed = true;
                self.player.crash_reason = reason;
                self.mode = Mode::Crashed;
                self.camera.kick(1.2);
                return;
            }
        }

        self.player.on_ground = contact.on_ground;
        self.player.body = body;
        self.player.max_altitude = self.player.max_altitude.max(self.player.body.pos.y);

        if contact.just_touched {
            self.camera.kick((contact.impact_speed * 0.18).clamp(0.05, 0.9));
        }
        if contact.just_touched && contact.impact_speed > 0.05 {
            let on_runway = self.world.is_on_runway(x, z);
            let bank_deg = self.player.body.bank().abs().to_degrees();
            let sink = contact.impact_speed;
            let grade = if sink < 0.8 && bank_deg < 5.0 {
                "BUTTER"
            } else if sink < 1.5 && bank_deg < 10.0 {
                "SMOOTH"
            } else if sink < 2.5 {
                "FIRM"
            } else {
                "HARD"
            };
            self.player.landing = Some(LandingReport {
                sink_mps: sink,
                bank_deg,
                centerline_m: on_runway.then(|| x.abs()),
                speed_kt: self.player.body.speed_kt(),
                grade,
            });
            self.player.landing_age = 0.0;
        }
    }

    // ---------------------------------------------------------------- input

    fn handle_menu_input(&mut self) {
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
            self.cycle_selection(1);
        }
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
            self.cycle_selection(-1);
        }
        for (i, key) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3]
            .iter()
            .enumerate()
        {
            if is_key_pressed(*key) {
                self.select(AircraftKind::ALL[i]);
            }
        }
        if is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space) {
            self.start_flight(self.selected);
        }
        if is_key_pressed(KeyCode::K) {
            self.open_controls(Mode::Menu);
        }
        if is_key_pressed(KeyCode::Escape) {
            std::process::exit(0);
        }
    }

    fn cycle_selection(&mut self, dir: i32) {
        let n = AircraftKind::ALL.len() as i32;
        let idx = (self.selected.index() as i32 + dir).rem_euclid(n) as usize;
        self.select(AircraftKind::ALL[idx]);
    }

    fn select(&mut self, kind: AircraftKind) {
        self.selected = kind;
        self.spawn_player(kind, false);
        self.camera = CameraRig::new(
            CameraMode::Orbit,
            kind.spec(),
            &self.player.body,
        );
    }

    pub fn start_flight(&mut self, kind: AircraftKind) {
        self.selected = kind;
        self.spawn_player(kind, false);
        self.mode = Mode::Flying;
        self.camera_mode = CameraMode::Chase;
        self.camera = CameraRig::new(CameraMode::Chase, kind.spec(), &self.player.body);
        self.show_help = false;
    }

    fn enter_menu(&mut self) {
        self.mode = Mode::Menu;
        self.spawn_player(self.selected, false);
        self.camera = CameraRig::new(
            CameraMode::Orbit,
            self.selected.spec(),
            &self.player.body,
        );
    }

    fn reset_flight(&mut self) {
        let kind = self.player.kind;
        self.spawn_player(kind, false);
        self.mode = Mode::Flying;
        self.camera = CameraRig::new(self.camera_mode, kind.spec(), &self.player.body);
    }

    fn handle_flight_input(&mut self, dt: f32) {
        if is_key_pressed(KeyCode::P) {
            self.mode = Mode::Paused;
            return;
        }
        if is_key_pressed(KeyCode::H) {
            self.show_help = !self.show_help;
        }
        if is_key_pressed(KeyCode::C) {
            self.camera_mode = self.camera_mode.next();
        }
        if is_key_pressed(KeyCode::R) {
            self.reset_flight();
            return;
        }
        if is_key_pressed(KeyCode::Escape) {
            self.enter_menu();
            return;
        }
        for (i, key) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3]
            .iter()
            .enumerate()
        {
            if is_key_pressed(*key) {
                self.start_flight(AircraftKind::ALL[i]);
                return;
            }
        }

        let mut target = Controls::default();
        if self.keybinds.down(Action::PitchUp) {
            target.pitch += 1.0;
        }
        if self.keybinds.down(Action::PitchDown) {
            target.pitch -= 1.0;
        }
        if self.keybinds.down(Action::RollLeft) {
            target.roll -= 1.0;
        }
        if self.keybinds.down(Action::RollRight) {
            target.roll += 1.0;
        }
        if self.keybinds.down(Action::YawLeft) {
            target.yaw -= 1.0;
        }
        if self.keybinds.down(Action::YawRight) {
            target.yaw += 1.0;
        }

        let throttle_rate = 0.45;
        if self.keybinds.down(Action::ThrottleUp) {
            self.player.throttle = (self.player.throttle + throttle_rate * dt).min(1.0);
        }
        if self.keybinds.down(Action::ThrottleDown) {
            self.player.throttle = (self.player.throttle - throttle_rate * dt).max(0.0);
        }
        target.throttle = self.player.throttle;
        target.brake = self.keybinds.down(Action::Brake);

        // Trim and flaps are persistent settings, not spring-loaded axes.
        if self.keybinds.down(Action::TrimUp) {
            self.player.trim = (self.player.trim + 0.6 * dt).min(1.0);
        }
        if self.keybinds.down(Action::TrimDown) {
            self.player.trim = (self.player.trim - 0.6 * dt).max(-1.0);
        }
        let heli = self.player.kind.spec().dynamics.is_helicopter();
        if !heli && self.keybinds.pressed(Action::Flaps) {
            self.player.flaps = if self.player.flaps < 0.25 {
                0.5
            } else if self.player.flaps < 0.75 {
                1.0
            } else {
                0.0
            };
        }

        let rate = if heli { 2.5 } else { 3.5 };
        self.player
            .controls
            .approach(&target, rate, 1000.0, dt);
        self.player.controls.trim = self.player.trim * 0.6;
        self.player.controls.flaps = self.player.flaps;
        self.player.controls.wind = self.wind_vector();
    }

    /// Light, slowly shifting wind with a gentle gust component.
    fn wind_vector(&self) -> Vec3 {
        let t = self.time;
        let angle = 2.4 + 0.5 * (t * 0.02).sin();
        let gust = 1.0 + 0.6 * (t * 0.9).sin() * (t * 0.37 + 1.1).sin();
        let speed = (2.2 * gust).max(0.0);
        vec3(angle.cos() * speed, 0.0, angle.sin() * speed)
    }

    fn handle_pause_input(&mut self) {
        if is_key_pressed(KeyCode::P) {
            self.mode = Mode::Flying;
        }
        if is_key_pressed(KeyCode::K) {
            self.open_controls(Mode::Paused);
        }
        if is_key_pressed(KeyCode::Escape) {
            self.enter_menu();
        }
        if is_key_pressed(KeyCode::R) {
            self.reset_flight();
        }
    }

    fn open_controls(&mut self, from: Mode) {
        self.controls_return = from;
        self.controls_screen = ControlsScreen::default();
        self.mode = Mode::Controls;
    }

    fn save_keybinds(&self) {
        let path = input::config_path();
        if let Err(err) = self.keybinds.save(&path) {
            eprintln!("could not save key bindings to {}: {err}", path.display());
        }
    }

    fn handle_controls_input(&mut self) {
        if let Some(action) = self.controls_screen.rebinding {
            if let Some(key) = get_last_key_pressed() {
                if key == KeyCode::Escape {
                    self.controls_screen.rebinding = None;
                    self.controls_screen.message = "Rebind cancelled".to_string();
                } else if input::is_reserved(key) {
                    self.controls_screen.message =
                        format!("{} is reserved by the game", input::key_name(key));
                } else {
                    self.keybinds.bind(action, key);
                    self.save_keybinds();
                    self.controls_screen.rebinding = None;
                    self.controls_screen.message =
                        format!("{} bound to {}", action.label(), input::key_name(key));
                }
            }
            return;
        }

        if is_key_pressed(KeyCode::Escape) {
            self.mode = self.controls_return;
            return;
        }
        let n = Action::COUNT;
        if is_key_pressed(KeyCode::Up) {
            self.controls_screen.selected = (self.controls_screen.selected + n - 1) % n;
        }
        if is_key_pressed(KeyCode::Down) {
            self.controls_screen.selected = (self.controls_screen.selected + 1) % n;
        }
        if is_key_pressed(KeyCode::Enter) {
            self.controls_screen.rebinding = Some(Action::ALL[self.controls_screen.selected]);
            self.controls_screen.message = "Press a key to bind (ESC to cancel)".to_string();
        }
        if is_key_pressed(KeyCode::R) {
            self.keybinds.reset_to_defaults();
            self.save_keybinds();
            self.controls_screen.message = "Default bindings restored".to_string();
        }
    }

    fn handle_crash_input(&mut self) {
        if is_key_pressed(KeyCode::R) {
            self.reset_flight();
        }
        if is_key_pressed(KeyCode::Escape) {
            self.enter_menu();
        }
    }

    // ----------------------------------------------------------------- draw

    pub fn draw(&self) {
        clear_background(Color::new(0.55, 0.72, 0.88, 1.0));
        set_camera(&self.camera.to_camera3d());
        let wind = self.wind_vector();
        self.world.draw(self.camera.pos, wind);
        self.draw_shadow();
        let hide_body = self.camera_mode == CameraMode::Cockpit && self.mode != Mode::Menu;
        models::draw(
            &self.player.model,
            &self.player.body,
            self.player.prop_angle,
            self.player.rotor_angle,
            hide_body,
            self.time,
        );
        set_default_camera();

        match self.mode {
            Mode::Menu => hud::draw_menu(self.selected, self.time, &self.keybinds),
            Mode::Flying => {
                hud::draw_flight_hud(&self.hud_state());
                if self.show_help {
                    hud::draw_help(self.player.kind, &self.keybinds);
                }
            }
            Mode::Paused => {
                hud::draw_flight_hud(&self.hud_state());
                hud::draw_pause();
            }
            Mode::Crashed => {
                hud::draw_flight_hud(&self.hud_state());
                hud::draw_crash(&self.player.crash_reason);
            }
            Mode::Controls => {
                hud::draw_controls(
                    &self.keybinds,
                    &self.controls_screen,
                    self.controls_return != Mode::Menu,
                );
            }
        }
    }

    /// Soft blob shadow under the aircraft, projected onto the ground.
    fn draw_shadow(&self) {
        let spec = self.player.kind.spec();
        let p = self.player.body.pos;
        let ground = if self.world.is_water(p.x, p.z) {
            crate::world::WATER_LEVEL
        } else {
            self.world.ground_y(p.x, p.z)
        };
        let agl = (p.y - ground - spec.gear_height).max(0.0);
        let fade = (1.0 - agl / 150.0).clamp(0.0, 1.0);
        if fade <= 0.02 {
            return;
        }
        let scale = spec.shadow_radius * (1.0 + agl * 0.004) * (0.35 + 0.65 * fade);
        // Keep the shadow above the runway / apron surface, which sits a few
        // centimetres above the terrain height.
        let y = if self.world.is_on_runway(p.x, p.z) {
            crate::world::AIRPORT_ELEV + 0.2
        } else {
            ground + 0.1
        };
        let transform = Mat4::from_translation(vec3(p.x, y, p.z))
            * Mat4::from_scale(vec3(scale, 1.0, scale));
        // Draw without depth test: the translucent blob must not write depth
        // in front of the undercarriage, which sits just above the ground.
        unsafe {
            get_internal_gl().quad_gl.depth_test(false);
        }
        crate::mesh_util::draw_mesh_at(&self.world.shadow, transform);
        unsafe {
            get_internal_gl().quad_gl.depth_test(true);
        }
    }

    fn hud_state(&self) -> HudState<'_> {
        HudState {
            body: &self.player.body,
            spec: self.player.kind.spec(),
            controls: &self.player.controls,
            throttle: self.player.throttle,
            stalled: self.player.stalled,
            on_ground: self.player.on_ground,
            trim: self.player.trim,
            flaps: self.player.flaps,
            flight_time: self.player.flight_time,
            max_altitude: self.player.max_altitude,
            landing: self.player.landing.as_ref(),
            landing_age: self.player.landing_age,
            camera: if self.mode == Mode::Menu {
                CameraMode::Orbit
            } else {
                self.camera_mode
            },
            time: self.time,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn orientation_from_heading() {
        for heading in [0.0f32, 45.0, 90.0, 180.0, 270.0] {
            let body = Body::new(Vec3::ZERO, orientation_from(heading, 0.0, 0.0));
            let got = body.heading_deg();
            let diff = (got - heading).abs().min(360.0 - (got - heading).abs());
            assert!(diff < 0.1, "heading {heading} -> {got}");
        }
    }

    #[test]
    fn orientation_from_bank() {
        let body = Body::new(Vec3::ZERO, orientation_from(0.0, 0.0, 0.4));
        assert!((body.bank() - 0.4).abs() < 0.01, "bank = {}", body.bank());
    }

    #[test]
    fn default_starts_in_menu() {
        let game = Game::new(&GameArgs::default());
        assert_eq!(game.mode, Mode::Menu);
    }

    #[test]
    fn screenshot_mode_starts_parked_on_runway() {
        let args = GameArgs {
            screenshot: Some("x.png".into()),
            ..Default::default()
        };
        let game = Game::new(&args);
        assert_eq!(game.mode, Mode::Flying);
        assert!(game.player.on_ground);
        let spec = game.player.kind.spec();
        assert!((game.player.body.pos.y - (12.0 + spec.gear_height)).abs() < 0.1);
    }

    #[test]
    fn demo_spawns_airborne() {
        let args = GameArgs {
            demo: true,
            ..Default::default()
        };
        let game = Game::new(&args);
        assert_eq!(game.mode, Mode::Flying);
        assert!(!game.player.on_ground);
        assert!(game.player.body.pos.y > 100.0);
        assert!(game.player.body.speed() > 10.0);
    }

    use crate::world::AIRPORT_ELEV;

    fn parked_game(kind: AircraftKind) -> Game {
        let args = GameArgs {
            aircraft: kind,
            screenshot: Some("x.png".into()),
            ..Default::default()
        };
        Game::new(&args)
    }

    #[test]
    fn neutral_flight_stays_controlled() {
        for kind in AircraftKind::ALL {
            let args = GameArgs {
                aircraft: kind,
                demo: true,
                ..Default::default()
            };
            let mut game = Game::new(&args);
            for _ in 0..(25.0 / FIXED_DT) as usize {
                game.physics_step(FIXED_DT);
                if game.mode != Mode::Flying {
                    break;
                }
            }
            assert_eq!(
                game.mode,
                Mode::Flying,
                "{kind:?} crashed during neutral flight: {}",
                game.player.crash_reason
            );
            let p = game.player.body.pos;
            assert!(p.is_finite() && p.y > 0.0, "{kind:?} ended at {p}");
        }
    }

    #[test]
    fn cessna_can_take_off_from_runway() {
        let mut game = parked_game(AircraftKind::Cessna);
        assert!(game.player.on_ground);
        let mut max_alt = 0.0f32;
        for _ in 0..(45.0 / FIXED_DT) as usize {
            let speed = game.player.body.speed();
            game.player.controls.throttle = 1.0;
            game.player.controls.pitch = if speed > 26.0 { 1.0 } else { 0.0 };
            game.physics_step(FIXED_DT);
            max_alt = max_alt.max(game.player.body.pos.y);
            if !game.player.on_ground && game.player.body.pos.y > 40.0 {
                break;
            }
        }
        assert_eq!(game.mode, Mode::Flying);
        assert!(
            !game.player.on_ground,
            "Cessna never left the runway (max alt {max_alt})"
        );
        assert!(game.player.body.pos.y > 20.0);
    }

    #[test]
    fn boeing_can_take_off_from_runway() {
        let mut game = parked_game(AircraftKind::Boeing);
        let mut max_alt = 0.0f32;
        for _ in 0..(70.0 / FIXED_DT) as usize {
            let speed = game.player.body.speed();
            game.player.controls.throttle = 1.0;
            game.player.controls.pitch = if speed > 72.0 { 1.0 } else { 0.0 };
            game.physics_step(FIXED_DT);
            max_alt = max_alt.max(game.player.body.pos.y);
            if !game.player.on_ground && game.player.body.pos.y > 25.0 {
                break;
            }
        }
        assert_eq!(game.mode, Mode::Flying);
        assert!(
            !game.player.on_ground,
            "Boeing never left the runway (max alt {max_alt})"
        );
    }

    #[test]
    fn helicopter_can_lift_off() {
        let hover = match &AircraftKind::Helicopter.spec().dynamics {
            Dynamics::Helicopter(h) => h.hover_collective(),
            _ => 0.6,
        };
        let mut game = parked_game(AircraftKind::Helicopter);
        let ground = game.player.body.pos.y;
        for _ in 0..(15.0 / FIXED_DT) as usize {
            game.player.controls.throttle = hover + 0.15;
            game.physics_step(FIXED_DT);
        }
        assert!(!game.player.on_ground, "helicopter never lifted off");
        assert!(game.player.body.pos.y > ground + 5.0);
    }

    #[test]
    fn gentle_landing_on_runway_survives() {
        let mut game = parked_game(AircraftKind::Cessna);
        game.player.body.pos = vec3(0.0, AIRPORT_ELEV + game.player.kind.spec().gear_height + 1.0, 200.0);
        game.player.body.orient = Quat::IDENTITY;
        game.player.body.vel = vec3(0.0, -0.5, -50.0);
        game.player.body.ang_vel = Vec3::ZERO;
        game.player.on_ground = false;
        game.player.throttle = 0.0;
        game.player.controls.throttle = 0.0;
        for _ in 0..(10.0 / FIXED_DT) as usize {
            game.physics_step(FIXED_DT);
            if game.player.on_ground || game.mode == Mode::Crashed {
                break;
            }
        }
        assert_eq!(game.mode, Mode::Flying);
        assert!(game.player.on_ground, "did not touch down");
        let report = game.player.landing.as_ref().expect("touchdown report");
        assert!(report.sink_mps > 0.0);
        assert!(report.centerline_m.is_some(), "landed on the runway");
    }

    #[test]
    fn hard_landing_crashes() {
        let mut game = parked_game(AircraftKind::Cessna);
        game.player.body.pos = vec3(0.0, AIRPORT_ELEV + 8.0, 100.0);
        game.player.body.orient = Quat::IDENTITY;
        game.player.body.vel = vec3(0.0, -12.0, -40.0);
        game.player.on_ground = false;
        for _ in 0..(5.0 / FIXED_DT) as usize {
            game.physics_step(FIXED_DT);
            if game.mode == Mode::Crashed {
                break;
            }
        }
        assert_eq!(game.mode, Mode::Crashed);
        assert!(
            game.player.crash_reason.contains("Hard landing"),
            "reason: {}",
            game.player.crash_reason
        );
    }

    #[test]
    fn ditching_in_ocean_crashes() {
        let mut game = parked_game(AircraftKind::Cessna);
        // find a water point
        let mut spot = None;
        for x in (-7800..0).step_by(200) {
            if game.world.is_water(x as f32, 0.0) {
                spot = Some(vec3(x as f32, 40.0, 0.0));
                break;
            }
        }
        let spot = spot.expect("no ocean found on the island map");
        game.player.body.pos = spot;
        game.player.body.orient = Quat::IDENTITY;
        game.player.body.vel = vec3(0.0, -3.0, -40.0);
        game.player.on_ground = false;
        for _ in 0..(10.0 / FIXED_DT) as usize {
            game.physics_step(FIXED_DT);
            if game.mode == Mode::Crashed {
                break;
            }
        }
        assert_eq!(game.mode, Mode::Crashed);
        assert!(
            game.player.crash_reason.contains("ocean"),
            "reason: {}",
            game.player.crash_reason
        );
    }
}
