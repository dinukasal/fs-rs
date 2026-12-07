//! Procedural world: island terrain, ocean, sky, runway and airport.

use macroquad::prelude::*;

use crate::mesh_util::{draw_mesh_at, shade_color, MeshBuilder};
use crate::noise::{fbm, hash1, ridged, smoothstep, value_noise};

pub const AIRPORT_ELEV: f32 = 12.0;
pub const RUNWAY_HALF_LEN: f32 = 1500.0;
pub const RUNWAY_HALF_WIDTH: f32 = 23.0;

const TERRAIN_SEGMENTS: usize = 200;
const TERRAIN_HALF: f32 = 8000.0;
pub const WATER_LEVEL: f32 = 0.3;

pub struct World {
    pub terrain: Mesh,
    pub ocean: Mesh,
    pub sky: Mesh,
    pub trees: Vec<Mesh>,
    pub buildings: Mesh,
    pub runway: Mesh,
    pub clouds: Vec<Mesh>,
    pub windsock: Mesh,
    pub shadow: Mesh,
    pub seed: u32,
}

fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    Color::new(
        a.r + (b.r - a.r) * t,
        a.g + (b.g - a.g) * t,
        a.b + (b.b - a.b) * t,
        a.a + (b.a - a.a) * t,
    )
}

impl World {
    pub fn new(seed: u32) -> Self {
        let terrain = Self::build_terrain(seed);
        let ocean = Self::build_ocean();
        let sky = Self::build_sky();
        let trees = Self::build_trees(seed);
        let buildings = Self::build_buildings();
        let runway = Self::build_runway();
        let clouds = Self::build_clouds(seed);
        let windsock = Self::build_windsock();
        let shadow = Self::build_shadow();
        Self {
            terrain,
            ocean,
            sky,
            trees,
            buildings,
            runway,
            clouds,
            windsock,
            shadow,
            seed,
        }
    }

    /// Analytic terrain height, identical to the rendered mesh.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        raw_height(x, z, self.seed)
    }

    pub fn is_on_runway(&self, x: f32, z: f32) -> bool {
        x.abs() <= RUNWAY_HALF_WIDTH + 4.0 && z.abs() <= RUNWAY_HALF_LEN
    }

    pub fn ground_y(&self, x: f32, z: f32) -> f32 {
        if self.is_on_runway(x, z) {
            AIRPORT_ELEV
        } else {
            self.height_at(x, z)
        }
    }

    /// True where terrain lies below the ocean surface.
    pub fn is_water(&self, x: f32, z: f32) -> bool {
        self.height_at(x, z) < WATER_LEVEL
    }

    /// Terrain steepness (0 = flat, 1 = vertical) at a point.
    pub fn slope_at(&self, x: f32, z: f32) -> f32 {
        let d = 25.0;
        let hx = self.height_at(x + d, z) - self.height_at(x - d, z);
        let hz = self.height_at(x, z + d) - self.height_at(x, z - d);
        let n = vec3(-hx, 2.0 * d, -hz).normalize();
        1.0 - n.y
    }

    pub fn draw(&self, camera_pos: Vec3, wind: Vec3) {
        draw_mesh_at(&self.sky, Mat4::from_translation(camera_pos));
        // sun disc with a soft halo
        let sun_pos = camera_pos + crate::mesh_util::SUN_DIR.normalize() * 9000.0;
        draw_sphere(sun_pos, 170.0, None, Color::new(1.0, 0.97, 0.82, 1.0));
        draw_sphere(sun_pos, 430.0, None, Color::new(1.0, 0.96, 0.84, 0.13));
        draw_sphere(sun_pos, 950.0, None, Color::new(1.0, 0.93, 0.76, 0.05));
        draw_mesh(&self.ocean);
        draw_mesh(&self.terrain);
        for m in &self.trees {
            draw_mesh(m);
        }
        draw_mesh(&self.buildings);
        draw_mesh(&self.runway);
        self.draw_windsock(wind);
        for m in &self.clouds {
            draw_mesh(m);
        }
    }

    fn draw_windsock(&self, wind: Vec3) {
        let base = vec3(60.0, AIRPORT_ELEV + 6.0, 300.0);
        let speed = vec2(wind.x, wind.z).length();
        let yaw = if speed > 0.2 {
            (-wind.x).atan2(-wind.z)
        } else {
            0.0
        };
        let droop = if speed > 0.2 {
            (1.0 - (speed / 10.0).min(1.0)) * 1.1
        } else {
            1.45
        };
        let m = Mat4::from_translation(base)
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_rotation_x(-droop);
        draw_mesh_at(&self.windsock, m);
    }

    fn build_terrain(seed: u32) -> Mesh {
        let n = TERRAIN_SEGMENTS;
        let step = 2.0 * TERRAIN_HALF / n as f32;
        let mut vertices = Vec::with_capacity((n + 1) * (n + 1));
        let mut indices = Vec::with_capacity(n * n * 6);
        for j in 0..=n {
            for i in 0..=n {
                let x = -TERRAIN_HALF + i as f32 * step;
                let z = -TERRAIN_HALF + j as f32 * step;
                let h = raw_height(x, z, seed);
                let d = 30.0;
                let hx = raw_height(x + d, z, seed) - raw_height(x - d, z, seed);
                let hz = raw_height(x, z + d, seed) - raw_height(x, z - d, seed);
                let normal = vec3(-hx, 2.0 * d, -hz).normalize();
                let slope = 1.0 - normal.y;
                let color = terrain_color(x, z, h, slope, seed);
                vertices.push(Vertex::new2(
                    vec3(x, h, z),
                    vec2(0.0, 0.0),
                    shade_color(color, normal),
                ));
            }
        }
        for j in 0..n {
            for i in 0..n {
                let a = (j * (n + 1) + i) as u16;
                let b = a + 1;
                let c = a + (n + 1) as u16;
                let d = c + 1;
                indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        Mesh {
            vertices,
            indices,
            texture: None,
        }
    }

    fn build_ocean() -> Mesh {
        let mut b = MeshBuilder::new();
        let s = 30000.0;
        let y = WATER_LEVEL;
        let n = 48;
        let step = 2.0 * s / n as f32;
        let shallow = Color::new(0.20, 0.46, 0.50, 1.0);
        let mid = Color::new(0.13, 0.32, 0.43, 1.0);
        let deep = Color::new(0.07, 0.18, 0.30, 1.0);
        let color_at = |x: f32, z: f32| {
            let r = (x * x + z * z).sqrt();
            let mut c = lerp_color(shallow, mid, smoothstep(6500.0, 9500.0, r));
            c = lerp_color(c, deep, smoothstep(9500.0, 16000.0, r));
            // subtle ripples so the flat plane does not band
            let ripple = value_noise(x * 0.004, z * 0.004, 3) * 0.5 + 0.5;
            let v = 0.94 + ripple * 0.12;
            Color::new(c.r * v, c.g * v, c.b * v, 1.0)
        };
        for j in 0..n {
            for i in 0..n {
                let x0 = -s + i as f32 * step;
                let z0 = -s + j as f32 * step;
                let (x1, z1) = (x0 + step, z0 + step);
                let p = |x: f32, z: f32| vec3(x, y, z);
                let c00 = color_at(x0, z0);
                let c10 = color_at(x1, z0);
                let c11 = color_at(x1, z1);
                let c01 = color_at(x0, z1);
                b.tri_raw_gradient(p(x0, z0), p(x1, z0), p(x1, z1), c00, c10, c11);
                b.tri_raw_gradient(p(x0, z0), p(x1, z1), p(x0, z1), c00, c11, c01);
            }
        }
        b.build()
    }

    fn build_sky() -> Mesh {
        let mut b = MeshBuilder::new();
        let radius = 14000.0f32;
        let segs = 24;
        let rings = 6;
        let horizon = Color::new(0.72, 0.83, 0.93, 1.0);
        let zenith = Color::new(0.18, 0.40, 0.76, 1.0);
        let color_at = |a: f32| {
            let t = (a / std::f32::consts::FRAC_PI_2).clamp(0.0, 1.0);
            lerp_color(horizon, zenith, t.powf(0.65))
        };
        let point = |u: f32, a: f32| {
            vec3(
                radius * a.cos() * u.cos(),
                radius * a.sin(),
                radius * a.cos() * u.sin(),
            )
        };
        for ring in 0..rings {
            let a0 = ring as f32 / rings as f32 * std::f32::consts::FRAC_PI_2;
            let a1 = (ring + 1) as f32 / rings as f32 * std::f32::consts::FRAC_PI_2;
            let c0 = color_at(a0);
            let c1 = color_at(a1);
            for s in 0..segs {
                let u0 = s as f32 / segs as f32 * std::f32::consts::TAU;
                let u1 = (s + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                b.tri_raw_gradient(point(u0, a0), point(u1, a0), point(u1, a1), c0, c0, c1);
                b.tri_raw_gradient(point(u0, a0), point(u1, a1), point(u0, a1), c0, c1, c1);
            }
        }
        b.build()
    }

    fn build_trees(seed: u32) -> Vec<Mesh> {
        let mut out = Vec::new();
        let mut b = MeshBuilder::new();
        let world = |x: f32, z: f32| raw_height(x, z, seed);
        for k in 0..900u32 {
            let x = (hash1(k * 3 + 1, seed) - 0.5) * 13000.0;
            let z = (hash1(k * 3 + 2, seed) - 0.5) * 13000.0;
            let h = world(x, z);
            if !(2.0..=280.0).contains(&h) {
                continue;
            }
            let r = (x * x + z * z).sqrt();
            if r < 420.0 {
                continue;
            }
            let d = 25.0;
            let hx = world(x + d, z) - world(x - d, z);
            let hz = world(x, z + d) - world(x, z - d);
            let slope = 1.0 - vec3(-hx, 2.0 * d, -hz).normalize().y;
            if slope > 0.4 {
                continue;
            }
            let s = 0.8 + hash1(k * 3 + 3, seed) * 1.4;
            b.add_cylinder(
                vec3(x, h, z),
                vec3(x, h + 2.0 * s, z),
                0.28 * s,
                0.20 * s,
                4,
                Color::new(0.35, 0.24, 0.14, 1.0),
            );
            b.add_cone(
                vec3(x, h + 1.4 * s, z),
                vec3(x, h + 6.5 * s, z),
                1.9 * s,
                6,
                Color::new(0.12, 0.31, 0.14, 1.0),
            );
            b.add_cone(
                vec3(x, h + 4.2 * s, z),
                vec3(x, h + 8.2 * s, z),
                1.3 * s,
                6,
                Color::new(0.17, 0.38, 0.16, 1.0),
            );
            if b.is_full() {
                out.push(b.build());
                b = MeshBuilder::new();
            }
        }
        if b.vertex_count() > 0 {
            out.push(b.build());
        }
        out
    }

    fn build_buildings() -> Mesh {
        let mut b = MeshBuilder::new();
        let g = AIRPORT_ELEV;
        let wall = Color::new(0.62, 0.63, 0.65, 1.0);
        let roof = Color::new(0.30, 0.33, 0.37, 1.0);
        let glass = Color::new(0.12, 0.18, 0.24, 1.0);
        // hangar
        b.add_box(vec3(150.0, g + 6.0, -120.0), vec3(40.0, 12.0, 32.0), wall);
        b.add_box(vec3(150.0, g + 12.4, -120.0), vec3(42.0, 0.8, 34.0), roof);
        b.add_box(vec3(150.0, g + 5.0, -136.1), vec3(24.0, 9.0, 0.2), roof);
        // terminal
        b.add_box(vec3(170.0, g + 4.0, 40.0), vec3(46.0, 8.0, 24.0), wall);
        b.add_box(vec3(170.0, g + 8.4, 40.0), vec3(48.0, 0.8, 26.0), roof);
        b.add_box(vec3(170.0, g + 5.0, 27.8), vec3(40.0, 2.2, 0.2), glass);
        // control tower
        b.add_cylinder(
            vec3(110.0, g, -20.0),
            vec3(110.0, g + 22.0, -20.0),
            2.4,
            2.0,
            8,
            wall,
        );
        b.add_box(vec3(110.0, g + 23.5, -20.0), vec3(8.0, 4.0, 8.0), glass);
        b.add_box(vec3(110.0, g + 25.8, -20.0), vec3(8.8, 0.5, 8.8), roof);
        // fuel tanks
        for z in [150.0f32, 168.0] {
            b.add_cylinder(
                vec3(235.0, g, z),
                vec3(235.0, g + 7.0, z),
                5.0,
                4.4,
                10,
                Color::new(0.80, 0.80, 0.78, 1.0),
            );
        }
        // small shed
        b.add_box(vec3(90.0, g + 2.0, 150.0), vec3(8.0, 4.0, 6.0), wall);
        b.add_box(vec3(90.0, g + 4.2, 150.0), vec3(9.0, 0.4, 7.0), roof);
        // windsock mast
        b.add_cylinder(
            vec3(60.0, g, 300.0),
            vec3(60.0, g + 6.0, 300.0),
            0.09,
            0.06,
            6,
            Color::new(0.55, 0.57, 0.60, 1.0),
        );
        b.build()
    }

    fn build_windsock() -> Mesh {
        let mut b = MeshBuilder::new();
        let orange = Color::new(0.95, 0.42, 0.10, 1.0);
        let white = Color::new(0.94, 0.94, 0.90, 1.0);
        let mut z = 0.0;
        let mut r = 0.55;
        for (i, color) in [orange, white, orange, white].into_iter().enumerate() {
            let z1 = z - 1.0;
            let r1 = 0.55 - (i as f32 + 1.0) * 0.08;
            b.add_cylinder(vec3(0.0, 0.0, z), vec3(0.0, 0.0, z1), r, r1, 8, color);
            z = z1;
            r = r1;
        }
        b.build()
    }

    fn build_shadow() -> Mesh {
        let mut b = MeshBuilder::new();
        let center = Color::new(0.0, 0.0, 0.0, 0.32);
        let mid = Color::new(0.0, 0.0, 0.0, 0.13);
        let edge = Color::new(0.0, 0.0, 0.0, 0.0);
        let segs = 28;
        let p = |i: usize, r: f32| {
            let a = i as f32 / segs as f32 * std::f32::consts::TAU;
            vec3(a.cos() * r, 0.0, a.sin() * r)
        };
        for i in 0..segs {
            let j = (i + 1) % segs;
            b.tri_raw_gradient(Vec3::ZERO, p(i, 0.55), p(j, 0.55), center, mid, mid);
            b.tri_raw_gradient(p(i, 0.55), p(i, 1.0), p(j, 1.0), mid, edge, edge);
            b.tri_raw_gradient(p(i, 0.55), p(j, 1.0), p(j, 0.55), mid, edge, mid);
        }
        b.build()
    }

    fn build_runway() -> Mesh {
        let mut b = MeshBuilder::new();
        let y = AIRPORT_ELEV + 0.08;
        let asphalt = Color::new(0.20, 0.20, 0.22, 1.0);
        let shoulder = Color::new(0.34, 0.34, 0.35, 1.0);
        let mark = Color::new(0.92, 0.92, 0.88, 1.0);
        let concrete = Color::new(0.42, 0.42, 0.43, 1.0);

        // shoulder
        b.quad(
            vec3(-30.0, y - 0.04, -RUNWAY_HALF_LEN),
            vec3(30.0, y - 0.04, -RUNWAY_HALF_LEN),
            vec3(30.0, y - 0.04, RUNWAY_HALF_LEN),
            vec3(-30.0, y - 0.04, RUNWAY_HALF_LEN),
            shoulder,
        );
        // asphalt
        b.quad(
            vec3(-RUNWAY_HALF_WIDTH, y, -RUNWAY_HALF_LEN),
            vec3(RUNWAY_HALF_WIDTH, y, -RUNWAY_HALF_LEN),
            vec3(RUNWAY_HALF_WIDTH, y, RUNWAY_HALF_LEN),
            vec3(-RUNWAY_HALF_WIDTH, y, RUNWAY_HALF_LEN),
            asphalt,
        );
        // edge lines
        for sx in [-1.0f32, 1.0] {
            let x = sx * (RUNWAY_HALF_WIDTH - 1.6);
            b.quad(
                vec3(x - 0.5, y + 0.05, -RUNWAY_HALF_LEN + 20.0),
                vec3(x + 0.5, y + 0.05, -RUNWAY_HALF_LEN + 20.0),
                vec3(x + 0.5, y + 0.05, RUNWAY_HALF_LEN - 20.0),
                vec3(x - 0.5, y + 0.05, RUNWAY_HALF_LEN - 20.0),
                mark,
            );
        }
        // edge lights
        let light = Color::new(1.0, 0.93, 0.62, 1.0);
        let mut lz = -RUNWAY_HALF_LEN + 50.0;
        while lz < RUNWAY_HALF_LEN - 50.0 {
            for sx in [-1.0f32, 1.0] {
                b.add_box(
                    vec3(sx * (RUNWAY_HALF_WIDTH + 2.0), y + 0.3, lz),
                    vec3(0.45, 0.6, 1.0),
                    light,
                );
            }
            lz += 100.0;
        }
        // threshold lights
        let threshold = Color::new(0.25, 1.0, 0.35, 1.0);
        for end in [-1.0f32, 1.0] {
            for i in -9..=9 {
                b.add_box(
                    vec3(i as f32 * 2.4, y + 0.3, end * (RUNWAY_HALF_LEN + 1.5)),
                    vec3(0.5, 0.6, 0.5),
                    threshold,
                );
            }
        }
        // centerline dashes
        let mut z = -RUNWAY_HALF_LEN + 60.0;
        while z < RUNWAY_HALF_LEN - 60.0 {
            b.quad(
                vec3(-0.6, y + 0.05, z),
                vec3(0.6, y + 0.05, z),
                vec3(0.6, y + 0.05, z + 30.0),
                vec3(-0.6, y + 0.05, z + 30.0),
                mark,
            );
            z += 60.0;
        }
        for end in [-1.0f32, 1.0] {
            // threshold piano keys
            let (z0, z1) = (
                (end * (RUNWAY_HALF_LEN - 30.0)).min(end * (RUNWAY_HALF_LEN - 6.0)),
                (end * (RUNWAY_HALF_LEN - 30.0)).max(end * (RUNWAY_HALF_LEN - 6.0)),
            );
            for i in 0..8 {
                let x0 = -20.0 + i as f32 * 5.2;
                b.quad(
                    vec3(x0, y + 0.05, z0),
                    vec3(x0 + 3.0, y + 0.05, z0),
                    vec3(x0 + 3.0, y + 0.05, z1),
                    vec3(x0, y + 0.05, z1),
                    mark,
                );
            }
            // aiming point blocks
            let (za, zb) = (
                (end * (RUNWAY_HALF_LEN - 330.0)).min(end * (RUNWAY_HALF_LEN - 270.0)),
                (end * (RUNWAY_HALF_LEN - 330.0)).max(end * (RUNWAY_HALF_LEN - 270.0)),
            );
            for sx in [-1.0f32, 1.0] {
                let x = sx * 11.0;
                b.quad(
                    vec3(x - 2.5, y + 0.05, za),
                    vec3(x + 2.5, y + 0.05, za),
                    vec3(x + 2.5, y + 0.05, zb),
                    vec3(x - 2.5, y + 0.05, zb),
                    mark,
                );
            }
            // touchdown zone bars
            for k in 1..=3 {
                let zc = end * (RUNWAY_HALF_LEN - 150.0 - k as f32 * 150.0);
                for sx in [-1.0f32, 1.0] {
                    let x = sx * 14.0;
                    b.quad(
                        vec3(x - 3.0, y + 0.05, zc - 12.0),
                        vec3(x + 3.0, y + 0.05, zc - 12.0),
                        vec3(x + 3.0, y + 0.05, zc + 12.0),
                        vec3(x - 3.0, y + 0.05, zc + 12.0),
                        mark,
                    );
                }
            }
        }
        // apron
        b.quad(
            vec3(60.0, y - 0.05, -60.0),
            vec3(330.0, y - 0.05, -60.0),
            vec3(330.0, y - 0.05, 260.0),
            vec3(60.0, y - 0.05, 260.0),
            concrete,
        );
        // taxiway connecting runway to apron
        b.quad(
            vec3(RUNWAY_HALF_WIDTH, y - 0.05, 980.0),
            vec3(70.0, y - 0.05, 980.0),
            vec3(70.0, y - 0.05, 1010.0),
            vec3(RUNWAY_HALF_WIDTH, y - 0.05, 1010.0),
            shoulder,
        );
        b.quad(
            vec3(60.0, y - 0.05, 900.0),
            vec3(90.0, y - 0.05, 900.0),
            vec3(90.0, y - 0.05, 1010.0),
            vec3(60.0, y - 0.05, 1010.0),
            shoulder,
        );
        // helipad
        let (hx, hz, hr) = (180.0f32, 260.0f32, 12.0f32);
        let hy = y + 0.02;
        for i in 0..16 {
            let a0 = i as f32 / 16.0 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / 16.0 * std::f32::consts::TAU;
            b.tri(
                vec3(hx, hy, hz),
                vec3(hx + hr * a0.cos(), hy, hz + hr * a0.sin()),
                vec3(hx + hr * a1.cos(), hy, hz + hr * a1.sin()),
                Color::new(0.16, 0.16, 0.17, 1.0),
            );
        }
        // "H" marking
        for sx in [-1.0f32, 1.0] {
            b.quad(
                vec3(hx + sx * 3.0 - 0.6, hy + 0.01, hz - 4.0),
                vec3(hx + sx * 3.0 + 0.6, hy + 0.01, hz - 4.0),
                vec3(hx + sx * 3.0 + 0.6, hy + 0.01, hz + 4.0),
                vec3(hx + sx * 3.0 - 0.6, hy + 0.01, hz + 4.0),
                mark,
            );
        }
        b.quad(
            vec3(hx - 3.0, hy + 0.01, hz - 0.6),
            vec3(hx + 3.0, hy + 0.01, hz - 0.6),
            vec3(hx + 3.0, hy + 0.01, hz + 0.6),
            vec3(hx - 3.0, hy + 0.01, hz + 0.6),
            mark,
        );
        b.build()
    }

    fn build_clouds(seed: u32) -> Vec<Mesh> {
        let mut out = Vec::new();
        let mut b = MeshBuilder::new();
        let cloud_color = Color::new(0.95, 0.96, 0.98, 1.0);
        for k in 0..16u32 {
            let x = (hash1(k * 5 + 1, seed) - 0.5) * 10000.0;
            let z = (hash1(k * 5 + 2, seed) - 0.5) * 10000.0 - 800.0;
            let y = 900.0 + hash1(k * 5 + 3, seed) * 550.0;
            let s = 70.0 + hash1(k * 5 + 4, seed) * 90.0;
            for puff in 0..4u32 {
                let ox = (hash1(k * 17 + puff, seed) - 0.5) * s * 1.8;
                let oz = (hash1(k * 17 + puff + 31, seed) - 0.5) * s * 1.3;
                let oy = (hash1(k * 17 + puff + 61, seed) - 0.5) * s * 0.3;
                let r = s * (0.45 + hash1(k * 17 + puff + 7, seed) * 0.4);
                b.add_ellipsoid(
                    vec3(x + ox, y + oy, z + oz),
                    vec3(r * 1.4, r * 0.55, r),
                    8,
                    5,
                    cloud_color,
                );
            }
            if b.is_full() {
                out.push(b.build());
                b = MeshBuilder::new();
            }
        }
        if b.vertex_count() > 0 {
            out.push(b.build());
        }
        out
    }
}

pub fn raw_height(x: f32, z: f32, seed: u32) -> f32 {
    let hills = fbm(x * 0.0016, z * 0.0016, 4, seed) * 55.0;
    let r = (x * x + z * z).sqrt();
    let ridge = ridged(x * 0.0008 + 11.3, z * 0.0008 - 7.9, 4, seed.wrapping_add(101));
    let mountain = smoothstep(2200.0, 7800.0, r) * ridge * 460.0;
    let mut h = hills + mountain - 14.0;
    // island falloff into the ocean
    let island = 1.0 - smoothstep(5600.0, 7900.0, r);
    h = h * island - 14.0 * (1.0 - island);
    // airport plateau
    let airport = 1.0 - smoothstep(1700.0, 2600.0, r);
    h * (1.0 - airport) + AIRPORT_ELEV * airport
}

fn terrain_color(x: f32, z: f32, h: f32, slope: f32, seed: u32) -> Color {
    let sand = Color::new(0.78, 0.72, 0.52, 1.0);
    let grass_low = Color::new(0.16, 0.34, 0.14, 1.0);
    let grass_high = Color::new(0.33, 0.50, 0.22, 1.0);
    let rock = Color::new(0.46, 0.43, 0.39, 1.0);
    let snow = Color::new(0.93, 0.94, 0.96, 1.0);

    if h > 320.0 {
        return snow;
    }
    let t = value_noise(x * 0.004, z * 0.004, seed.wrapping_add(7)) * 0.5 + 0.5;
    let mut c = lerp_color(grass_low, grass_high, t);
    if h < 8.0 {
        c = lerp_color(sand, c, smoothstep(2.0, 8.0, h));
    }
    if h < 1.6 {
        let foam = 1.0 - smoothstep(0.35, 1.6, h);
        c = lerp_color(c, Color::new(0.86, 0.89, 0.86, 1.0), foam * 0.85);
    }
    c = lerp_color(c, rock, smoothstep(0.25, 0.62, slope));
    c = lerp_color(c, snow, smoothstep(255.0, 340.0, h));
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn airport_is_flat() {
        let w = World::new(7);
        for (x, z) in [(0.0, 0.0), (0.0, 1400.0), (-500.0, 800.0), (300.0, -200.0)] {
            assert!((w.height_at(x, z) - AIRPORT_ELEV).abs() < 0.01);
        }
    }

    #[test]
    fn runway_detection() {
        let w = World::new(7);
        assert!(w.is_on_runway(0.0, 0.0));
        assert!(w.is_on_runway(20.0, 1490.0));
        assert!(!w.is_on_runway(100.0, 0.0));
        assert!(!w.is_on_runway(0.0, 1600.0));
    }

    #[test]
    fn island_has_ocean_and_mountains() {
        let w = World::new(7);
        let mut min = f32::MAX;
        let mut max = f32::MIN;
        for i in 0..200 {
            let x = -7800.0 + i as f32 * 78.0;
            for j in 0..50 {
                let z = -7800.0 + j as f32 * 312.0;
                let h = w.height_at(x, z);
                min = min.min(h);
                max = max.max(h);
            }
        }
        assert!(min < 0.0, "expected ocean depths, min = {min}");
        assert!(max > 150.0, "expected mountains, max = {max}");
    }

    #[test]
    fn terrain_is_deterministic() {
        assert_eq!(
            raw_height(3200.0, -2700.0, 3),
            raw_height(3200.0, -2700.0, 3)
        );
        assert_ne!(
            raw_height(3200.0, -2700.0, 3),
            raw_height(3200.0, -2700.0, 4)
        );
    }
}
