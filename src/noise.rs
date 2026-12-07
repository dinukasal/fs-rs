//! Deterministic value noise used for terrain, clouds and scatter placement.

fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    x
}

pub fn hash2(ix: i32, iz: i32, seed: u32) -> f32 {
    let h = hash_u32(
        (ix as u32)
            .wrapping_mul(374_761_393)
            .wrapping_add((iz as u32).wrapping_mul(668_265_263))
            .wrapping_add(seed.wrapping_mul(2_246_822_519)),
    );
    (h & 0x00ff_ffff) as f32 / 0x00ff_ffff as f32
}

/// 1D hash in [0,1) for scatter placement.
pub fn hash1(i: u32, seed: u32) -> f32 {
    hash2(i as i32, 17, seed)
}

fn smooth(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Value noise in [-1, 1].
pub fn value_noise(x: f32, z: f32, seed: u32) -> f32 {
    let xi = x.floor();
    let zi = z.floor();
    let xf = smooth(x - xi);
    let zf = smooth(z - zi);
    let (ix, iz) = (xi as i32, zi as i32);
    let v00 = hash2(ix, iz, seed);
    let v10 = hash2(ix + 1, iz, seed);
    let v01 = hash2(ix, iz + 1, seed);
    let v11 = hash2(ix + 1, iz + 1, seed);
    let a = lerp(v00, v10, xf);
    let b = lerp(v01, v11, xf);
    lerp(a, b, zf) * 2.0 - 1.0
}

/// Fractal brownian motion in roughly [-1, 1].
pub fn fbm(x: f32, z: f32, octaves: u32, seed: u32) -> f32 {
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += value_noise(x * freq, z * freq, seed.wrapping_add(o * 101)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    sum / norm.max(1e-6)
}

/// Ridged multifractal in [0, 1] - good for mountain crests.
pub fn ridged(x: f32, z: f32, octaves: u32, seed: u32) -> f32 {
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut sum = 0.0;
    let mut norm = 0.0;
    for o in 0..octaves {
        let n = 1.0 - value_noise(x * freq, z * freq, seed.wrapping_add(o * 131)).abs();
        sum += n * n * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.11;
    }
    (sum / norm.max(1e-6)).clamp(0.0, 1.0)
}

pub fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic() {
        assert_eq!(value_noise(1.3, -2.7, 5), value_noise(1.3, -2.7, 5));
        assert_eq!(fbm(10.0, 20.0, 4, 1), fbm(10.0, 20.0, 4, 1));
    }

    #[test]
    fn ranges() {
        for i in 0..500 {
            let x = i as f32 * 0.37;
            let z = i as f32 * -0.53;
            assert!((-1.0..=1.0).contains(&value_noise(x, z, 3)));
            assert!((-1.0..=1.0).contains(&fbm(x, z, 4, 3)));
            let r = ridged(x, z, 4, 3);
            assert!((0.0..=1.0).contains(&r));
        }
    }

    #[test]
    fn smoothstep_bounds() {
        assert_eq!(smoothstep(0.0, 1.0, -3.0), 0.0);
        assert_eq!(smoothstep(0.0, 1.0, 3.0), 1.0);
        assert!((smoothstep(0.0, 1.0, 0.5) - 0.5).abs() < 1e-6);
    }
}
