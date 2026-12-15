//! Minimal linear algebra for the game. Column-major matrices (WebGL layout).

use core::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub, SubAssign};

pub const PI: f32 = core::f32::consts::PI;
pub const TAU: f32 = core::f32::consts::TAU;

#[inline]
pub fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = clamp((x - e0) / (e1 - e0).max(1e-9), 0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Wrap an angle into `(-PI, PI]`.
#[inline]
pub fn wrap_angle(a: f32) -> f32 {
    let mut x = a;
    while x > PI {
        x -= TAU;
    }
    while x <= -PI {
        x += TAU;
    }
    x
}

/// Shortest signed difference from `a` to `b`.
#[inline]
pub fn angle_delta(a: f32, b: f32) -> f32 {
    wrap_angle(b - a)
}

/// Rotate `a` toward `b` by at most `max_step` radians.
#[inline]
pub fn approach_angle(a: f32, b: f32, max_step: f32) -> f32 {
    let d = angle_delta(a, b);
    if d.abs() <= max_step {
        b
    } else {
        a + d.signum() * max_step
    }
}

#[inline]
pub fn move_toward(a: f32, b: f32, max_delta: f32) -> f32 {
    if (b - a).abs() <= max_delta {
        b
    } else {
        a + (b - a).signum() * max_delta
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
    pub const ONE: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };
    pub const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Vec3 {
        Vec3 { x, y, z }
    }

    /// Flat ground vector (y = 0).
    #[inline]
    pub const fn flat(x: f32, z: f32) -> Vec3 {
        Vec3 { x, y: 0.0, z }
    }

    #[inline]
    pub fn splat(v: f32) -> Vec3 {
        Vec3 { x: v, y: v, z: v }
    }

    #[inline]
    pub fn dot(self, o: Vec3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    #[inline]
    pub fn cross(self, o: Vec3) -> Vec3 {
        Vec3 {
            x: self.y * o.z - self.z * o.y,
            y: self.z * o.x - self.x * o.z,
            z: self.x * o.y - self.y * o.x,
        }
    }

    #[inline]
    pub fn len_sq(self) -> f32 {
        self.dot(self)
    }

    #[inline]
    pub fn len(self) -> f32 {
        self.len_sq().sqrt()
    }

    #[inline]
    pub fn len_xz(self) -> f32 {
        (self.x * self.x + self.z * self.z).sqrt()
    }

    #[inline]
    pub fn norm(self) -> Vec3 {
        let l = self.len();
        if l > 1e-6 {
            Vec3 { x: self.x / l, y: self.y / l, z: self.z / l }
        } else {
            Vec3::ZERO
        }
    }

    /// Normalize, falling back to `fallback` when degenerate.
    #[inline]
    pub fn norm_or(self, fallback: Vec3) -> Vec3 {
        let l = self.len();
        if l > 1e-6 {
            Vec3 { x: self.x / l, y: self.y / l, z: self.z / l }
        } else {
            fallback
        }
    }

    #[inline]
    pub fn norm_xz(self) -> Vec3 {
        let l = self.len_xz();
        if l > 1e-6 {
            Vec3 { x: self.x / l, y: 0.0, z: self.z / l }
        } else {
            Vec3::ZERO
        }
    }

    #[inline]
    pub fn dist(self, o: Vec3) -> f32 {
        (self - o).len()
    }

    #[inline]
    pub fn dist_xz(self, o: Vec3) -> f32 {
        (self - o).len_xz()
    }

    #[inline]
    pub fn lerp(self, o: Vec3, t: f32) -> Vec3 {
        Vec3 { x: lerp(self.x, o.x, t), y: lerp(self.y, o.y, t), z: lerp(self.z, o.z, t) }
    }

    /// Heading angle for a flat vector: 0 = +Z, positive rotates toward +X.
    #[inline]
    pub fn yaw(self) -> f32 {
        self.x.atan2(self.z)
    }

    /// Flat vector from a heading angle (inverse of `yaw`).
    #[inline]
    pub fn from_yaw(yaw: f32) -> Vec3 {
        Vec3 { x: yaw.sin(), y: 0.0, z: yaw.cos() }
    }

    #[inline]
    pub fn with_y(self, y: f32) -> Vec3 {
        Vec3 { x: self.x, y, z: self.z }
    }

    /// Rotate around the Y axis.
    #[inline]
    pub fn rot_y(self, a: f32) -> Vec3 {
        let (s, c) = a.sin_cos();
        Vec3 { x: self.x * c + self.z * s, y: self.y, z: -self.x * s + self.z * c }
    }

    #[inline]
    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    #[inline]
    fn add(self, o: Vec3) -> Vec3 {
        Vec3 { x: self.x + o.x, y: self.y + o.y, z: self.z + o.z }
    }
}

impl AddAssign for Vec3 {
    #[inline]
    fn add_assign(&mut self, o: Vec3) {
        self.x += o.x;
        self.y += o.y;
        self.z += o.z;
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    #[inline]
    fn sub(self, o: Vec3) -> Vec3 {
        Vec3 { x: self.x - o.x, y: self.y - o.y, z: self.z - o.z }
    }
}

impl SubAssign for Vec3 {
    #[inline]
    fn sub_assign(&mut self, o: Vec3) {
        self.x -= o.x;
        self.y -= o.y;
        self.z -= o.z;
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    #[inline]
    fn neg(self) -> Vec3 {
        Vec3 { x: -self.x, y: -self.y, z: -self.z }
    }
}

impl Mul<f32> for Vec3 {
    type Output = Vec3;
    #[inline]
    fn mul(self, s: f32) -> Vec3 {
        Vec3 { x: self.x * s, y: self.y * s, z: self.z * s }
    }
}

impl MulAssign<f32> for Vec3 {
    #[inline]
    fn mul_assign(&mut self, s: f32) {
        self.x *= s;
        self.y *= s;
        self.z *= s;
    }
}

/// Column-major 4x4 matrix, `m[col * 4 + row]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat4 {
    pub m: [f32; 16],
}

impl Default for Mat4 {
    fn default() -> Self {
        Mat4::IDENTITY
    }
}

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4 {
        m: [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
    };

    #[inline]
    pub fn from_cols(c0: [f32; 4], c1: [f32; 4], c2: [f32; 4], c3: [f32; 4]) -> Mat4 {
        Mat4 {
            m: [
                c0[0], c0[1], c0[2], c0[3], c1[0], c1[1], c1[2], c1[3], c2[0], c2[1], c2[2], c2[3],
                c3[0], c3[1], c3[2], c3[3],
            ],
        }
    }

    #[inline]
    pub fn mul(self, o: Mat4) -> Mat4 {
        let mut r = [0.0f32; 16];
        for c in 0..4 {
            for row in 0..4 {
                let mut s = 0.0;
                for k in 0..4 {
                    s += self.m[k * 4 + row] * o.m[c * 4 + k];
                }
                r[c * 4 + row] = s;
            }
        }
        Mat4 { m: r }
    }

    #[inline]
    pub fn translate(v: Vec3) -> Mat4 {
        let mut r = Mat4::IDENTITY;
        r.m[12] = v.x;
        r.m[13] = v.y;
        r.m[14] = v.z;
        r
    }

    #[inline]
    pub fn scale(v: Vec3) -> Mat4 {
        let mut r = Mat4::IDENTITY;
        r.m[0] = v.x;
        r.m[5] = v.y;
        r.m[10] = v.z;
        r
    }

    #[inline]
    pub fn uniform_scale(s: f32) -> Mat4 {
        Mat4::scale(Vec3::splat(s))
    }

    #[inline]
    pub fn rotate_x(a: f32) -> Mat4 {
        let (s, c) = a.sin_cos();
        let mut r = Mat4::IDENTITY;
        r.m[5] = c;
        r.m[6] = s;
        r.m[9] = -s;
        r.m[10] = c;
        r
    }

    #[inline]
    pub fn rotate_y(a: f32) -> Mat4 {
        let (s, c) = a.sin_cos();
        let mut r = Mat4::IDENTITY;
        r.m[0] = c;
        r.m[2] = -s;
        r.m[8] = s;
        r.m[10] = c;
        r
    }

    #[inline]
    pub fn rotate_z(a: f32) -> Mat4 {
        let (s, c) = a.sin_cos();
        let mut r = Mat4::IDENTITY;
        r.m[0] = c;
        r.m[1] = s;
        r.m[4] = -s;
        r.m[5] = c;
        r
    }

    /// Translation * RotY * RotX * Scale — the standard "TRS" model matrix.
    /// `rot_x` is a pitch applied after the yaw.
    #[inline]
    pub fn trs(pos: Vec3, yaw: f32, pitch: f32, roll: f32, scale: Vec3) -> Mat4 {
        let mut m = Mat4::translate(pos);
        if yaw != 0.0 {
            m = m.mul(Mat4::rotate_y(yaw));
        }
        if pitch != 0.0 {
            m = m.mul(Mat4::rotate_x(pitch));
        }
        if roll != 0.0 {
            m = m.mul(Mat4::rotate_z(roll));
        }
        if scale != Vec3::ONE {
            m = m.mul(Mat4::scale(scale));
        }
        m
    }

    #[inline]
    pub fn from_yaw(pos: Vec3, yaw: f32) -> Mat4 {
        Mat4::translate(pos).mul(Mat4::rotate_y(yaw))
    }

    pub fn perspective(fov_y: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        let f = 1.0 / (fov_y * 0.5).tan();
        let mut r = [0.0f32; 16];
        r[0] = f / aspect.max(1e-6);
        r[5] = f;
        r[10] = (far + near) / (near - far);
        r[11] = -1.0;
        r[14] = (2.0 * far * near) / (near - far);
        Mat4 { m: r }
    }

    pub fn ortho(l: f32, r: f32, b: f32, t: f32, near: f32, far: f32) -> Mat4 {
        let mut m = [0.0f32; 16];
        m[0] = 2.0 / (r - l);
        m[5] = 2.0 / (t - b);
        m[10] = -2.0 / (far - near);
        m[12] = -(r + l) / (r - l);
        m[13] = -(t + b) / (t - b);
        m[14] = -(far + near) / (far - near);
        m[15] = 1.0;
        Mat4 { m }
    }

    /// Right-handed look-at view matrix.
    pub fn look_at(eye: Vec3, target: Vec3, up: Vec3) -> Mat4 {
        let f = (target - eye).norm_or(Vec3::new(0.0, 0.0, -1.0));
        let s = f.cross(up).norm_or(Vec3::new(1.0, 0.0, 0.0));
        let u = s.cross(f);
        Mat4 {
            m: [
                s.x,
                u.x,
                -f.x,
                0.0,
                s.y,
                u.y,
                -f.y,
                0.0,
                s.z,
                u.z,
                -f.z,
                0.0,
                -s.dot(eye),
                -u.dot(eye),
                f.dot(eye),
                1.0,
            ],
        }
    }

    #[inline]
    pub fn transform_point(self, p: Vec3) -> Vec3 {
        let m = &self.m;
        Vec3 {
            x: m[0] * p.x + m[4] * p.y + m[8] * p.z + m[12],
            y: m[1] * p.x + m[5] * p.y + m[9] * p.z + m[13],
            z: m[2] * p.x + m[6] * p.y + m[10] * p.z + m[14],
        }
    }

    #[inline]
    pub fn transform_dir(self, p: Vec3) -> Vec3 {
        let m = &self.m;
        Vec3 {
            x: m[0] * p.x + m[4] * p.y + m[8] * p.z,
            y: m[1] * p.x + m[5] * p.y + m[9] * p.z,
            z: m[2] * p.x + m[6] * p.y + m[10] * p.z,
        }
    }

    pub fn transpose(self) -> Mat4 {
        let mut r = [0.0f32; 16];
        for c in 0..4 {
            for row in 0..4 {
                r[row * 4 + c] = self.m[c * 4 + row];
            }
        }
        Mat4 { m: r }
    }

    /// General 4x4 inverse (cofactor expansion).
    pub fn inverse(self) -> Mat4 {
        let m = &self.m;
        let mut inv = [0.0f32; 16];

        inv[0] = m[5] * m[10] * m[15] - m[5] * m[11] * m[14] - m[9] * m[6] * m[15]
            + m[9] * m[7] * m[14]
            + m[13] * m[6] * m[11]
            - m[13] * m[7] * m[10];
        inv[4] = -m[4] * m[10] * m[15] + m[4] * m[11] * m[14] + m[8] * m[6] * m[15]
            - m[8] * m[7] * m[14]
            - m[12] * m[6] * m[11]
            + m[12] * m[7] * m[10];
        inv[8] = m[4] * m[9] * m[15] - m[4] * m[11] * m[13] - m[8] * m[5] * m[15]
            + m[8] * m[7] * m[13]
            + m[12] * m[5] * m[11]
            - m[12] * m[7] * m[9];
        inv[12] = -m[4] * m[9] * m[14] + m[4] * m[10] * m[13] + m[8] * m[5] * m[14]
            - m[8] * m[6] * m[13]
            - m[12] * m[5] * m[10]
            + m[12] * m[6] * m[9];

        inv[1] = -m[1] * m[10] * m[15] + m[1] * m[11] * m[14] + m[9] * m[2] * m[15]
            - m[9] * m[3] * m[14]
            - m[13] * m[2] * m[11]
            + m[13] * m[3] * m[10];
        inv[5] = m[0] * m[10] * m[15] - m[0] * m[11] * m[14] - m[8] * m[2] * m[15]
            + m[8] * m[3] * m[14]
            + m[12] * m[2] * m[11]
            - m[12] * m[3] * m[10];
        inv[9] = -m[0] * m[9] * m[15] + m[0] * m[11] * m[13] + m[8] * m[1] * m[15]
            - m[8] * m[3] * m[13]
            - m[12] * m[1] * m[11]
            + m[12] * m[3] * m[9];
        inv[13] = m[0] * m[9] * m[14] - m[0] * m[10] * m[13] - m[8] * m[1] * m[14]
            + m[8] * m[2] * m[13]
            + m[12] * m[1] * m[10]
            - m[12] * m[2] * m[9];

        inv[2] = m[1] * m[6] * m[15] - m[1] * m[7] * m[14] - m[5] * m[2] * m[15]
            + m[5] * m[3] * m[14]
            + m[13] * m[2] * m[7]
            - m[13] * m[3] * m[6];
        inv[6] = -m[0] * m[6] * m[15] + m[0] * m[7] * m[14] + m[4] * m[2] * m[15]
            - m[4] * m[3] * m[14]
            - m[12] * m[2] * m[7]
            + m[12] * m[3] * m[6];
        inv[10] = m[0] * m[5] * m[15] - m[0] * m[7] * m[13] - m[4] * m[1] * m[15]
            + m[4] * m[3] * m[13]
            + m[12] * m[1] * m[7]
            - m[12] * m[3] * m[5];
        inv[14] = -m[0] * m[5] * m[14] + m[0] * m[6] * m[13] + m[4] * m[1] * m[14]
            - m[4] * m[2] * m[13]
            - m[12] * m[1] * m[6]
            + m[12] * m[2] * m[5];

        inv[3] = -m[1] * m[6] * m[11] + m[1] * m[7] * m[10] + m[5] * m[2] * m[11]
            - m[5] * m[3] * m[10]
            - m[9] * m[2] * m[7]
            + m[9] * m[3] * m[6];
        inv[7] = m[0] * m[6] * m[11] - m[0] * m[7] * m[10] - m[4] * m[2] * m[11]
            + m[4] * m[3] * m[10]
            + m[8] * m[2] * m[7]
            - m[8] * m[3] * m[6];
        inv[11] = -m[0] * m[5] * m[11] + m[0] * m[7] * m[9] + m[4] * m[1] * m[11]
            - m[4] * m[3] * m[9]
            - m[8] * m[1] * m[7]
            + m[8] * m[3] * m[5];
        inv[15] = m[0] * m[5] * m[10] - m[0] * m[6] * m[9] - m[4] * m[1] * m[10]
            + m[4] * m[2] * m[9]
            + m[8] * m[1] * m[6]
            - m[8] * m[2] * m[5];

        let det = m[0] * inv[0] + m[1] * inv[4] + m[2] * inv[8] + m[3] * inv[12];
        let d = if det.abs() > 1e-12 { 1.0 / det } else { 0.0 };
        for v in inv.iter_mut() {
            *v *= d;
        }
        Mat4 { m: inv }
    }

    /// Upper-left 3x3 inverse-transpose, for transforming normals.
    pub fn normal_matrix(self) -> [f32; 9] {
        let inv = self.inverse();
        let m = &inv.m;
        // transpose of the upper-left 3x3
        [m[0], m[4], m[8], m[1], m[5], m[9], m[2], m[6], m[10]]
    }
}

/// A point on a flat plane, used for 2D collision helpers.
#[derive(Clone, Copy, Debug, Default)]
pub struct Circle {
    pub x: f32,
    pub z: f32,
    pub r: f32,
}

impl Circle {
    #[inline]
    pub fn new(x: f32, z: f32, r: f32) -> Circle {
        Circle { x, z, r }
    }
}

/// Axis-aligned box used for building/prop collision.
#[derive(Clone, Copy, Debug, Default)]
pub struct Aabb {
    pub min_x: f32,
    pub min_y: f32,
    pub min_z: f32,
    pub max_x: f32,
    pub max_y: f32,
    pub max_z: f32,
}

impl Aabb {
    pub fn from_min_max(min: Vec3, max: Vec3) -> Aabb {
        Aabb {
            min_x: min.x.min(max.x),
            min_y: min.y.min(max.y),
            min_z: min.z.min(max.z),
            max_x: min.x.max(max.x),
            max_y: min.y.max(max.y),
            max_z: min.z.max(max.z),
        }
    }

    #[inline]
    pub fn center(&self) -> Vec3 {
        Vec3::new(
            (self.min_x + self.max_x) * 0.5,
            (self.min_y + self.max_y) * 0.5,
            (self.min_z + self.max_z) * 0.5,
        )
    }

    #[inline]
    pub fn contains_xz(&self, x: f32, z: f32) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }

    #[inline]
    pub fn contains_point(&self, p: Vec3) -> bool {
        p.x >= self.min_x
            && p.x <= self.max_x
            && p.y >= self.min_y
            && p.y <= self.max_y
            && p.z >= self.min_z
            && p.z <= self.max_z
    }

    /// Nearest XZ point on the box surface to (x, z).
    pub fn nearest_xz(&self, x: f32, z: f32) -> (f32, f32) {
        (clamp(x, self.min_x, self.max_x), clamp(z, self.min_z, self.max_z))
    }

    /// Push a circle out of this box along the shallowest axis.
    /// Returns the corrected `(x, z)` and whether a correction happened.
    pub fn push_out(&self, x: f32, z: f32, r: f32) -> (f32, f32, bool) {
        let (nx, nz) = self.nearest_xz(x, z);
        let dx = x - nx;
        let dz = z - nz;
        let d2 = dx * dx + dz * dz;
        if d2 > r * r {
            return (x, z, false);
        }
        if d2 > 1e-8 {
            let d = d2.sqrt();
            let push = (r - d) / d;
            return (x + dx * push, z + dz * push, true);
        }
        // Centre is inside the box: escape via the closest face.
        let dl = x - self.min_x;
        let dr = self.max_x - x;
        let db = z - self.min_z;
        let dt = self.max_z - z;
        let m = dl.min(dr).min(db).min(dt);
        if m == dl {
            (self.min_x - r, z, true)
        } else if m == dr {
            (self.max_x + r, z, true)
        } else if m == db {
            (x, self.min_z - r, true)
        } else {
            (x, self.max_z + r, true)
        }
    }

    /// Segment/box intersection in XZ (2D slab test). Returns entry distance in [0,1].
    pub fn ray_xz(&self, ox: f32, oz: f32, dx: f32, dz: f32, pad: f32) -> Option<f32> {
        let mut tmin = 0.0f32;
        let mut tmax = 1.0f32;
        let min_x = self.min_x - pad;
        let max_x = self.max_x + pad;
        let min_z = self.min_z - pad;
        let max_z = self.max_z + pad;

        if dx.abs() < 1e-8 {
            if ox < min_x || ox > max_x {
                return None;
            }
        } else {
            let inv = 1.0 / dx;
            let mut t1 = (min_x - ox) * inv;
            let mut t2 = (max_x - ox) * inv;
            if t1 > t2 {
                core::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }

        if dz.abs() < 1e-8 {
            if oz < min_z || oz > max_z {
                return None;
            }
        } else {
            let inv = 1.0 / dz;
            let mut t1 = (min_z - oz) * inv;
            let mut t2 = (max_z - oz) * inv;
            if t1 > t2 {
                core::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return None;
            }
        }
        if tmax < 0.0 {
            return None;
        }
        Some(tmin)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec3_basics() {
        let a = Vec3::new(3.0, 4.0, 0.0);
        assert!((a.len() - 5.0).abs() < 1e-5);
        assert!((a.norm().len() - 1.0).abs() < 1e-5);
        assert_eq!(Vec3::ZERO.norm(), Vec3::ZERO);
    }

    #[test]
    fn yaw_roundtrip() {
        for i in 0..32 {
            let a = -PI + (i as f32 / 32.0) * TAU;
            let v = Vec3::from_yaw(a);
            // +/-PI are the same heading, so compare with wrap-around.
            assert!(
                angle_delta(a, v.yaw()).abs() < 1e-4,
                "a={a} got={}",
                v.yaw()
            );
        }
    }

    #[test]
    fn angle_delta_is_shortest() {
        assert!((angle_delta(PI - 0.1, -PI + 0.1) - 0.2).abs() < 1e-4);
    }

    #[test]
    fn perspective_maps_near_plane() {
        let p = Mat4::perspective(1.0, 1.5, 0.1, 100.0);
        let m = &p.m;
        let clip_z = |z: f32| -> f32 {
            let cz = m[10] * z + m[14];
            let cw = m[11] * z + m[15];
            cz / cw
        };
        // Near plane maps to -1, far plane to +1.
        assert!((clip_z(-0.1) - (-1.0)).abs() < 1e-2, "{}", clip_z(-0.1));
        assert!((clip_z(-100.0) - 1.0).abs() < 1e-2, "{}", clip_z(-100.0));
    }

    #[test]
    fn inverse_roundtrip() {
        let m = Mat4::trs(Vec3::new(3.0, -2.0, 7.0), 0.7, 0.3, -0.2, Vec3::new(2.0, 3.0, 4.0));
        let id = m.mul(m.inverse());
        for (i, v) in id.m.iter().enumerate() {
            let expect = if i % 5 == 0 { 1.0 } else { 0.0 };
            assert!((v - expect).abs() < 1e-3, "idx {i}: {v}");
        }
    }

    #[test]
    fn aabb_push_out_escapes() {
        let b = Aabb::from_min_max(Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 3.0, 1.0));
        let (x, z, hit) = b.push_out(0.0, 0.5, 0.4);
        assert!(hit);
        assert!(x.abs() > 1.0 || z.abs() > 1.0);
        let (_, _, hit2) = b.push_out(5.0, 5.0, 0.4);
        assert!(!hit2);
    }

    #[test]
    fn ray_xz_hits_box() {
        let b = Aabb::from_min_max(Vec3::new(2.0, 0.0, -1.0), Vec3::new(4.0, 3.0, 1.0));
        let t = b.ray_xz(0.0, 0.0, 10.0, 0.0, 0.0);
        assert!(t.is_some());
        assert!((t.unwrap() - 0.2).abs() < 1e-4);
        assert!(b.ray_xz(0.0, 5.0, 10.0, 0.0, 0.0).is_none());
    }
}
