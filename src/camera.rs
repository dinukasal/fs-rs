//! Camera rig with chase, cockpit and orbit modes.

use macroquad::prelude::*;

use crate::aircraft::AircraftSpec;
use crate::physics::Body;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraMode {
    Chase,
    Cockpit,
    Orbit,
}

impl CameraMode {
    pub fn next(self) -> Self {
        match self {
            CameraMode::Chase => CameraMode::Cockpit,
            CameraMode::Cockpit => CameraMode::Orbit,
            CameraMode::Orbit => CameraMode::Chase,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CameraMode::Chase => "CHASE",
            CameraMode::Cockpit => "COCKPIT",
            CameraMode::Orbit => "ORBIT",
        }
    }

    pub fn from_arg(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "chase" => Some(Self::Chase),
            "cockpit" => Some(Self::Cockpit),
            "orbit" => Some(Self::Orbit),
            _ => None,
        }
    }
}

pub struct CameraRig {
    pub mode: CameraMode,
    pub pos: Vec3,
    pub target: Vec3,
    pub up: Vec3,
    pub orbit_angle: f32,
}

impl CameraRig {
    pub fn new(mode: CameraMode, spec: &AircraftSpec, body: &Body) -> Self {
        let mut rig = Self {
            mode,
            pos: Vec3::ZERO,
            target: Vec3::ZERO,
            up: Vec3::Y,
            orbit_angle: 0.7,
        };
        rig.snap(spec, body);
        rig
    }

    /// Place the camera exactly at its desired pose (no smoothing).
    pub fn snap(&mut self, spec: &AircraftSpec, body: &Body) {
        self.update_inner(1.0, spec, body, true);
    }

    pub fn update(&mut self, dt: f32, spec: &AircraftSpec, body: &Body) {
        self.update_inner(dt, spec, body, false);
    }

    fn update_inner(&mut self, dt: f32, spec: &AircraftSpec, body: &Body, snap: bool) {
        match self.mode {
            CameraMode::Chase => {
                let desired =
                    body.pos + body.orient * vec3(0.0, spec.chase_up, spec.chase_back);
                let look = body.pos + body.forward() * 6.0 + body.up() * 1.0;
                let up_target = Vec3::Y.lerp(body.up(), 0.35).normalize_or(Vec3::Y);
                if snap {
                    self.pos = desired;
                    self.target = look;
                    self.up = up_target;
                } else {
                    let k = 1.0 - (-dt * 8.0).exp();
                    self.pos = self.pos.lerp(desired, k);
                    self.target = self.target.lerp(look, 1.0 - (-dt * 10.0).exp());
                    self.up = self.up.lerp(up_target, k).normalize_or(Vec3::Y);
                }
            }
            CameraMode::Cockpit => {
                self.pos = body.pos + body.orient * spec.cockpit_offset;
                self.target = self.pos + body.forward() * 100.0 + body.up() * 8.0;
                self.up = body.up();
            }
            CameraMode::Orbit => {
                self.orbit_angle += dt * 0.18;
                let r = spec.orbit_radius;
                self.pos = body.pos
                    + vec3(
                        self.orbit_angle.sin() * r,
                        r * 0.28 + spec.gear_height,
                        self.orbit_angle.cos() * r,
                    );
                self.target = body.pos + Vec3::Y * spec.gear_height * 0.4;
                self.up = Vec3::Y;
            }
        }
    }

    pub fn to_camera3d(&self) -> Camera3D {
        Camera3D {
            position: self.pos,
            target: self.target,
            up: self.up,
            fovy: 60f32.to_radians(),
            z_near: 0.4,
            z_far: 26000.0,
            ..Default::default()
        }
    }
}
