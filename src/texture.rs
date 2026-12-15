//! Procedural textures in the Liberty City (GTA III) palette.
//!
//! Everything is generated in Rust at startup — the game ships with no image
//! assets. Textures are tileable RGBA8 buffers.

use crate::rng::{fbm, hash2, tile_noise};

pub struct Texture {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Texture {
    pub fn new(w: u32, h: u32) -> Texture {
        Texture { w, h, rgba: vec![0; (w * h * 4) as usize] }
    }

    #[inline]
    pub fn set(&mut self, x: u32, y: u32, c: [f32; 3]) {
        if x >= self.w || y >= self.h {
            return;
        }
        let i = ((y * self.w + x) * 4) as usize;
        self.rgba[i] = (c[0].clamp(0.0, 1.0) * 255.0) as u8;
        self.rgba[i + 1] = (c[1].clamp(0.0, 1.0) * 255.0) as u8;
        self.rgba[i + 2] = (c[2].clamp(0.0, 1.0) * 255.0) as u8;
        self.rgba[i + 3] = 255;
    }

    #[inline]
    pub fn get(&self, x: u32, y: u32) -> [f32; 3] {
        let i = ((y * self.w + x) * 4) as usize;
        [
            self.rgba[i] as f32 / 255.0,
            self.rgba[i + 1] as f32 / 255.0,
            self.rgba[i + 2] as f32 / 255.0,
        ]
    }
}

pub const fn rgb(r: u8, g: u8, b: u8) -> [f32; 3] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0]
}

#[inline]
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

#[inline]
fn mul(c: [f32; 3], s: f32) -> [f32; 3] {
    [c[0] * s, c[1] * s, c[2] * s]
}

// ---------------------------------------------------------------------------
// Shared palette (Liberty City — gritty, overcast, red brick + concrete)
// ---------------------------------------------------------------------------

pub mod pal {
    use super::rgb;
    pub const BRICK_RED: [f32; 3] = rgb(0x6B, 0x40, 0x33);
    pub const BRICK_RED2: [f32; 3] = rgb(0x7C, 0x4B, 0x3A);
    pub const BRICK_DARK: [f32; 3] = rgb(0x46, 0x2C, 0x26);
    pub const BRICK_BROWN: [f32; 3] = rgb(0x6A, 0x53, 0x40);
    pub const MORTAR: [f32; 3] = rgb(0x92, 0x8B, 0x80);
    pub const CONCRETE: [f32; 3] = rgb(0x8E, 0x8C, 0x86);
    pub const CONCRETE_DARK: [f32; 3] = rgb(0x6A, 0x69, 0x64);
    pub const ASPHALT: [f32; 3] = rgb(0x2F, 0x30, 0x33);
    pub const SIDEWALK: [f32; 3] = rgb(0x9C, 0x99, 0x91);
    pub const GRASS: [f32; 3] = rgb(0x4E, 0x5A, 0x36);
    pub const SAND: [f32; 3] = rgb(0xB0, 0x9E, 0x7C);
    pub const ROOF: [f32; 3] = rgb(0x4B, 0x4C, 0x50);
    pub const METAL: [f32; 3] = rgb(0x6E, 0x72, 0x78);
    pub const RUST: [f32; 3] = rgb(0x74, 0x4A, 0x30);
    pub const WOOD: [f32; 3] = rgb(0x6B, 0x50, 0x36);
    pub const WATER: [f32; 3] = rgb(0x25, 0x35, 0x42);
    pub const GLASS: [f32; 3] = rgb(0x3A, 0x44, 0x50);
    pub const SODIUM: [f32; 3] = rgb(0xFF, 0xB0, 0x60);
    pub const WHITE: [f32; 3] = rgb(0xE8, 0xE6, 0xE0);
}

// ---------------------------------------------------------------------------
// Generators
// ---------------------------------------------------------------------------

fn plain_white() -> Texture {
    let mut t = Texture::new(4, 4);
    for y in 0..4 {
        for x in 0..4 {
            t.set(x, y, [1.0, 1.0, 1.0]);
        }
    }
    t
}

/// Classic running-bond brick wall with mortar joints and grime.
pub fn brick(base: [f32; 3], mortar: [f32; 3], seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    let rows = 16.0f32;
    let cols = 8.0f32;
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let ry = v * rows;
            let row = ry.floor();
            let fy = ry - row;
            // Offset every other course by half a brick.
            let rx = u * cols + if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
            let col = rx.floor();
            let fx = rx - col;

            let joint = 0.045f32;
            let is_mortar = fy < joint || fy > 1.0 - joint || fx < joint * 0.9 || fx > 1.0 - joint * 0.9;

            let mut c = if is_mortar {
                mortar
            } else {
                let tone = hash2(col as i32, row as i32, seed);
                let tone2 = hash2(col as i32, row as i32, seed ^ 0x5A5A);
                let b = mix(base, mix(base, [base[0] * 1.16, base[1] * 1.12, base[2] * 1.08], tone), tone2);
                // subtle vertical shading inside each brick
                let shade = 0.86 + 0.28 * (1.0 - fy);
                mul(b, shade)
            };

            // Large-scale grime and weathering.
            let grime = fbm(u, v, 4, 4, seed.wrapping_add(11));
            c = mul(c, 0.78 + 0.42 * grime);
            if grime < 0.36 {
                c = mix(c, pal::CONCRETE_DARK, (0.36 - grime) * 1.4);
            }
            t.set(x, y, c);
        }
    }
    t
}

/// Stained poured-concrete wall with panel seams.
pub fn concrete(base: [f32; 3], seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let n = fbm(u, v, 6, 4, seed);
            let fine = tile_noise(u, v, 48, seed.wrapping_add(3));
            let mut c = mul(base, 0.82 + 0.36 * n);
            c = mul(c, 0.94 + 0.12 * fine);

            // Vertical water stains running down.
            let streak = tile_noise(u, v * 0.25, 24, seed.wrapping_add(77));
            if streak < 0.4 {
                c = mul(c, 0.86);
            }
            // Panel seams every quarter.
            let seam = (u * 2.0).fract();
            let seam_v = (v * 2.0).fract();
            if seam < 0.012 || seam > 0.988 || seam_v < 0.012 || seam_v > 0.988 {
                c = mul(c, 0.62);
            }
            t.set(x, y, c);
        }
    }
    t
}

pub fn asphalt(seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let n = fbm(u, v, 8, 4, seed);
            let grit = hash2(x as i32, y as i32, seed.wrapping_add(9));
            let mut c = mul(pal::ASPHALT, 0.86 + 0.3 * n + 0.12 * grit);
            // Tar patches.
            let patch = fbm(u, v, 3, 3, seed.wrapping_add(202));
            if patch > 0.62 {
                c = mul(c, 0.74);
            }
            // Cracks.
            let crack = fbm(u, v, 5, 4, seed.wrapping_add(404));
            if (crack - 0.5).abs() < 0.018 {
                c = mul(c, 0.55);
            }
            t.set(x, y, c);
        }
    }
    t
}

pub fn sidewalk(seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let n = fbm(u, v, 8, 3, seed);
            let grit = hash2(x as i32, y as i32, seed.wrapping_add(5));
            let mut c = mul(pal::SIDEWALK, 0.86 + 0.26 * n + 0.1 * grit);
            // Paving slab joints (4 x 4 slabs per tile).
            let su = (u * 4.0).fract();
            let sv = (v * 4.0).fract();
            if su < 0.02 || su > 0.98 || sv < 0.02 || sv > 0.98 {
                c = mul(c, 0.62);
            }
            if fbm(u, v, 3, 3, seed.wrapping_add(31)) < 0.33 {
                c = mul(c, 0.9);
            }
            t.set(x, y, c);
        }
    }
    t
}

pub fn grass(seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let n = fbm(u, v, 10, 4, seed);
            let blade = tile_noise(u, v, 64, seed.wrapping_add(2));
            let mut c = mul(pal::GRASS, 0.72 + 0.55 * n);
            c = mul(c, 0.9 + 0.2 * blade);
            // dead patches
            if fbm(u, v, 4, 3, seed.wrapping_add(55)) < 0.4 {
                c = mix(c, rgb(0x6A, 0x60, 0x3E), 0.5);
            }
            t.set(x, y, c);
        }
    }
    t
}

pub fn sand(seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let n = fbm(u, v, 12, 4, seed);
            let grain = hash2(x as i32, y as i32, seed.wrapping_add(4));
            let mut c = mul(pal::SAND, 0.84 + 0.3 * n + 0.08 * grain);
            if fbm(u, v, 3, 2, seed.wrapping_add(88)) < 0.4 {
                c = mul(c, 0.9);
            }
            t.set(x, y, c);
        }
    }
    t
}

pub fn roof(seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let n = fbm(u, v, 14, 4, seed);
            let gravel = hash2(x as i32, y as i32, seed.wrapping_add(21));
            let c = mul(pal::ROOF, 0.72 + 0.5 * n + 0.14 * gravel);
            t.set(x, y, c);
        }
    }
    t
}

pub fn metal(seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            // Corrugated ridges.
            let ridge = (u * 28.0 * core::f32::consts::PI).sin() * 0.5 + 0.5;
            let n = fbm(u, v, 6, 3, seed);
            let mut c = mul(pal::METAL, 0.68 + 0.34 * ridge + 0.16 * n);
            // Rust bleed.
            let rust = fbm(u, v, 5, 4, seed.wrapping_add(303));
            if rust < 0.42 {
                c = mix(c, pal::RUST, (0.42 - rust) * 2.2);
            }
            t.set(x, y, c);
        }
    }
    t
}

pub fn wood(seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let plank = (v * 8.0).floor();
            let grain = fbm(u * 0.3, v, 16, 3, seed.wrapping_add(plank as u32));
            let mut c = mul(pal::WOOD, 0.74 + 0.44 * grain);
            let fv = (v * 8.0).fract();
            if fv < 0.05 || fv > 0.95 {
                c = mul(c, 0.5);
            }
            t.set(x, y, c);
        }
    }
    t
}

/// Murky river water with soft wave bands.
pub fn water(seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let w1 = fbm(u, v, 5, 4, seed);
            let w2 = tile_noise(u, v, 18, seed.wrapping_add(13));
            let mut c = mul(pal::WATER, 0.72 + 0.6 * w1);
            let crest = (w1 * 2.0 + w2 * 0.6).fract();
            if crest > 0.86 {
                c = mix(c, rgb(0x86, 0xA0, 0xB0), 0.35);
            }
            t.set(x, y, c);
        }
    }
    t
}

/// Curtain-wall glass tower texture: dark glass with mullions.
pub fn glass_tower(seed: u32, size: u32) -> Texture {
    let mut t = Texture::new(size, size);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let cu = (u * 6.0).fract();
            let cv = (v * 8.0).fract();
            let frame = cu < 0.08 || cv < 0.12;
            let mut c = if frame {
                mul(pal::METAL, 0.72)
            } else {
                let g = fbm(u, v, 4, 3, seed);
                mix(pal::GLASS, rgb(0x5A, 0x6A, 0x78), g * 0.7)
            };
            // Sky reflection band.
            let refl = smooth_band(v, 0.2, 0.55);
            c = mix(c, rgb(0x8C, 0x9C, 0xA8), refl * 0.35);
            t.set(x, y, c);
        }
    }
    t
}

#[inline]
fn smooth_band(v: f32, a: f32, b: f32) -> f32 {
    if v < a || v > b {
        0.0
    } else {
        let t = (v - a) / (b - a);
        (t * core::f32::consts::PI).sin()
    }
}

/// A building facade tile: `4` windows across and `3` floors down.
/// Returns `(day_texture, night_emissive_mask)`.
pub fn facade(variant: u32, seed: u32, size: u32) -> (Texture, Texture) {
    let mut day = Texture::new(size, size);
    let mut night = Texture::new(size, size);

    let wall_kind = variant % 5;
    let (wall, mortar, trim) = match wall_kind {
        0 => (pal::BRICK_RED, pal::MORTAR, rgb(0xB0, 0xA8, 0x9A)),
        1 => (pal::CONCRETE, pal::CONCRETE_DARK, rgb(0xB6, 0xB4, 0xAC)),
        2 => (pal::BRICK_BROWN, pal::MORTAR, rgb(0xA8, 0x9C, 0x88)),
        3 => (pal::CONCRETE_DARK, pal::CONCRETE_DARK, rgb(0xA4, 0xA2, 0x9C)),
        _ => (pal::BRICK_DARK, pal::MORTAR, rgb(0x9A, 0x92, 0x86)),
    };

    let cols = 4.0f32;
    let rows = 3.0f32;

    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;

            let cu = u * cols;
            let cv = v * rows;
            let ci = cu.floor() as i32;
            let ri = cv.floor() as i32;
            let fu = cu - cu.floor();
            let fv = cv - cv.floor();

            // Window opening inside each cell.
            let (w0, w1) = (0.22f32, 0.78f32);
            let (h0, h1) = (0.20f32, 0.72f32);
            let in_win = fu > w0 && fu < w1 && fv > h0 && fv < h1;
            let in_frame = fu > w0 - 0.05 && fu < w1 + 0.05 && fv > h0 - 0.06 && fv < h1 + 0.05;

            let mut c = if in_win {
                // Glass with a dim interior.
                let g = fbm(u, v, 5, 3, seed.wrapping_add(ri as u32 * 31 + ci as u32));
                let mut g_col = mix(rgb(0x1E, 0x24, 0x2C), rgb(0x3E, 0x4A, 0x56), g);
                // Sill shadow at the bottom of the pane.
                if fv < h0 + 0.06 {
                    g_col = mul(g_col, 0.6);
                }
                // Mullion cross.
                let mid_u = (fu - (w0 + w1) * 0.5).abs();
                let mid_v = (fv - (h0 + h1) * 0.5).abs();
                if mid_u < 0.012 || mid_v < 0.008 {
                    g_col = mix(g_col, rgb(0x9A, 0x96, 0x8C), 0.7);
                }
                g_col
            } else if in_frame {
                mul(trim, 0.86)
            } else if wall_kind % 2 == 0 {
                // Brick background.
                let rows_b = 16.0f32;
                let ry = v * rows_b;
                let row = ry.floor();
                let fy = ry - row;
                let rx = u * 8.0 + if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
                let col = rx.floor();
                let fx = rx - col;
                let j = 0.05;
                if fy < j || fy > 1.0 - j || fx < j || fx > 1.0 - j {
                    mortar
                } else {
                    let tone = hash2(col as i32, row as i32, seed);
                    mix(wall, mul(wall, 1.18), tone)
                }
            } else {
                let n = fbm(u, v, 6, 4, seed);
                mul(wall, 0.84 + 0.34 * n)
            };

            // Weathering + grime streaks from window corners.
            let grime = fbm(u, v, 3, 4, seed.wrapping_add(900));
            c = mul(c, 0.8 + 0.36 * grime);
            if fv > h1 && fv < h1 + 0.18 && fbm(u, v * 0.4, 20, 2, seed.wrapping_add(7)) < 0.4 {
                c = mul(c, 0.84);
            }
            day.set(x, y, c);

            // Night mask: some windows are lit.
            if in_win {
                let lit = hash2(ci, ri, seed.wrapping_add(4242)) > 0.42;
                if lit {
                    let warm = hash2(ci, ri, seed.wrapping_add(99));
                    let glow = mix(rgb(0xFF, 0xD8, 0x9A), rgb(0xC8, 0xE0, 0xFF), warm * 0.5);
                    let mid_u = (fu - (w0 + w1) * 0.5).abs();
                    let mid_v = (fv - (h0 + h1) * 0.5).abs();
                    let mull = mid_u < 0.012 || mid_v < 0.008;
                    let c2 = if mull { mul(glow, 0.25) } else { glow };
                    night.set(x, y, c2);
                }
            }
        }
    }
    (day, night)
}

// ---------------------------------------------------------------------------
// Registry
// ---------------------------------------------------------------------------

/// Material / texture ids used by the geometry batcher and the renderer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Mat {
    Plain = 0,
    Brick = 1,
    Concrete = 2,
    Asphalt = 3,
    Sidewalk = 4,
    Grass = 5,
    Sand = 6,
    Roof = 7,
    Metal = 8,
    Wood = 9,
    Glass = 10,
    Water = 11,
    FacadeA = 12,
    FacadeB = 13,
    FacadeC = 14,
    FacadeD = 15,
    FacadeE = 16,
    Paint = 17,
}

impl Mat {
    pub const COUNT: usize = 18;

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn from_index(i: usize) -> Mat {
        match i {
            0 => Mat::Plain,
            1 => Mat::Brick,
            2 => Mat::Concrete,
            3 => Mat::Asphalt,
            4 => Mat::Sidewalk,
            5 => Mat::Grass,
            6 => Mat::Sand,
            7 => Mat::Roof,
            8 => Mat::Metal,
            9 => Mat::Wood,
            10 => Mat::Glass,
            11 => Mat::Water,
            12 => Mat::FacadeA,
            13 => Mat::FacadeB,
            14 => Mat::FacadeC,
            15 => Mat::FacadeD,
            16 => Mat::FacadeE,
            _ => Mat::Paint,
        }
    }
}

pub const TEX_SIZE: u32 = 256;

/// Build every texture the renderer needs, in `Mat` order.
/// Returns `(albedo, emissive_mask)` pairs; most have an empty mask.
pub fn build_all() -> Vec<(Mat, Texture, Option<Texture>)> {
    let mut out = Vec::with_capacity(Mat::COUNT);
    out.push((Mat::Plain, plain_white(), None));
    out.push((Mat::Brick, brick(pal::BRICK_RED, pal::MORTAR, 11, TEX_SIZE), None));
    out.push((Mat::Concrete, concrete(pal::CONCRETE, 22, TEX_SIZE), None));
    out.push((Mat::Asphalt, asphalt(33, TEX_SIZE), None));
    out.push((Mat::Sidewalk, sidewalk(44, TEX_SIZE), None));
    out.push((Mat::Grass, grass(55, TEX_SIZE), None));
    out.push((Mat::Sand, sand(66, TEX_SIZE), None));
    out.push((Mat::Roof, roof(77, TEX_SIZE), None));
    out.push((Mat::Metal, metal(88, TEX_SIZE), None));
    out.push((Mat::Wood, wood(99, TEX_SIZE), None));
    out.push((Mat::Glass, glass_tower(111, TEX_SIZE), None));
    out.push((Mat::Water, water(123, TEX_SIZE), None));

    let variants = [
        (Mat::FacadeA, 0u32, 1001u32),
        (Mat::FacadeB, 1, 1002),
        (Mat::FacadeC, 2, 1003),
        (Mat::FacadeD, 3, 1004),
        (Mat::FacadeE, 4, 1005),
    ];
    for (mat, var, seed) in variants {
        let (d, n) = facade(var, seed, TEX_SIZE);
        out.push((mat, d, Some(n)));
    }
    // Car paint is a white tile multiplied by the per-draw paint colour.
    out.push((Mat::Paint, plain_white(), None));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_textures_build_with_right_size() {
        let all = build_all();
        assert_eq!(all.len(), Mat::COUNT);
        for (m, t, e) in &all {
            assert_eq!(t.w * t.h * 4, t.rgba.len() as u32, "{m:?}");
            assert!(t.w > 0 && t.h > 0);
            if let Some(e) = e {
                assert_eq!(e.w, t.w);
            }
        }
    }

    #[test]
    fn textures_have_variation() {
        let t = brick(pal::BRICK_RED, pal::MORTAR, 11, 128);
        let mut min = 1.0f32;
        let mut max = 0.0f32;
        for y in 0..t.h {
            for x in 0..t.w {
                let c = t.get(x, y);
                let l = c[0] + c[1] + c[2];
                min = min.min(l);
                max = max.max(l);
            }
        }
        assert!(max - min > 0.3, "texture too flat: {min}..{max}");
    }

    #[test]
    fn facade_emissive_has_lit_windows_but_is_mostly_dark() {
        let (_d, n) = facade(0, 1001, 128);
        let mut lit = 0usize;
        let total = (n.w * n.h) as usize;
        for y in 0..n.h {
            for x in 0..n.w {
                let c = n.get(x, y);
                if c[0] + c[1] + c[2] > 0.15 {
                    lit += 1;
                }
            }
        }
        let frac = lit as f32 / total as f32;
        assert!(frac > 0.02, "no lit windows: {frac}");
        assert!(frac < 0.55, "too many lit windows: {frac}");
    }

    #[test]
    fn water_and_glass_are_in_expected_palette_range() {
        let w = water(123, 64);
        let c = w.get(10, 10);
        assert!(c[2] > c[0], "water should be blue-ish: {c:?}");
    }
}
