//! Low-poly mesh construction helpers with baked vertex lighting.
//!
//! macroquad's default 3D material is unlit (vertex color * texture), so we
//! bake a simple directional light + ambient term into vertex colors when
//! building geometry. All primitives append into a single `MeshBuilder` so a
//! whole aircraft / building cluster can be drawn with one `draw_mesh` call.

use macroquad::prelude::*;
use macroquad::window::get_internal_gl;

/// Direction *towards* the sun in world space.
pub const SUN_DIR: Vec3 = Vec3::new(-0.42, 0.78, 0.32);

const AMBIENT: f32 = 0.52;

/// Baked directional lighting for unlit macroquad materials.
pub fn shade_color(color: Color, normal: Vec3) -> Color {
    let lambert = normal.dot(SUN_DIR.normalize()).abs();
    let shade = AMBIENT + (1.0 - AMBIENT) * lambert;
    Color::new(
        (color.r * shade).min(1.0),
        (color.g * shade).min(1.0),
        (color.b * shade).min(1.0),
        color.a,
    )
}

/// Draw a mesh with an arbitrary model matrix.
pub fn draw_mesh_at(mesh: &Mesh, transform: Mat4) {
    unsafe {
        get_internal_gl().quad_gl.push_model_matrix(transform);
        draw_mesh(mesh);
        get_internal_gl().quad_gl.pop_model_matrix();
    }
}

pub struct MeshBuilder {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u16>,
}

impl Default for MeshBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshBuilder {
    pub fn new() -> Self {
        Self {
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }

    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    pub fn is_full(&self) -> bool {
        self.vertices.len() + 64 >= 60_000
    }

    fn push_vertex(&mut self, pos: Vec3, color: Color) -> u16 {
        let idx = self.vertices.len() as u16;
        self.vertices
            .push(Vertex::new2(pos, vec2(0.0, 0.0), color));
        idx
    }

    fn shade(color: Color, normal: Vec3) -> Color {
        shade_color(color, normal)
    }

    /// Triangle with baked directional lighting (double-sided).
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Color) {
        if self.is_full() {
            return;
        }
        let n = (b - a).cross(c - a).normalize_or_zero();
        let col = Self::shade(color, n);
        let ia = self.push_vertex(a, col);
        let ib = self.push_vertex(b, col);
        let ic = self.push_vertex(c, col);
        self.indices.extend_from_slice(&[ia, ib, ic]);
    }

    /// Unlit triangle (sky dome, water, emissive surfaces).
    pub fn tri_raw(&mut self, a: Vec3, b: Vec3, c: Vec3, color: Color) {
        self.tri_raw_gradient(a, b, c, color, color, color);
    }

    pub fn tri_raw_gradient(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        ca: Color,
        cb: Color,
        cc: Color,
    ) {
        if self.is_full() {
            return;
        }
        let ia = self.push_vertex(a, ca);
        let ib = self.push_vertex(b, cb);
        let ic = self.push_vertex(c, cc);
        self.indices.extend_from_slice(&[ia, ib, ic]);
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Color) {
        self.tri(a, b, c, color);
        self.tri(a, c, d, color);
    }

    pub fn quad_raw(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, color: Color) {
        self.tri_raw(a, b, c, color);
        self.tri_raw(a, c, d, color);
    }

    /// Axis-aligned box.
    pub fn add_box(&mut self, center: Vec3, size: Vec3, color: Color) {
        let h = size * 0.5;
        let (x0, x1) = (center.x - h.x, center.x + h.x);
        let (y0, y1) = (center.y - h.y, center.y + h.y);
        let (z0, z1) = (center.z - h.z, center.z + h.z);
        let p = |x: f32, y: f32, z: f32| vec3(x, y, z);
        // top (+Y), bottom (-Y), front (-Z), back (+Z), right (+X), left (-X)
        self.quad(p(x0, y1, z0), p(x1, y1, z0), p(x1, y1, z1), p(x0, y1, z1), color);
        self.quad(p(x0, y0, z0), p(x0, y0, z1), p(x1, y0, z1), p(x1, y0, z0), color);
        self.quad(p(x0, y0, z0), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0), color);
        self.quad(p(x0, y0, z1), p(x0, y1, z1), p(x1, y1, z1), p(x1, y0, z1), color);
        self.quad(p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1), color);
        self.quad(p(x0, y0, z0), p(x0, y0, z1), p(x0, y1, z1), p(x0, y1, z0), color);
    }


    /// Hexahedron from 8 corner points.
    /// Bottom quad: 0,1,2,3 ; top quad: 4,5,6,7 (same order).
    pub fn add_hex(&mut self, p: [Vec3; 8], color: Color) {
        self.quad(p[0], p[1], p[2], p[3], color); // bottom
        self.quad(p[4], p[7], p[6], p[5], color); // top
        self.quad(p[0], p[4], p[5], p[1], color);
        self.quad(p[3], p[2], p[6], p[7], color);
        self.quad(p[0], p[3], p[7], p[4], color);
        self.quad(p[1], p[5], p[6], p[2], color);
    }

    /// Tapered cylinder between `a` and `b`.
    pub fn add_cylinder(
        &mut self,
        a: Vec3,
        b: Vec3,
        r0: f32,
        r1: f32,
        segments: usize,
        color: Color,
    ) {
        let axis = b - a;
        let len = axis.length();
        if len < 1e-5 {
            return;
        }
        let axis = axis / len;
        let helper = if axis.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
        let u = axis.cross(helper).normalize();
        let v = axis.cross(u);

        let ring = |center: Vec3, r: f32, i: usize| -> Vec3 {
            let ang = i as f32 / segments as f32 * std::f32::consts::TAU;
            center + (u * ang.cos() + v * ang.sin()) * r
        };

        for i in 0..segments {
            let j = (i + 1) % segments;
            let a0 = ring(a, r0, i);
            let a1 = ring(a, r0, j);
            let b0 = ring(b, r1, i);
            let b1 = ring(b, r1, j);
            if r1 < 1e-4 {
                self.tri(a0, a1, b, color);
            } else if r0 < 1e-4 {
                self.tri(a, b0, b1, color);
            } else {
                self.quad(a0, a1, b1, b0, color);
            }
        }
        // caps
        for (center, r, flip) in [(a, r0, false), (b, r1, true)] {
            if r < 1e-4 {
                continue;
            }
            for i in 0..segments {
                let j = (i + 1) % segments;
                let p0 = ring(center, r, i);
                let p1 = ring(center, r, j);
                if flip {
                    self.tri(center, p0, p1, color);
                } else {
                    self.tri(center, p1, p0, color);
                }
            }
        }
    }

    /// Cone from `base` to `tip`.
    pub fn add_cone(&mut self, base: Vec3, tip: Vec3, radius: f32, segments: usize, color: Color) {
        self.add_cylinder(base, tip, radius, 0.0, segments, color);
    }


    /// Low-poly UV ellipsoid.
    pub fn add_ellipsoid(
        &mut self,
        center: Vec3,
        radii: Vec3,
        segments: usize,
        rings: usize,
        color: Color,
    ) {
        for r in 0..rings {
            let v0 = r as f32 / rings as f32 * std::f32::consts::PI;
            let v1 = (r + 1) as f32 / rings as f32 * std::f32::consts::PI;
            for s in 0..segments {
                let u0 = s as f32 / segments as f32 * std::f32::consts::TAU;
                let u1 = (s + 1) as f32 / segments as f32 * std::f32::consts::TAU;
                let p = |u: f32, v: f32| {
                    center
                        + vec3(
                            v.sin() * u.cos(),
                            v.cos(),
                            v.sin() * u.sin(),
                        ) * radii
                };
                if r == 0 {
                    self.tri(p(u0, v1), p(u1, v1), p(u0, v0), color);
                } else if r == rings - 1 {
                    self.tri(p(u1, v1), p(u0, v1), p(u0, v0), color);
                } else {
                    self.quad(p(u0, v0), p(u1, v0), p(u1, v1), p(u0, v1), color);
                }
            }
        }
    }

    /// A tapered, optionally swept wing panel from a root point to a tip point.
    /// Chord runs along +Z (leading edge at -Z side of the chord).
    #[allow(clippy::too_many_arguments)]
    pub fn add_wing(
        &mut self,
        root: Vec3,
        tip: Vec3,
        chord_root: f32,
        chord_tip: f32,
        thickness: f32,
        color: Color,
    ) {
        let t = thickness * 0.5;
        let tt = t * 0.45;
        // `root` and `tip` are the leading-edge points; chord extends towards +Z.
        let p = [
            root + vec3(0.0, -t, 0.0),                     // 0 root LE bottom
            root + vec3(0.0, -t, chord_root),              // 1 root TE bottom
            tip + vec3(0.0, -tt, chord_tip),               // 2 tip TE bottom
            tip + vec3(0.0, -tt, 0.0),                     // 3 tip LE bottom
            root + vec3(0.0, t, 0.0),                      // 4 root LE top
            root + vec3(0.0, t, chord_root),               // 5 root TE top
            tip + vec3(0.0, tt, chord_tip),                // 6 tip TE top
            tip + vec3(0.0, tt, 0.0),                      // 7 tip LE top
        ];
        self.add_hex(p, color);
    }

    pub fn build(self) -> Mesh {
        Mesh {
            vertices: self.vertices,
            indices: self.indices,
            texture: None,
        }
    }
}

