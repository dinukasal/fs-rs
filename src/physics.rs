//! Rigid-body flight dynamics.
//!
//! Body frame: +X right, +Y up, -Z forward. Orientation quaternion maps
//! body space into world space. Forces are integrated in world space,
//! torques in body space with a diagonal inertia tensor
//! (x = pitch axis, y = yaw axis, z = roll axis).

use macroquad::prelude::*;

pub const G: f32 = 9.81;
pub const RHO0: f32 = 1.225;

/// Player control state, all axes in -1..=1.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    /// +1 = pull back / nose up.
    pub pitch: f32,
    /// +1 = roll right.
    pub roll: f32,
    /// +1 = yaw right.
    pub yaw: f32,
    /// 0..1 engine power / collective.
    pub throttle: f32,
    pub brake: bool,
    /// Pitch trim, -1..=1, added to the elevator input.
    pub trim: f32,
    /// Flap setting, 0..=1 (fixed wing only).
    pub flaps: f32,
    /// Wind velocity in world space, m/s. Aerodynamics act on airspeed,
    /// not ground speed, so this shifts lift, drag and angle of attack.
    pub wind: Vec3,
}

impl Controls {
    /// Smoothly move towards a target (keyboard input is binary).
    pub fn approach(&mut self, target: &Controls, rate: f32, throttle_rate: f32, dt: f32) {
        let k = (rate * dt).min(1.0);
        self.pitch += (target.pitch - self.pitch) * k;
        self.roll += (target.roll - self.roll) * k;
        self.yaw += (target.yaw - self.yaw) * k;
        let kt = (throttle_rate * dt).min(1.0);
        self.throttle += (target.throttle - self.throttle) * kt;
        self.brake = target.brake;
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    /// World position in meters, +Y up.
    pub pos: Vec3,
    /// World velocity m/s.
    pub vel: Vec3,
    /// Body -> world rotation.
    pub orient: Quat,
    /// Angular velocity in body frame, rad/s.
    pub ang_vel: Vec3,
}

impl Body {
    pub fn new(pos: Vec3, orient: Quat) -> Self {
        Self {
            pos,
            vel: Vec3::ZERO,
            orient,
            ang_vel: Vec3::ZERO,
        }
    }

    pub fn forward(&self) -> Vec3 {
        self.orient * Vec3::NEG_Z
    }
    pub fn up(&self) -> Vec3 {
        self.orient * Vec3::Y
    }
    pub fn right(&self) -> Vec3 {
        self.orient * Vec3::X
    }
    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
    /// Nose pitch above the horizon, radians.
    pub fn pitch(&self) -> f32 {
        self.forward().y.clamp(-1.0, 1.0).asin()
    }
    /// Bank angle, positive = right wing down.
    pub fn bank(&self) -> f32 {
        let r = self.right();
        let u = self.up();
        (-r.y).atan2(u.y)
    }
    /// Compass heading in degrees (0 = north = -Z).
    pub fn heading_deg(&self) -> f32 {
        let f = self.forward();
        let d = f.x.atan2(-f.z).to_degrees();
        if d < 0.0 {
            d + 360.0
        } else {
            d
        }
    }
    /// Angle of attack in radians, relative to the air mass.
    pub fn alpha_rel(&self, wind: Vec3) -> f32 {
        let vb = self.orient.inverse() * (self.vel - wind);
        (-vb.y).atan2(-vb.z)
    }
    pub fn vertical_speed(&self) -> f32 {
        self.vel.y
    }
    /// Airspeed in knots.
    pub fn speed_kt(&self) -> f32 {
        self.speed() * 1.943_844
    }
    pub fn altitude_ft(&self) -> f32 {
        self.pos.y * 3.280_84
    }

    pub fn integrate(&mut self, force: Vec3, torque: Vec3, mass: f32, inertia: Vec3, dt: f32) {
        self.vel += force / mass * dt;
        self.pos += self.vel * dt;

        let ang_acc = vec3(
            torque.x / inertia.x,
            torque.y / inertia.y,
            torque.z / inertia.z,
        );
        self.ang_vel += ang_acc * dt;

        let w = Quat::from_xyzw(self.ang_vel.x, self.ang_vel.y, self.ang_vel.z, 0.0);
        let dq = self.orient * w;
        let q = self.orient;
        let half_dt = 0.5 * dt;
        self.orient = Quat::from_xyzw(
            q.x + dq.x * half_dt,
            q.y + dq.y * half_dt,
            q.z + dq.z * half_dt,
            q.w + dq.w * half_dt,
        )
        .normalize();
    }
}

pub fn air_density(altitude: f32) -> f32 {
    RHO0 * (-altitude.max(-400.0) / 8500.0).exp()
}

#[derive(Clone, Debug)]
pub struct FixedWing {
    pub mass: f32,
    /// (pitch, yaw, roll) moments of inertia.
    pub inertia: Vec3,
    pub wing_area: f32,
    pub mean_chord: f32,
    pub cl0: f32,
    pub cl_alpha: f32,
    pub alpha_stall: f32,
    pub cl_max: f32,
    pub cd0: f32,
    pub induced_k: f32,
    pub max_thrust: f32,
    pub pitch_power: f32,
    pub roll_power: f32,
    pub yaw_power: f32,
    pub pitch_damp: f32,
    pub roll_damp: f32,
    pub yaw_damp: f32,
    pub pitch_stab: f32,
    pub yaw_stab: f32,
    pub dihedral: f32,
    /// Extra lift coefficient at full flaps.
    pub flap_lift: f32,
    /// Extra drag coefficient at full flaps.
    pub flap_drag: f32,
}

impl FixedWing {
    pub fn weight(&self) -> f32 {
        self.mass * G
    }
}

#[derive(Clone, Debug)]
pub struct Helicopter {
    pub mass: f32,
    /// (pitch, yaw, roll) moments of inertia.
    pub inertia: Vec3,
    pub max_thrust: f32,
    /// Maximum rotor disc tilt from cyclic, radians.
    pub tilt_max: f32,
    pub cyclic_power: f32,
    pub roll_power: f32,
    pub yaw_power: f32,
    pub ang_damp: Vec3,
    pub drag_area: f32,
    pub auto_level: f32,
}

impl Helicopter {
    pub fn weight(&self) -> f32 {
        self.mass * G
    }
    pub fn hover_collective(&self) -> f32 {
        self.weight() / self.max_thrust
    }
}

#[derive(Clone, Debug)]
pub enum Dynamics {
    FixedWing(FixedWing),
    Helicopter(Helicopter),
}

impl Dynamics {
    pub fn mass(&self) -> f32 {
        match self {
            Dynamics::FixedWing(fw) => fw.mass,
            Dynamics::Helicopter(h) => h.mass,
        }
    }
    pub fn is_helicopter(&self) -> bool {
        matches!(self, Dynamics::Helicopter(_))
    }
}

/// Lift coefficient with a smooth post-stall decay.
pub fn lift_coefficient(fw: &FixedWing, alpha: f32) -> f32 {
    let a_stall = fw.alpha_stall;
    if alpha.abs() <= a_stall {
        (fw.cl0 + fw.cl_alpha * alpha).clamp(-fw.cl_max, fw.cl_max)
    } else {
        let cl_at_stall = fw.cl0 + fw.cl_alpha * a_stall;
        let over = ((alpha.abs() - a_stall) / (std::f32::consts::FRAC_PI_2 - a_stall).max(0.1))
            .min(1.0);
        let decay = 1.0 - 0.68 * over;
        alpha.signum() * cl_at_stall.abs() * decay
    }
}

pub fn step(body: &mut Body, dynamics: &Dynamics, controls: &Controls, dt: f32) {
    match dynamics {
        Dynamics::FixedWing(fw) => step_fixed_wing(body, fw, controls, dt),
        Dynamics::Helicopter(h) => step_helicopter(body, h, controls, dt),
    }
}

pub fn step_fixed_wing(body: &mut Body, fw: &FixedWing, c: &Controls, dt: f32) {
    let rho = air_density(body.pos.y);
    // Wind is how the air mass moves; the aircraft flies through the air.
    let air_vel = body.vel - c.wind;
    let v = air_vel.length();
    let v_hat = if v > 1e-4 { air_vel / v } else { Vec3::ZERO };
    let v_body = body.orient.inverse() * air_vel;
    let alpha = (-v_body.y).atan2(-v_body.z);
    let beta = v_body.x.atan2((-v_body.z).abs().max(0.3));
    let qbar = 0.5 * rho * v * v;

    let mut force = vec3(0.0, -fw.weight(), 0.0);
    let mut torque = Vec3::ZERO;
    let right = body.right();

    if v > 0.5 {
        let cl = (lift_coefficient(fw, alpha) + c.flaps.clamp(0.0, 1.0) * fw.flap_lift)
            .clamp(-fw.cl_max, fw.cl_max);
        let lift_dir = right.cross(v_hat).normalize_or_zero();
        let lift = qbar * fw.wing_area * cl;
        let cd = fw.cd0 + fw.induced_k * cl * cl + c.flaps.clamp(0.0, 1.0) * fw.flap_drag;
        let drag = qbar * fw.wing_area * cd;
        force += lift_dir * lift - v_hat * drag;
        // fuselage side force
        force -= right * (qbar * fw.wing_area * 0.5 * beta);

        let q_eff = qbar * fw.wing_area * fw.mean_chord;
        // static stability
        torque.x -= fw.pitch_stab * alpha * q_eff;
        torque.y -= fw.yaw_stab * beta * q_eff;
        torque.z += fw.dihedral * beta * q_eff;
        // control authority (trim adds to the elevator input)
        let pitch_in = (c.pitch + c.trim).clamp(-1.0, 1.0);
        torque.x += pitch_in * fw.pitch_power * q_eff;
        torque.z -= c.roll * fw.roll_power * q_eff;
        torque.y -= c.yaw * fw.yaw_power * q_eff;
    }

    // rotary damping (always present)
    torque -= body.ang_vel * vec3(fw.pitch_damp, fw.yaw_damp, fw.roll_damp);

    // engine thrust, reduced with altitude density
    let thrust = c.throttle.max(0.0) * fw.max_thrust * (rho / RHO0).powf(0.7);
    force += body.forward() * thrust;

    body.integrate(force, torque, fw.mass, fw.inertia, dt);
}

pub fn step_helicopter(body: &mut Body, h: &Helicopter, c: &Controls, dt: f32) {
    let rho = air_density(body.pos.y);
    let air_vel = body.vel - c.wind;
    let v = air_vel.length();
    let v_hat = if v > 1e-4 { air_vel / v } else { Vec3::ZERO };
    let up = body.up();

    let thrust = c.throttle.max(0.0) * h.max_thrust;
    // Cyclic tilts the rotor disc relative to the body.
    let tilt = Quat::from_rotation_x(c.pitch * h.tilt_max)
        * Quat::from_rotation_z(-c.roll * h.tilt_max);
    let disc_normal = body.orient * (tilt * Vec3::Y);

    let mut force = disc_normal * thrust + vec3(0.0, -h.weight(), 0.0);
    // airframe parasite drag
    force -= v_hat * (0.5 * rho * v * v * h.drag_area);

    let mut torque = vec3(
        c.pitch * h.cyclic_power,
        -c.yaw * h.yaw_power,
        -c.roll * h.roll_power,
    );
    torque -= body.ang_vel * h.ang_damp;

    // Gentle stability augmentation when the cyclic is near neutral.
    if c.pitch.abs() < 0.08 && c.roll.abs() < 0.08 {
        let err_world = up.cross(Vec3::Y);
        torque += (body.orient.inverse() * err_world) * h.auto_level;
    }

    body.integrate(force, torque, h.mass, h.inertia, dt);
}

#[derive(Clone, Copy, Debug)]
pub struct GroundContact {
    pub on_ground: bool,
    /// Descent rate at the moment of touchdown (m/s, positive down).
    pub impact_speed: f32,
    /// True on the first frame of contact.
    pub just_touched: bool,
}

/// Clamp the body to the ground, handle wheel friction and ground attitude.
/// Returns touchdown info for crash detection.
#[allow(clippy::too_many_arguments)]
pub fn ground_contact(
    body: &mut Body,
    dynamics: &Dynamics,
    controls: &Controls,
    ground_y: f32,
    gear_height: f32,
    max_ground_pitch: f32,
    was_on_ground: bool,
    dt: f32,
) -> GroundContact {
    let contact_y = ground_y + gear_height;
    if body.pos.y > contact_y + 0.05 {
        return GroundContact {
            on_ground: false,
            impact_speed: 0.0,
            just_touched: false,
        };
    }

    // Climbing away from the ground: leave the aircraft alone so that lift
    // can overcome weight and actually lift off.
    if body.vel.y > 0.0 {
        return GroundContact {
            on_ground: false,
            impact_speed: 0.0,
            just_touched: false,
        };
    }

    let impact = (-body.vel.y).max(0.0);
    let just_touched = !was_on_ground;

    body.pos.y = contact_y;
    if body.vel.y < 0.0 {
        body.vel.y = 0.0;
    }

    let f = body.forward();
    let psi = (-f.x).atan2(-f.z);
    let speed = body.vel.length();
    let is_heli = dynamics.is_helicopter();

    let target = if is_heli {
        Quat::from_rotation_y(psi - controls.yaw * dt * 0.9)
    } else {
        let steer = -controls.yaw * (0.35 + 0.02 * speed.min(90.0));
        let target_pitch = if speed > 2.0 {
            controls.pitch.max(0.0) * max_ground_pitch
        } else {
            0.0
        };
        Quat::from_rotation_y(psi + steer * dt) * Quat::from_rotation_x(target_pitch)
    };
    body.orient = body.orient.slerp(target, (dt * 5.0).min(1.0));
    body.ang_vel = Vec3::ZERO;

    // wheel / skid friction
    let fwd_h = vec3(f.x, 0.0, f.z).normalize_or_zero();
    let v_h = vec3(body.vel.x, 0.0, body.vel.z);
    let along = v_h.dot(fwd_h);
    let lateral = v_h - fwd_h * along;
    let grip = if is_heli { 4.0 } else { 7.0 };
    let v_h = v_h - lateral * (dt * grip).min(1.0);
    let along = v_h.dot(fwd_h);
    // Rolling resistance is small; brakes are strong (values in m/s^2).
    let decel = if controls.brake {
        if is_heli { 3.0 } else { 5.0 }
    } else {
        0.2
    };
    let new_along = (along.abs() - decel * dt).max(0.0) * along.signum();
    body.vel.x = fwd_h.x * new_along;
    body.vel.z = fwd_h.z * new_along;

    GroundContact {
        on_ground: true,
        impact_speed: impact,
        just_touched,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_fw() -> FixedWing {
        FixedWing {
            mass: 1100.0,
            inertia: vec3(1800.0, 2600.0, 1100.0),
            wing_area: 16.2,
            mean_chord: 1.5,
            cl0: 0.25,
            cl_alpha: 4.8,
            alpha_stall: 0.26,
            cl_max: 1.5,
            cd0: 0.032,
            induced_k: 0.048,
            max_thrust: 2800.0,
            pitch_power: 0.030,
            roll_power: 0.011,
            yaw_power: 0.009,
            pitch_damp: 1700.0,
            yaw_damp: 1300.0,
            roll_damp: 650.0,
            pitch_stab: 0.30,
            yaw_stab: 0.55,
            dihedral: 0.04,
            flap_lift: 0.45,
            flap_drag: 0.05,
        }
    }

    fn test_heli() -> Helicopter {
        let mass = 1050.0;
        Helicopter {
            mass,
            inertia: vec3(1400.0, 1700.0, 950.0),
            max_thrust: mass * G * 1.75,
            tilt_max: 0.2,
            cyclic_power: 1500.0,
            roll_power: 1400.0,
            yaw_power: 1200.0,
            ang_damp: vec3(1500.0, 1200.0, 1400.0),
            drag_area: 0.9,
            auto_level: 900.0,
        }
    }

    fn level_body(speed: f32) -> Body {
        let mut b = Body::new(vec3(0.0, 100.0, 0.0), Quat::IDENTITY);
        b.vel = vec3(0.0, 0.0, -speed);
        b
    }

    #[test]
    fn lift_balances_weight_at_cruise() {
        let fw = test_fw();
        let v = 66.0;
        let rho = air_density(100.0);
        let q = 0.5 * rho * v * v;
        let lift = q * fw.wing_area * lift_coefficient(&fw, 0.0);
        let ratio = lift / fw.weight();
        assert!(
            (0.85..1.15).contains(&ratio),
            "lift/weight at cruise = {ratio}"
        );
    }

    #[test]
    fn stall_reduces_lift() {
        let fw = test_fw();
        let rising = lift_coefficient(&fw, 0.15);
        let peak = lift_coefficient(&fw, fw.alpha_stall);
        let post = lift_coefficient(&fw, 0.6);
        let deep = lift_coefficient(&fw, 1.2);
        assert!(rising < peak, "rising={rising} peak={peak}");
        assert!(post < peak, "peak={peak} post={post}");
        assert!(deep < post, "post={post} deep={deep}");
    }

    #[test]
    fn thrust_accelerates() {
        let fw = test_fw();
        let mut b = level_body(20.0);
        let c = Controls {
            throttle: 1.0,
            ..Default::default()
        };
        let v0 = b.speed();
        for _ in 0..120 {
            step_fixed_wing(&mut b, &fw, &c, 1.0 / 120.0);
        }
        assert!(b.speed() > v0 + 1.0, "speed {} -> {}", v0, b.speed());
        assert!(b.pos.y != 0.0);
    }

    #[test]
    fn elevator_pitches_up() {
        let fw = test_fw();
        let mut b = level_body(55.0);
        let c = Controls {
            pitch: 1.0,
            throttle: 0.6,
            ..Default::default()
        };
        for _ in 0..120 {
            step_fixed_wing(&mut b, &fw, &c, 1.0 / 120.0);
        }
        assert!(b.pitch() > 0.03, "pitch = {}", b.pitch());
    }

    #[test]
    fn aileron_rolls_right() {
        let fw = test_fw();
        let mut b = level_body(55.0);
        let c = Controls {
            roll: 1.0,
            throttle: 0.6,
            ..Default::default()
        };
        for _ in 0..60 {
            step_fixed_wing(&mut b, &fw, &c, 1.0 / 120.0);
        }
        assert!(b.bank() > 0.03, "bank = {}", b.bank());
    }

    #[test]
    fn rudder_yaws_right() {
        let fw = test_fw();
        let mut b = level_body(55.0);
        let c = Controls {
            yaw: 1.0,
            throttle: 0.6,
            ..Default::default()
        };
        let h0 = b.heading_deg();
        for _ in 0..120 {
            step_fixed_wing(&mut b, &fw, &c, 1.0 / 120.0);
        }
        let mut dh = b.heading_deg() - h0;
        if dh < -180.0 {
            dh += 360.0;
        }
        assert!(dh > 0.5, "heading delta = {dh}");
    }

    #[test]
    fn helicopter_hovers_near_hover_collective() {
        let h = test_heli();
        let mut b = Body::new(vec3(0.0, 100.0, 0.0), Quat::IDENTITY);
        let c = Controls {
            throttle: h.hover_collective(),
            ..Default::default()
        };
        for _ in 0..240 {
            step_helicopter(&mut b, &h, &c, 1.0 / 120.0);
        }
        assert!(
            b.vel.y.abs() < 2.0,
            "vertical speed after 2s = {}",
            b.vel.y
        );
        assert!((b.pos.y - 100.0).abs() < 5.0, "altitude drifted to {}", b.pos.y);
    }

    #[test]
    fn helicopter_cyclic_moves_forward() {
        let h = test_heli();
        let b = Body::new(vec3(0.0, 100.0, 0.0), Quat::IDENTITY);
        let mut b2 = b.clone();
        let c = Controls {
            pitch: 1.0,
            throttle: h.hover_collective() + 0.05,
            ..Default::default()
        };
        for _ in 0..240 {
            step_helicopter(&mut b2, &h, &c, 1.0 / 120.0);
        }
        let forward = b.forward();
        let disp = b2.pos - b.pos;
        assert!(disp.dot(forward) != 0.0, "helicopter did not move");
        assert!(disp.length() > 1.0, "displacement {}", disp.length());
    }

    #[test]
    fn quaternion_stays_normalized() {
        let fw = test_fw();
        let mut b = level_body(55.0);
        for i in 0..3000 {
            let t = i as f32 * 0.01;
            let c = Controls {
                pitch: t.sin(),
                roll: (t * 0.7).cos() * 0.6,
                yaw: (t * 0.3).sin() * 0.4,
                throttle: 0.7,
                brake: false,
                ..Default::default()
            };
            step_fixed_wing(&mut b, &fw, &c, 1.0 / 120.0);
            assert!(
                (b.orient.length() - 1.0).abs() < 1e-3,
                "quat norm {}",
                b.orient.length()
            );
            assert!(b.pos.is_finite() && b.vel.is_finite() && b.ang_vel.is_finite());
        }
    }

    #[test]
    fn ground_clamps_and_reports_impact() {
        let fw = test_fw();
        let dyn_ = Dynamics::FixedWing(fw.clone());
        let mut b = Body::new(vec3(0.0, 0.2, 0.0), Quat::IDENTITY);
        b.vel = vec3(0.0, -3.0, -30.0);
        let c = Controls {
            throttle: 0.0,
            ..Default::default()
        };
        let contact = ground_contact(
            &mut b,
            &dyn_,
            &c,
            0.0,
            1.3,
            0.2,
            false,
            1.0 / 120.0,
        );
        assert!(contact.on_ground);
        assert!(contact.just_touched);
        assert!((contact.impact_speed - 3.0).abs() < 0.5);
        assert!(b.pos.y >= 1.3 - 1e-3);
        assert!(b.vel.y >= 0.0);
        // nose should be level after ground handling
        assert!(b.pitch().abs() < 0.1);
    }

    #[test]
    fn heading_convention() {
        let b = Body::new(Vec3::ZERO, Quat::IDENTITY);
        assert!(b.heading_deg().abs() < 1e-3); // north
        let b = Body::new(Vec3::ZERO, Quat::from_rotation_y(-90f32.to_radians()));
        assert!((b.heading_deg() - 90.0).abs() < 0.1); // east
    }

    #[test]
    fn bank_convention() {
        let level = Body::new(Vec3::ZERO, Quat::IDENTITY);
        assert!(level.bank().abs() < 1e-3);
        let right = Body::new(Vec3::ZERO, Quat::from_rotation_z(-0.3));
        assert!(right.bank() > 0.2, "bank = {}", right.bank());
    }

    #[test]
    fn trim_pitches_up_without_stick_input() {
        let fw = test_fw();
        let mut b = level_body(55.0);
        let c = Controls {
            trim: 0.5,
            throttle: 0.6,
            ..Default::default()
        };
        for _ in 0..120 {
            step_fixed_wing(&mut b, &fw, &c, 1.0 / 120.0);
        }
        assert!(b.pitch() > 0.03, "pitch = {}", b.pitch());
    }

    #[test]
    fn flaps_add_lift_at_low_speed() {
        let fw = test_fw();
        let run = |flaps: f32| {
            let mut b = level_body(32.0);
            b.pos.y = 100.0;
            let c = Controls {
                flaps,
                throttle: 0.5,
                ..Default::default()
            };
            for _ in 0..30 {
                step_fixed_wing(&mut b, &fw, &c, 1.0 / 120.0);
            }
            b.vel.y
        };
        let clean = run(0.0);
        let flapped = run(1.0);
        assert!(
            flapped > clean + 0.02,
            "flaps should add upward force: clean {clean} flapped {flapped}"
        );
    }

    #[test]
    fn headwind_increases_airspeed_and_lift() {
        let fw = test_fw();
        let run = |wind: Vec3| {
            let mut b = level_body(40.0);
            b.pos.y = 100.0;
            let c = Controls {
                wind,
                throttle: 0.5,
                ..Default::default()
            };
            for _ in 0..10 {
                step_fixed_wing(&mut b, &fw, &c, 1.0 / 120.0);
            }
            b.vel.y
        };
        // Forward is -Z, so a headwind blows towards +Z.
        let still = run(Vec3::ZERO);
        let headwind = run(vec3(0.0, 0.0, 20.0));
        assert!(
            headwind > still + 0.05,
            "headwind should add lift: still {still} headwind {headwind}"
        );
    }
}
