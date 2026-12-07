//! Aircraft specifications: Cessna 172, Boeing 737 and a light helicopter.

use std::sync::LazyLock;

use macroquad::prelude::*;

use crate::physics::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AircraftKind {
    Cessna,
    Boeing,
    Helicopter,
}

impl AircraftKind {
    pub const ALL: [AircraftKind; 3] = [
        AircraftKind::Cessna,
        AircraftKind::Boeing,
        AircraftKind::Helicopter,
    ];

    pub fn from_arg(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "cessna" | "c172" | "c-172" => Some(Self::Cessna),
            "boeing" | "737" | "b737" => Some(Self::Boeing),
            "helicopter" | "heli" | "chopper" => Some(Self::Helicopter),
            _ => None,
        }
    }

    pub fn spec(self) -> &'static AircraftSpec {
        match self {
            AircraftKind::Cessna => &CESSNA,
            AircraftKind::Boeing => &BOEING,
            AircraftKind::Helicopter => &HELI,
        }
    }

    pub fn index(self) -> usize {
        match self {
            AircraftKind::Cessna => 0,
            AircraftKind::Boeing => 1,
            AircraftKind::Helicopter => 2,
        }
    }
}

impl AircraftSpec {
    pub fn kind_label(&self) -> &'static str {
        if self.dynamics.is_helicopter() {
            "ROTORCRAFT"
        } else {
            "FIXED WING"
        }
    }
}

pub struct AircraftSpec {
    #[allow(dead_code)]
    pub kind: AircraftKind,
    pub name: &'static str,
    pub class: &'static str,
    pub description: &'static str,
    pub dynamics: Dynamics,
    /// Height of the wheels / skids below the CG.
    pub gear_height: f32,
    /// Maximum nose-up attitude while rolling on the ground (radians).
    pub max_ground_pitch: f32,
    /// Recommended rotation speed (m/s) shown in the HUD.
    pub rotate_speed: f32,
    /// Maximum touchdown descent rate before it counts as a crash (m/s).
    pub landing_limit: f32,
    pub chase_back: f32,
    pub chase_up: f32,
    /// Radius of the ground shadow blob, meters.
    pub shadow_radius: f32,
    pub cockpit_offset: Vec3,
    pub orbit_radius: f32,
    pub accent: Color,
    pub cruise_kt: f32,
    pub ceiling_ft: f32,
    /// Ground spawn point (x, z); altitude comes from the terrain.
    pub spawn: Vec2,
    pub spawn_heading: f32,
}

static CESSNA: LazyLock<AircraftSpec> = LazyLock::new(|| AircraftSpec {
    kind: AircraftKind::Cessna,
    name: "Cessna 172S Skyhawk",
    class: "Light single-engine prop",
    description: "Forgiving high-wing trainer. Slow, light and happy to cruise at low altitude.",
    dynamics: Dynamics::FixedWing(FixedWing {
        mass: 1157.0,
        inertia: vec3(1800.0, 2600.0, 1100.0),
        wing_area: 16.2,
        mean_chord: 1.5,
        cl0: 0.25,
        cl_alpha: 4.8,
        alpha_stall: 0.26,
        cl_max: 1.5,
        cd0: 0.032,
        induced_k: 0.048,
        max_thrust: 3600.0,
        pitch_power: 0.030,
        roll_power: 0.011,
        yaw_power: 0.009,
        pitch_damp: 1700.0,
        roll_damp: 650.0,
        yaw_damp: 1300.0,
        pitch_stab: 0.30,
        yaw_stab: 0.55,
        dihedral: 0.04,
        flap_lift: 0.50,
        flap_drag: 0.060,
    }),
    gear_height: 1.4,
    max_ground_pitch: 0.20,
    rotate_speed: 30.0,
    landing_limit: 3.5,
    chase_back: 16.0,
    chase_up: 4.5,
    shadow_radius: 5.5,
    cockpit_offset: vec3(0.0, 1.15, -1.3),
    orbit_radius: 22.0,
    accent: Color::new(0.85, 0.27, 0.20, 1.0),
    cruise_kt: 122.0,
    ceiling_ft: 14000.0,
    spawn: vec2(0.0, 1200.0),
    spawn_heading: 0.0,
});

static BOEING: LazyLock<AircraftSpec> = LazyLock::new(|| AircraftSpec {
    kind: AircraftKind::Boeing,
    name: "Boeing 737-800",
    class: "Twin-engine narrowbody airliner",
    description: "Heavy, fast and sluggish to respond. Needs a long runway and a firm hand.",
    dynamics: Dynamics::FixedWing(FixedWing {
        mass: 65000.0,
        inertia: vec3(4.2e6, 5.6e6, 1.9e6),
        wing_area: 124.0,
        mean_chord: 4.2,
        cl0: 0.18,
        cl_alpha: 5.2,
        alpha_stall: 0.30,
        cl_max: 1.5,
        cd0: 0.024,
        induced_k: 0.04,
        max_thrust: 240000.0,
        pitch_power: 0.050,
        roll_power: 0.030,
        yaw_power: 0.020,
        pitch_damp: 3.6e6,
        roll_damp: 1.3e6,
        yaw_damp: 4.2e6,
        pitch_stab: 0.30,
        yaw_stab: 0.60,
        dihedral: 0.02,
        flap_lift: 0.65,
        flap_drag: 0.055,
    }),
    gear_height: 3.45,
    max_ground_pitch: 0.22,
    rotate_speed: 78.0,
    landing_limit: 2.8,
    chase_back: 95.0,
    chase_up: 24.0,
    shadow_radius: 17.0,
    cockpit_offset: vec3(0.0, 3.2, -16.0),
    orbit_radius: 90.0,
    accent: Color::new(0.20, 0.45, 0.80, 1.0),
    cruise_kt: 453.0,
    ceiling_ft: 41000.0,
    spawn: vec2(0.0, 1360.0),
    spawn_heading: 0.0,
});

static HELI: LazyLock<AircraftSpec> = LazyLock::new(|| AircraftSpec {
    kind: AircraftKind::Helicopter,
    name: "Bell 206 JetRanger",
    class: "Light utility helicopter",
    description: "Hovers, climbs vertically and turns on a dime. Collective is your throttle.",
    dynamics: Dynamics::Helicopter(Helicopter {
        mass: 1050.0,
        inertia: vec3(1400.0, 1700.0, 950.0),
        max_thrust: 1050.0 * G * 1.75,
        tilt_max: 0.20,
        cyclic_power: 1500.0,
        roll_power: 1400.0,
        yaw_power: 1200.0,
        ang_damp: vec3(1500.0, 1200.0, 1400.0),
        drag_area: 0.9,
        auto_level: 900.0,
    }),
    gear_height: 1.05,
    max_ground_pitch: 0.0,
    rotate_speed: 0.0,
    landing_limit: 4.0,
    chase_back: 18.0,
    chase_up: 5.0,
    shadow_radius: 4.5,
    cockpit_offset: vec3(0.0, 1.1, -1.4),
    orbit_radius: 24.0,
    accent: Color::new(0.90, 0.52, 0.15, 1.0),
    cruise_kt: 110.0,
    ceiling_ft: 15000.0,
    spawn: vec2(180.0, 260.0),
    spawn_heading: 0.0,
});

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_specs_are_sane() {
        for kind in AircraftKind::ALL {
            let s = kind.spec();
            assert_eq!(s.kind, kind);
            assert!(s.dynamics.mass() > 0.0);
            assert!(s.gear_height > 0.0);
            assert!(s.chase_back > 0.0);
            assert!(!s.name.is_empty());
        }
    }

    #[test]
    fn boeing_is_far_heavier_than_cessna() {
        assert!(AircraftKind::Boeing.spec().dynamics.mass() > 20.0 * AircraftKind::Cessna.spec().dynamics.mass());
    }

    #[test]
    fn boeing_stall_speed_is_higher() {
        let stall_speed = |kind: AircraftKind| -> f32 {
            match &kind.spec().dynamics {
                Dynamics::FixedWing(fw) => {
                    let cl = lift_coefficient(fw, fw.alpha_stall);
                    (2.0 * fw.weight() / (RHO0 * fw.wing_area * cl)).sqrt()
                }
                Dynamics::Helicopter(_) => 0.0,
            }
        };
        let cessna = stall_speed(AircraftKind::Cessna);
        let boeing = stall_speed(AircraftKind::Boeing);
        assert!(boeing > cessna * 1.8, "cessna {cessna} boeing {boeing}");
    }

    #[test]
    fn helicopter_hover_collective_is_reasonable() {
        match &AircraftKind::Helicopter.spec().dynamics {
            Dynamics::Helicopter(h) => {
                let c = h.hover_collective();
                assert!((0.45..0.75).contains(&c), "hover collective {c}");
            }
            _ => panic!("helicopter spec is not a helicopter"),
        }
    }

    #[test]
    fn runway_spawns_have_room() {
        // Boeing needs the long runway: its spawn must be well before the end.
        let b = AircraftKind::Boeing.spec();
        assert!(b.spawn.y > 1000.0);
    }
}
