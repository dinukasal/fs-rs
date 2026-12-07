//! Procedural low-poly aircraft models built from mesh primitives.
//!
//! Local aircraft frame: +X right, +Y up, -Z forward (nose).

use macroquad::prelude::*;

use crate::aircraft::AircraftKind;
use crate::mesh_util::{draw_mesh_at, MeshBuilder};
use crate::physics::Body;

pub struct AircraftModel {
    pub body: Mesh,
    pub propeller: Option<Mesh>,
    pub rotor: Option<Mesh>,
    pub tail_rotor: Option<Mesh>,
    pub prop_offset: Vec3,
    pub rotor_offset: Vec3,
    pub tail_rotor_offset: Vec3,
    pub lights: Vec<NavLight>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blink {
    Steady,
    Beacon,
    Strobe,
}

/// A small emissive light on the airframe.
pub struct NavLight {
    pub offset: Vec3,
    pub color: Color,
    pub blink: Blink,
    pub size: f32,
}

fn nav(offset: Vec3, color: Color, blink: Blink, size: f32) -> NavLight {
    NavLight {
        offset,
        color,
        blink,
        size,
    }
}

pub fn build(kind: AircraftKind) -> AircraftModel {
    match kind {
        AircraftKind::Cessna => build_cessna(),
        AircraftKind::Boeing => build_boeing(),
        AircraftKind::Helicopter => build_helicopter(),
    }
}

fn draw_part(mesh: &Option<Mesh>, transform: Mat4, spin: Mat4) {
    if let Some(m) = mesh {
        draw_mesh_at(m, transform * spin);
    }
}

pub fn draw(
    model: &AircraftModel,
    body: &Body,
    prop_angle: f32,
    rotor_angle: f32,
    hide_body: bool,
    time: f32,
) {
    let transform = Mat4::from_translation(body.pos) * Mat4::from_quat(body.orient);
    if !hide_body {
        draw_mesh_at(&model.body, transform);
    }
    // Navigation lights, anti-collision beacon and strobes.
    for light in &model.lights {
        let on = match light.blink {
            Blink::Steady => true,
            Blink::Beacon => {
                let phase = (time * 1.1).fract();
                phase < 0.08 || (0.16..0.24).contains(&phase)
            }
            Blink::Strobe => (time * 1.3).fract() < 0.035,
        };
        if on {
            let pos = body.pos + body.orient * light.offset;
            draw_sphere(pos, light.size, None, light.color);
        }
    }
    draw_part(
        &model.propeller,
        transform,
        Mat4::from_translation(model.prop_offset) * Mat4::from_rotation_z(prop_angle),
    );
    draw_part(
        &model.rotor,
        transform,
        Mat4::from_translation(model.rotor_offset) * Mat4::from_rotation_y(rotor_angle),
    );
    draw_part(
        &model.tail_rotor,
        transform,
        Mat4::from_translation(model.tail_rotor_offset)
            * Mat4::from_rotation_x(rotor_angle * 2.3),
    );
}

const WHITE: Color = Color::new(0.93, 0.93, 0.90, 1.0);
const CESSNA_RED: Color = Color::new(0.72, 0.13, 0.10, 1.0);
const GLASS: Color = Color::new(0.10, 0.15, 0.20, 1.0);
const DARK: Color = Color::new(0.10, 0.10, 0.11, 1.0);
const TIRE: Color = Color::new(0.05, 0.05, 0.06, 1.0);
const METAL: Color = Color::new(0.55, 0.57, 0.60, 1.0);
const BOEING_BLUE: Color = Color::new(0.10, 0.28, 0.55, 1.0);
const BOEING_GRAY: Color = Color::new(0.72, 0.74, 0.77, 1.0);
const HELI_RED: Color = Color::new(0.76, 0.13, 0.10, 1.0);

fn build_cessna() -> AircraftModel {
    let mut b = MeshBuilder::new();

    // fuselage
    b.add_cylinder(vec3(0.0, 0.10, 1.6), vec3(0.0, 0.10, -2.2), 0.45, 0.62, 8, WHITE);
    b.add_cylinder(vec3(0.0, 0.15, 3.9), vec3(0.0, 0.10, 1.5), 0.10, 0.45, 8, WHITE);
    b.add_cylinder(vec3(0.0, 0.02, -3.5), vec3(0.0, 0.05, -2.15), 0.46, 0.62, 8, WHITE);
    // windows
    b.add_box(vec3(0.0, 0.52, -1.85), vec3(0.92, 0.36, 0.55), GLASS);
    b.add_box(vec3(0.51, 0.34, -0.65), vec3(0.06, 0.34, 1.35), GLASS);
    b.add_box(vec3(-0.51, 0.34, -0.65), vec3(0.06, 0.34, 1.35), GLASS);
    // red stripe
    b.add_box(vec3(0.0, 0.0, -0.45), vec3(1.21, 0.13, 3.1), CESSNA_RED);

    // high wing
    b.add_wing(
        vec3(0.05, 0.72, -0.15),
        vec3(5.45, 0.95, 0.20),
        1.5,
        1.05,
        0.16,
        WHITE,
    );
    b.add_wing(
        vec3(-0.05, 0.72, -0.15),
        vec3(-5.45, 0.95, 0.20),
        1.5,
        1.05,
        0.16,
        WHITE,
    );
    // wing struts
    b.add_cylinder(vec3(0.6, -0.35, 0.1), vec3(2.5, 0.7, 0.1), 0.035, 0.035, 4, METAL);
    b.add_cylinder(vec3(-0.6, -0.35, 0.1), vec3(-2.5, 0.7, 0.1), 0.035, 0.035, 4, METAL);

    // tail
    b.add_box(vec3(0.0, 0.85, 3.35), vec3(0.09, 1.05, 1.05), WHITE);
    b.add_box(vec3(0.0, 1.33, 3.5), vec3(0.10, 0.22, 0.75), CESSNA_RED);
    b.add_wing(vec3(0.03, 0.3, 3.15), vec3(1.7, 0.35, 3.5), 0.75, 0.5, 0.07, WHITE);
    b.add_wing(vec3(-0.03, 0.3, 3.15), vec3(-1.7, 0.35, 3.5), 0.75, 0.5, 0.07, WHITE);

    // landing gear
    b.add_cylinder(vec3(0.0, -0.35, -2.7), vec3(0.0, -1.15, -2.6), 0.04, 0.04, 4, METAL);
    b.add_cylinder(vec3(-0.12, -1.2, -2.6), vec3(0.12, -1.2, -2.6), 0.22, 0.22, 8, TIRE);
    for sx in [-1.0f32, 1.0] {
        b.add_cylinder(
            vec3(0.5 * sx, -0.3, 0.4),
            vec3(1.1 * sx, -1.05, 0.55),
            0.05,
            0.05,
            4,
            METAL,
        );
        b.add_cylinder(
            vec3(1.02 * sx, -1.1, 0.55),
            vec3(1.28 * sx, -1.1, 0.55),
            0.28,
            0.28,
            8,
            TIRE,
        );
    }

    // spinning propeller
    let mut p = MeshBuilder::new();
    p.add_box(vec3(0.0, 0.9, 0.0), vec3(0.09, 1.5, 0.05), DARK);
    p.add_box(vec3(0.0, -0.9, 0.0), vec3(0.09, 1.5, 0.05), DARK);
    p.add_cylinder(vec3(0.0, 0.0, 0.05), vec3(0.0, 0.0, -0.28), 0.16, 0.02, 6, METAL);

    AircraftModel {
        body: b.build(),
        propeller: Some(p.build()),
        rotor: None,
        tail_rotor: None,
        prop_offset: vec3(0.0, 0.05, -3.55),
        rotor_offset: Vec3::ZERO,
        tail_rotor_offset: Vec3::ZERO,
        lights: vec![
            nav(vec3(-5.45, 0.95, 0.2), Color::new(1.0, 0.12, 0.08, 1.0), Blink::Steady, 0.16),
            nav(vec3(5.45, 0.95, 0.2), Color::new(0.10, 1.0, 0.22, 1.0), Blink::Steady, 0.16),
            nav(vec3(0.0, 0.9, 3.95), Color::new(0.95, 0.95, 0.90, 1.0), Blink::Steady, 0.14),
            nav(vec3(0.0, 1.48, 3.3), Color::new(1.0, 0.10, 0.05, 1.0), Blink::Beacon, 0.15),
            nav(vec3(0.0, -0.12, -3.5), Color::new(1.0, 0.95, 0.72, 1.0), Blink::Steady, 0.13),
        ],
    }
}

fn build_boeing() -> AircraftModel {
    let mut b = MeshBuilder::new();

    // fuselage
    b.add_cylinder(vec3(0.0, 0.0, 16.0), vec3(0.0, 0.0, -15.0), 1.9, 1.9, 12, WHITE);
    b.add_cylinder(vec3(0.0, 0.1, -18.4), vec3(0.0, 0.0, -15.0), 0.45, 1.9, 12, WHITE);
    b.add_cylinder(vec3(0.0, 0.5, 21.0), vec3(0.0, 0.0, 16.0), 0.35, 1.9, 12, WHITE);

    // cockpit + cabin windows
    b.add_box(vec3(0.0, 0.85, -17.0), vec3(1.7, 0.45, 1.0), GLASS);
    for i in 0..20 {
        let z = -12.5 + i as f32 * 1.35;
        b.add_box(vec3(1.86, 0.55, z), vec3(0.06, 0.28, 0.55), GLASS);
        b.add_box(vec3(-1.86, 0.55, z), vec3(0.06, 0.28, 0.55), GLASS);
    }

    // livery stripes
    b.add_box(vec3(0.0, -0.75, 0.0), vec3(3.84, 0.5, 33.0), BOEING_BLUE);
    b.add_box(vec3(0.0, -1.35, 0.0), vec3(3.80, 0.18, 33.0), CESSNA_RED);

    // wings
    b.add_wing(vec3(1.4, -0.7, 0.2), vec3(17.6, 0.8, 6.2), 6.8, 1.6, 0.55, BOEING_GRAY);
    b.add_wing(
        vec3(-1.4, -0.7, 0.2),
        vec3(-17.6, 0.8, 6.2),
        6.8,
        1.6,
        0.55,
        BOEING_GRAY,
    );

    // engines
    for sx in [-1.0f32, 1.0] {
        let x = 6.3 * sx;
        b.add_cylinder(vec3(x, -2.1, 0.4), vec3(x, -2.1, -4.8), 0.85, 0.95, 8, WHITE);
        b.add_cylinder(vec3(x, -2.1, -4.75), vec3(x, -2.1, -4.85), 0.72, 0.72, 8, DARK);
        b.add_box(vec3(x, -1.2, -1.3), vec3(0.5, 1.4, 3.0), BOEING_GRAY);
    }

    // tail surfaces
    b.add_wing(vec3(0.2, 0.5, 17.2), vec3(6.3, 0.8, 20.2), 2.6, 1.1, 0.25, BOEING_GRAY);
    b.add_wing(
        vec3(-0.2, 0.5, 17.2),
        vec3(-6.3, 0.8, 20.2),
        2.6,
        1.1,
        0.25,
        BOEING_GRAY,
    );
    // vertical fin
    let fin = [
        vec3(-0.22, 0.6, 16.2),
        vec3(-0.22, 0.6, 21.0),
        vec3(-0.22, 6.4, 20.6),
        vec3(-0.22, 6.4, 19.2),
        vec3(0.22, 0.6, 16.2),
        vec3(0.22, 0.6, 21.0),
        vec3(0.22, 6.4, 20.6),
        vec3(0.22, 6.4, 19.2),
    ];
    b.add_hex(fin, BOEING_BLUE);

    // landing gear
    b.add_cylinder(vec3(0.0, -1.9, -14.6), vec3(0.0, -2.9, -14.4), 0.12, 0.10, 6, METAL);
    b.add_cylinder(vec3(-0.55, -3.0, -14.4), vec3(0.55, -3.0, -14.4), 0.48, 0.48, 10, TIRE);
    for sx in [-1.0f32, 1.0] {
        b.add_cylinder(
            vec3(2.2 * sx, -1.3, 1.8),
            vec3(2.8 * sx, -2.7, 1.8),
            0.13,
            0.11,
            6,
            METAL,
        );
        b.add_cylinder(
            vec3(2.55 * sx, -2.85, 1.8),
            vec3(3.05 * sx, -2.85, 1.8),
            0.52,
            0.52,
            10,
            TIRE,
        );
    }

    AircraftModel {
        body: b.build(),
        propeller: None,
        rotor: None,
        tail_rotor: None,
        prop_offset: Vec3::ZERO,
        rotor_offset: Vec3::ZERO,
        tail_rotor_offset: Vec3::ZERO,
        lights: vec![
            nav(vec3(-17.6, 0.8, 6.2), Color::new(1.0, 0.12, 0.08, 1.0), Blink::Steady, 0.42),
            nav(vec3(17.6, 0.8, 6.2), Color::new(0.10, 1.0, 0.22, 1.0), Blink::Steady, 0.42),
            nav(vec3(0.0, 6.35, 20.9), Color::new(0.95, 0.95, 0.90, 1.0), Blink::Steady, 0.35),
            nav(vec3(0.0, 6.6, 19.6), Color::new(1.0, 0.10, 0.05, 1.0), Blink::Beacon, 0.38),
            nav(vec3(-17.6, 0.9, 6.5), Color::new(0.95, 0.95, 1.0, 1.0), Blink::Strobe, 0.34),
            nav(vec3(17.6, 0.9, 6.5), Color::new(0.95, 0.95, 1.0, 1.0), Blink::Strobe, 0.34),
            nav(vec3(0.0, -1.2, -18.5), Color::new(1.0, 0.95, 0.72, 1.0), Blink::Steady, 0.30),
        ],
    }
}

fn build_helicopter() -> AircraftModel {
    let mut b = MeshBuilder::new();

    // cabin
    let cabin = [
        vec3(-0.65, -0.45, -1.9),
        vec3(0.65, -0.45, -1.9),
        vec3(0.65, -0.45, 1.2),
        vec3(-0.65, -0.45, 1.2),
        vec3(-0.55, 0.75, -1.5),
        vec3(0.55, 0.75, -1.5),
        vec3(0.55, 0.75, 1.2),
        vec3(-0.55, 0.75, 1.2),
    ];
    b.add_hex(cabin, WHITE);
    // red belly stripe
    b.add_box(vec3(0.0, -0.30, -0.35), vec3(1.32, 0.22, 3.1), HELI_RED);
    // windshield + side windows
    b.add_box(vec3(0.0, 0.30, -1.92), vec3(1.0, 0.65, 0.10), GLASS);
    b.add_box(vec3(0.66, 0.25, -0.55), vec3(0.05, 0.38, 1.2), GLASS);
    b.add_box(vec3(-0.66, 0.25, -0.55), vec3(0.05, 0.38, 1.2), GLASS);

    // engine cowling + tail boom
    b.add_cylinder(vec3(0.0, 0.35, 1.3), vec3(0.0, 0.35, 2.4), 0.55, 0.35, 8, HELI_RED);
    b.add_cylinder(vec3(0.0, 0.55, 5.0), vec3(0.0, 0.45, 2.2), 0.09, 0.30, 6, WHITE);

    // tail fin + stabilizer
    let fin = [
        vec3(-0.03, 0.55, 4.5),
        vec3(-0.03, 0.55, 5.3),
        vec3(-0.03, 1.35, 5.15),
        vec3(-0.03, 1.35, 4.9),
        vec3(0.03, 0.55, 4.5),
        vec3(0.03, 0.55, 5.3),
        vec3(0.03, 1.35, 5.15),
        vec3(0.03, 1.35, 4.9),
    ];
    b.add_hex(fin, HELI_RED);
    b.add_box(vec3(0.0, 0.55, 4.65), vec3(1.1, 0.05, 0.35), WHITE);

    // rotor mast
    b.add_cylinder(vec3(0.0, 0.8, -0.2), vec3(0.0, 1.55, -0.2), 0.10, 0.08, 6, METAL);

    // skids
    for sx in [-1.0f32, 1.0] {
        b.add_cylinder(
            vec3(0.75 * sx, -0.95, -1.8),
            vec3(0.75 * sx, -0.95, 1.6),
            0.05,
            0.05,
            5,
            METAL,
        );
        b.add_cylinder(
            vec3(0.55 * sx, -0.45, -0.9),
            vec3(0.75 * sx, -0.95, -0.9),
            0.04,
            0.04,
            4,
            METAL,
        );
        b.add_cylinder(
            vec3(0.55 * sx, -0.45, 0.8),
            vec3(0.75 * sx, -0.95, 0.8),
            0.04,
            0.04,
            4,
            METAL,
        );
    }

    // main rotor (spins around Y)
    let mut r = MeshBuilder::new();
    r.add_box(vec3(0.0, 0.0, 0.0), vec3(10.0, 0.045, 0.30), DARK);
    r.add_box(vec3(0.0, 0.0, 0.0), vec3(0.30, 0.045, 10.0), DARK);
    r.add_cylinder(vec3(0.0, -0.06, 0.0), vec3(0.0, 0.10, 0.0), 0.22, 0.18, 6, METAL);

    // tail rotor (spins around X)
    let mut tr = MeshBuilder::new();
    tr.add_box(Vec3::ZERO, vec3(0.04, 1.35, 0.16), DARK);
    tr.add_box(Vec3::ZERO, vec3(0.04, 0.16, 1.35), DARK);

    AircraftModel {
        body: b.build(),
        propeller: None,
        rotor: Some(r.build()),
        tail_rotor: Some(tr.build()),
        prop_offset: Vec3::ZERO,
        rotor_offset: vec3(0.0, 1.6, -0.2),
        tail_rotor_offset: vec3(0.12, 0.9, 4.85),
        lights: vec![
            nav(vec3(-0.7, 0.35, -1.8), Color::new(1.0, 0.12, 0.08, 1.0), Blink::Steady, 0.13),
            nav(vec3(0.7, 0.35, -1.8), Color::new(0.10, 1.0, 0.22, 1.0), Blink::Steady, 0.13),
            nav(vec3(0.0, 1.4, 5.1), Color::new(0.95, 0.95, 0.90, 1.0), Blink::Steady, 0.12),
            nav(vec3(0.0, 1.7, -0.2), Color::new(1.0, 0.10, 0.05, 1.0), Blink::Beacon, 0.13),
        ],
    }
}
