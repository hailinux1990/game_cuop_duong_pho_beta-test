//! Deterministic pseudo-random numbers (mulberry32) shared by world generation and gameplay.

#[derive(Clone, Debug)]
pub struct Rng {
    state: u32,
}

impl Rng {
    #[inline]
    pub fn new(seed: u32) -> Rng {
        Rng { state: seed.wrapping_mul(0x9E37_79B9) ^ 0x5F37_59DF }
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state.wrapping_add(0x6D2B_79F5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        t ^ (t >> 14)
    }

    /// Uniform in [0, 1).
    #[inline]
    pub fn f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }

    #[inline]
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f32()
    }

    /// Uniform integer in [a, b] inclusive.
    #[inline]
    pub fn range_i(&mut self, a: i32, b: i32) -> i32 {
        if b <= a {
            return a;
        }
        a + (self.next_u32() % ((b - a + 1) as u32)) as i32
    }

    #[inline]
    pub fn chance(&mut self, p: f32) -> bool {
        self.f32() < p
    }

    #[inline]
    pub fn sign(&mut self) -> f32 {
        if self.next_u32() & 1 == 0 {
            -1.0
        } else {
            1.0
        }
    }

    #[inline]
    pub fn pick<'a, T>(&mut self, xs: &'a [T]) -> &'a T {
        let i = (self.next_u32() as usize) % xs.len().max(1);
        &xs[i.min(xs.len() - 1)]
    }

    pub fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            let j = (self.next_u32() as usize) % (i + 1);
            xs.swap(i, j);
        }
    }

    /// Roughly normal, mean 0 sigma 1 (sum of uniforms).
    pub fn gauss(&mut self) -> f32 {
        (self.f32() + self.f32() + self.f32() + self.f32() - 2.0) * 1.732
    }
}

/// Deterministic 2D hash in [0, 1).
#[inline]
pub fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD8163841)
        ^ seed.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth, horizontally/vertically tileable value noise with `period` cells.
pub fn tile_noise(u: f32, v: f32, period: i32, seed: u32) -> f32 {
    let xs = u * period as f32;
    let ys = v * period as f32;
    let x0 = xs.floor() as i32;
    let y0 = ys.floor() as i32;
    let fx = xs - xs.floor();
    let fy = ys - ys.floor();

    let wrap = |i: i32| ((i % period) + period) % period;

    let sx = fx * fx * (3.0 - 2.0 * fx);
    let sy = fy * fy * (3.0 - 2.0 * fy);

    let a = hash2(wrap(x0), wrap(y0), seed);
    let b = hash2(wrap(x0 + 1), wrap(y0), seed);
    let c = hash2(wrap(x0), wrap(y0 + 1), seed);
    let d = hash2(wrap(x0 + 1), wrap(y0 + 1), seed);

    let top = a + (b - a) * sx;
    let bot = c + (d - c) * sx;
    top + (bot - top) * sy
}

/// Tileable fractal noise in `u, v` in [0, 1).
pub fn fbm(u: f32, v: f32, base_period: i32, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut norm = 0.0;
    let mut period = base_period;
    for o in 0..octaves {
        sum += amp * tile_noise(u, v, period, seed.wrapping_add(o * 7919));
        norm += amp;
        amp *= 0.5;
        period *= 2;
    }
    if norm > 0.0 {
        sum / norm
    } else {
        0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_is_deterministic() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..100 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
    }

    #[test]
    fn rng_stays_in_range() {
        let mut r = Rng::new(99);
        for _ in 0..1000 {
            let v = r.f32();
            assert!((0.0..1.0).contains(&v), "{v}");
            let i = r.range_i(-5, 5);
            assert!((-5..=5).contains(&i));
        }
    }

    #[test]
    fn noise_in_unit_range_and_tileable() {
        for i in 0..50 {
            let u = i as f32 / 50.0;
            let v = tile_noise(u, 0.3, 8, 1);
            assert!((0.0..=1.0).contains(&v));
        }
        // Tiling: u=0 and u=1 must agree.
        assert!((tile_noise(0.0, 0.25, 8, 5) - tile_noise(1.0, 0.25, 8, 5)).abs() < 1e-5);
        assert!((tile_noise(0.4, 0.0, 8, 5) - tile_noise(0.4, 1.0, 8, 5)).abs() < 1e-5);
    }

    #[test]
    fn fbm_is_bounded() {
        for i in 0..200 {
            let u = i as f32 / 200.0;
            let f = fbm(u, u * 0.7, 4, 4, 3);
            assert!((0.0..=1.0).contains(&f), "{f}");
        }
    }
}
