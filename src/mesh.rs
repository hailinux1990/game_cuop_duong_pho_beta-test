//! Vertex/index geometry builders used for both the static city and dynamic prefabs.

use crate::math::{Mat4, Vec3};
use crate::texture::Mat;

/// 48 bytes, uploaded directly to the GPU.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    /// rgb = albedo tint, a = extra emissive strength (0 for normal geometry).
    pub color: [f32; 4],
}

pub const VERTEX_STRIDE: i32 = (core::mem::size_of::<Vertex>()) as i32;

impl Vertex {
    #[inline]
    pub fn raw_bytes(v: &[Vertex]) -> &[u8] {
        unsafe { core::slice::from_raw_parts(v.as_ptr() as *const u8, v.len() * VERTEX_STRIDE as usize) }
    }
}

/// Per-vertex colour shorthand: RGB tint, opaque.
#[inline]
pub const fn rgba(r: f32, g: f32, b: f32) -> [f32; 4] {
    [r, g, b, 0.0]
}

#[inline]
pub const fn rgb8(r: u8, g: u8, b: u8) -> [f32; 4] {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 0.0]
}

/// A glowing vertex: RGB is the glow colour.
#[inline]
pub fn emissive(r: f32, g: f32, b: f32) -> [f32; 4] {
    [r, g, b, 1.0]
}

#[derive(Clone, Default)]
pub struct MeshBuilder {
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl MeshBuilder {
    pub fn new() -> MeshBuilder {
        MeshBuilder { verts: Vec::new(), indices: Vec::new() }
    }

    pub fn with_capacity(v: usize, i: usize) -> MeshBuilder {
        MeshBuilder { verts: Vec::with_capacity(v), indices: Vec::with_capacity(i) }
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    #[inline]
    pub fn vertex_count(&self) -> usize {
        self.verts.len()
    }

    #[inline]
    pub fn tri_count(&self) -> usize {
        self.indices.len() / 3
    }

    #[inline]
    pub fn push_vertex(&mut self, pos: Vec3, normal: Vec3, uv: [f32; 2], color: [f32; 4]) -> u32 {
        let i = self.verts.len() as u32;
        self.verts.push(Vertex {
            pos: pos.to_array(),
            normal: normal.to_array(),
            uv,
            color,
        });
        i
    }

    /// Counter-clockwise quad (a → b → c → d), normal derived from the winding.
    #[allow(clippy::too_many_arguments)]
    pub fn quad(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        uvs: [[f32; 2]; 4],
        color: [f32; 4],
    ) {
        let n = (b - a).cross(d - a).norm_or(Vec3::UP);
        let i0 = self.push_vertex(a, n, uvs[0], color);
        let i1 = self.push_vertex(b, n, uvs[1], color);
        let i2 = self.push_vertex(c, n, uvs[2], color);
        let i3 = self.push_vertex(d, n, uvs[3], color);
        self.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
    }

    /// Quad with an explicit normal (for smooth-shaded surfaces).
    #[allow(clippy::too_many_arguments)]
    pub fn quad_n(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        normal: Vec3,
        uvs: [[f32; 2]; 4],
        color: [f32; 4],
    ) {
        let i0 = self.push_vertex(a, normal, uvs[0], color);
        let i1 = self.push_vertex(b, normal, uvs[1], color);
        let i2 = self.push_vertex(c, normal, uvs[2], color);
        let i3 = self.push_vertex(d, normal, uvs[3], color);
        self.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
    }

    pub fn triangle(&mut self, a: Vec3, b: Vec3, c: Vec3, uvs: [[f32; 2]; 3], color: [f32; 4]) {
        let n = (b - a).cross(c - a).norm_or(Vec3::UP);
        let i0 = self.push_vertex(a, n, uvs[0], color);
        let i1 = self.push_vertex(b, n, uvs[1], color);
        let i2 = self.push_vertex(c, n, uvs[2], color);
        self.indices.extend_from_slice(&[i0, i1, i2]);
    }

    /// Axis-aligned box. `uv_scale` is world units per texture tile.
    pub fn box3(&mut self, min: Vec3, max: Vec3, color: [f32; 4], uv_scale: f32) {
        let s = if uv_scale > 1e-6 { 1.0 / uv_scale } else { 1.0 };
        let (x0, y0, z0) = (min.x, min.y, min.z);
        let (x1, y1, z1) = (max.x, max.y, max.z);
        let w = (x1 - x0) * s;
        let h = (y1 - y0) * s;
        let d = (z1 - z0) * s;

        // +Z face
        self.quad(
            Vec3::new(x0, y0, z1),
            Vec3::new(x1, y0, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x0, y1, z1),
            [[0.0, h], [w, h], [w, 0.0], [0.0, 0.0]],
            color,
        );
        // -Z face
        self.quad(
            Vec3::new(x1, y0, z0),
            Vec3::new(x0, y0, z0),
            Vec3::new(x0, y1, z0),
            Vec3::new(x1, y1, z0),
            [[0.0, h], [w, h], [w, 0.0], [0.0, 0.0]],
            color,
        );
        // +X face
        self.quad(
            Vec3::new(x1, y0, z1),
            Vec3::new(x1, y0, z0),
            Vec3::new(x1, y1, z0),
            Vec3::new(x1, y1, z1),
            [[0.0, h], [d, h], [d, 0.0], [0.0, 0.0]],
            color,
        );
        // -X face
        self.quad(
            Vec3::new(x0, y0, z0),
            Vec3::new(x0, y0, z1),
            Vec3::new(x0, y1, z1),
            Vec3::new(x0, y1, z0),
            [[0.0, h], [d, h], [d, 0.0], [0.0, 0.0]],
            color,
        );
        // +Y (top)
        self.quad(
            Vec3::new(x0, y1, z1),
            Vec3::new(x1, y1, z1),
            Vec3::new(x1, y1, z0),
            Vec3::new(x0, y1, z0),
            [[0.0, d], [w, d], [w, 0.0], [0.0, 0.0]],
            color,
        );
        // -Y (bottom)
        self.quad(
            Vec3::new(x0, y0, z0),
            Vec3::new(x1, y0, z0),
            Vec3::new(x1, y0, z1),
            Vec3::new(x0, y0, z1),
            [[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]],
            color,
        );
    }

    /// Box centered on `x/z`, spanning `y0..y1`.
    pub fn box_c(&mut self, cx: f32, cz: f32, w: f32, d: f32, y0: f32, y1: f32, color: [f32; 4], uv_scale: f32) {
        self.box3(
            Vec3::new(cx - w * 0.5, y0, cz - d * 0.5),
            Vec3::new(cx + w * 0.5, y1, cz + d * 0.5),
            color,
            uv_scale,
        );
    }

    /// Upright cylinder along Y.
    pub fn cylinder(
        &mut self,
        cx: f32,
        cz: f32,
        radius: f32,
        y0: f32,
        y1: f32,
        segments: u32,
        color: [f32; 4],
        uv_scale: f32,
        cap_top: bool,
    ) {
        let seg = segments.max(3);
        let s = if uv_scale > 1e-6 { 1.0 / uv_scale } else { 1.0 };
        let h = (y1 - y0) * s;
        let circ = 2.0 * core::f32::consts::PI * radius * s;
        for i in 0..seg {
            let a0 = i as f32 / seg as f32 * core::f32::consts::TAU;
            let a1 = (i + 1) as f32 / seg as f32 * core::f32::consts::TAU;
            let (s0, c0) = a0.sin_cos();
            let (s1, c1) = a1.sin_cos();
            let p0 = Vec3::new(cx + s0 * radius, y0, cz + c0 * radius);
            let p1 = Vec3::new(cx + s1 * radius, y0, cz + c1 * radius);
            let p2 = Vec3::new(cx + s1 * radius, y1, cz + c1 * radius);
            let p3 = Vec3::new(cx + s0 * radius, y1, cz + c0 * radius);
            let u0 = i as f32 / seg as f32 * circ;
            let u1 = (i + 1) as f32 / seg as f32 * circ;
            self.quad(
                p0,
                p1,
                p2,
                p3,
                [[u0, h], [u1, h], [u1, 0.0], [u0, 0.0]],
                color,
            );
        }
        if cap_top {
            let mut ring = Vec::with_capacity(seg as usize + 2);
            ring.push(self.push_vertex(Vec3::new(cx, y1, cz), Vec3::UP, [0.5, 0.5], color));
            for i in 0..=seg {
                let a = i as f32 / seg as f32 * core::f32::consts::TAU;
                let (s0, c0) = a.sin_cos();
                let u = 0.5 + s0 * 0.5;
                let v = 0.5 + c0 * 0.5;
                ring.push(self.push_vertex(
                    Vec3::new(cx + s0 * radius, y1, cz + c0 * radius),
                    Vec3::UP,
                    [u, v],
                    color,
                ));
            }
            for i in 0..seg as usize {
                self.indices.extend_from_slice(&[ring[0], ring[i + 2], ring[i + 1]]);
            }
        }
    }

    /// Low-poly UV sphere.
    #[allow(clippy::too_many_arguments)]
    pub fn sphere(&mut self, cx: f32, cy: f32, cz: f32, radius: f32, rings: u32, sectors: u32, color: [f32; 4]) {
        let rings = rings.max(2);
        let sectors = sectors.max(3);
        let base = self.verts.len() as u32;
        for r in 0..=rings {
            let v = r as f32 / rings as f32;
            let phi = v * core::f32::consts::PI;
            let (sp, cp) = phi.sin_cos();
            for s in 0..=sectors {
                let u = s as f32 / sectors as f32;
                let theta = u * core::f32::consts::TAU;
                let (st, ct) = theta.sin_cos();
                let n = Vec3::new(sp * ct, cp, sp * st);
                let p = Vec3::new(cx + n.x * radius, cy + n.y * radius, cz + n.z * radius);
                self.push_vertex(p, n, [u, v], color);
            }
        }
        let stride = sectors + 1;
        for r in 0..rings {
            for s in 0..sectors {
                let a = base + r * stride + s;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                self.indices.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
    }

    /// Flat, upward-facing quad at height `y` covering `x0..x1`, `z0..z1`.
    #[allow(clippy::too_many_arguments)]
    pub fn ground(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, y: f32, color: [f32; 4], uv_scale: f32) {
        let s = if uv_scale > 1e-6 { 1.0 / uv_scale } else { 1.0 };
        let (ux0, uz0, ux1, uz1) = (x0 * s, z0 * s, x1 * s, z1 * s);
        self.quad(
            Vec3::new(x0, y, z1),
            Vec3::new(x1, y, z1),
            Vec3::new(x1, y, z0),
            Vec3::new(x0, y, z0),
            [[ux0, uz1], [ux1, uz1], [ux1, uz0], [ux0, uz0]],
            color,
        );
    }

    /// Flat quad lying on a wall, facing +Y (used for road markings, decals).
    #[allow(clippy::too_many_arguments)]
    pub fn decal(
        &mut self,
        cx: f32,
        cz: f32,
        w: f32,
        d: f32,
        y: f32,
        yaw: f32,
        color: [f32; 4],
    ) {
        let (sn, cs) = yaw.sin_cos();
        let hw = w * 0.5;
        let hd = d * 0.5;
        let rot = |x: f32, z: f32| Vec3::new(cx + x * cs + z * sn, y, cz - x * sn + z * cs);
        self.quad(
            rot(-hw, hd),
            rot(hw, hd),
            rot(hw, -hd),
            rot(-hw, -hd),
            [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            color,
        );
    }

    /// Append another builder, transformed by `m`.
    pub fn append(&mut self, other: &MeshBuilder, m: Mat4) {
        let base = self.verts.len() as u32;
        let nm = m.normal_matrix();
        for v in &other.verts {
            let p = m.transform_point(Vec3::new(v.pos[0], v.pos[1], v.pos[2]));
            let n = Vec3::new(v.normal[0], v.normal[1], v.normal[2]);
            let tn = Vec3::new(
                nm[0] * n.x + nm[3] * n.y + nm[6] * n.z,
                nm[1] * n.x + nm[4] * n.y + nm[7] * n.z,
                nm[2] * n.x + nm[5] * n.y + nm[8] * n.z,
            )
            .norm_or(Vec3::UP);
            self.verts.push(Vertex {
                pos: p.to_array(),
                normal: tn.to_array(),
                uv: v.uv,
                color: v.color,
            });
        }
        for &i in &other.indices {
            self.indices.push(base + i);
        }
    }

    /// Quad transformed by `m` (winding preserved, normal recomputed).
    #[allow(clippy::too_many_arguments)]
    pub fn quad_m(
        &mut self,
        a: Vec3,
        b: Vec3,
        c: Vec3,
        d: Vec3,
        uvs: [[f32; 2]; 4],
        color: [f32; 4],
        m: Mat4,
    ) {
        self.quad(
            m.transform_point(a),
            m.transform_point(b),
            m.transform_point(c),
            m.transform_point(d),
            uvs,
            color,
        );
    }

    /// Axis-aligned box in local space, placed by `m`.
    pub fn box_m(&mut self, min: Vec3, max: Vec3, color: [f32; 4], uv_scale: f32, m: Mat4) {
        let s = if uv_scale > 1e-6 { 1.0 / uv_scale } else { 1.0 };
        let (x0, y0, z0) = (min.x, min.y, min.z);
        let (x1, y1, z1) = (max.x, max.y, max.z);
        let w = (x1 - x0) * s;
        let h = (y1 - y0) * s;
        let d = (z1 - z0) * s;

        let faces: [(Vec3, Vec3, Vec3, Vec3, [[f32; 2]; 4]); 6] = [
            (
                Vec3::new(x0, y0, z1),
                Vec3::new(x1, y0, z1),
                Vec3::new(x1, y1, z1),
                Vec3::new(x0, y1, z1),
                [[0.0, h], [w, h], [w, 0.0], [0.0, 0.0]],
            ),
            (
                Vec3::new(x1, y0, z0),
                Vec3::new(x0, y0, z0),
                Vec3::new(x0, y1, z0),
                Vec3::new(x1, y1, z0),
                [[0.0, h], [w, h], [w, 0.0], [0.0, 0.0]],
            ),
            (
                Vec3::new(x1, y0, z1),
                Vec3::new(x1, y0, z0),
                Vec3::new(x1, y1, z0),
                Vec3::new(x1, y1, z1),
                [[0.0, h], [d, h], [d, 0.0], [0.0, 0.0]],
            ),
            (
                Vec3::new(x0, y0, z0),
                Vec3::new(x0, y0, z1),
                Vec3::new(x0, y1, z1),
                Vec3::new(x0, y1, z0),
                [[0.0, h], [d, h], [d, 0.0], [0.0, 0.0]],
            ),
            (
                Vec3::new(x0, y1, z1),
                Vec3::new(x1, y1, z1),
                Vec3::new(x1, y1, z0),
                Vec3::new(x0, y1, z0),
                [[0.0, d], [w, d], [w, 0.0], [0.0, 0.0]],
            ),
            (
                Vec3::new(x0, y0, z0),
                Vec3::new(x1, y0, z0),
                Vec3::new(x1, y0, z1),
                Vec3::new(x0, y0, z1),
                [[0.0, 0.0], [w, 0.0], [w, d], [0.0, d]],
            ),
        ];
        for (a, b, c, e, uv) in faces {
            self.quad_m(a, b, c, e, uv, color, m);
        }
    }

    /// Unit box: x/z in -0.5..0.5, y in 0..1, placed by `m`.
    pub fn unit_box(&mut self, color: [f32; 4], m: Mat4) {
        self.box_m(
            Vec3::new(-0.5, 0.0, -0.5),
            Vec3::new(0.5, 1.0, 0.5),
            color,
            1.0,
            m,
        );
    }

    /// A square-section beam from `a` to `b` — limbs, gun barrels, rails.
    pub fn beam(&mut self, a: Vec3, b: Vec3, thickness: f32, color: [f32; 4]) {
        let dir = b - a;
        let len = dir.len();
        if len < 1e-5 {
            return;
        }
        let f = dir * (1.0 / len);
        // Build an orthonormal basis around the beam direction.
        let up = if f.y.abs() > 0.95 { Vec3::new(1.0, 0.0, 0.0) } else { Vec3::UP };
        let right = f.cross(up).norm_or(Vec3::new(1.0, 0.0, 0.0));
        let up2 = right.cross(f).norm_or(Vec3::UP);
        let h = thickness * 0.5;
        let corner = |a: f32, b: f32, along: f32| -> Vec3 {
            right * (a * h) + up2 * (b * h) + f * along
        };
        let p0 = a;
        let p1 = b;
        // Four side slabs.
        let sides = [
            (-1.0f32, -1.0f32, 1.0f32, -1.0f32),
            (1.0, -1.0, 1.0, 1.0),
            (1.0, 1.0, -1.0, 1.0),
            (-1.0, 1.0, -1.0, -1.0),
        ];
        for (ax, ay, bx, by) in sides {
            self.quad(
                p0 + corner(ax, ay, 0.0),
                p0 + corner(bx, by, 0.0),
                p1 + corner(bx, by, 0.0),
                p1 + corner(ax, ay, 0.0),
                [[0.0, len], [1.0, len], [1.0, 0.0], [0.0, 0.0]],
                color,
            );
        }
        // End caps.
        let cap = [
            (-1.0f32, -1.0f32),
            (1.0, -1.0),
            (1.0, 1.0),
            (-1.0, 1.0),
        ];
        for (p, flip) in [(p0, false), (p1, true)] {
            let pts: Vec<Vec3> = cap.iter().map(|&(cx, cy)| p + corner(cx, cy, 0.0)).collect();
            if flip {
                self.quad(pts[0], pts[3], pts[2], pts[1], [[0.0, 0.0]; 4], color);
            } else {
                self.quad(pts[0], pts[1], pts[2], pts[3], [[0.0, 0.0]; 4], color);
            }
        }
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        if self.verts.is_empty() {
            return (Vec3::ZERO, Vec3::ZERO);
        }
        let mut lo = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut hi = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        for v in &self.verts {
            lo.x = lo.x.min(v.pos[0]);
            lo.y = lo.y.min(v.pos[1]);
            lo.z = lo.z.min(v.pos[2]);
            hi.x = hi.x.max(v.pos[0]);
            hi.y = hi.y.max(v.pos[1]);
            hi.z = hi.z.max(v.pos[2]);
        }
        (lo, hi)
    }
}

/// One draw-ready geometry bucket.
#[derive(Clone)]
pub struct MeshData {
    pub mat: Mat,
    pub verts: Vec<Vertex>,
    pub indices: Vec<u32>,
}

/// Collects geometry into per-material buckets, with a parallel emissive layer.
#[derive(Default)]
pub struct Batches {
    opaque: Vec<(Mat, MeshBuilder)>,
    emissive: Vec<(Mat, MeshBuilder)>,
}

impl Batches {
    pub fn new() -> Batches {
        Batches { opaque: Vec::new(), emissive: Vec::new() }
    }

    fn bucket(list: &mut Vec<(Mat, MeshBuilder)>, mat: Mat) -> &mut MeshBuilder {
        if let Some(pos) = list.iter().position(|(m, _)| *m == mat) {
            return &mut list[pos].1;
        }
        list.push((mat, MeshBuilder::new()));
        &mut list.last_mut().unwrap().1
    }

    #[inline]
    pub fn get(&mut self, mat: Mat) -> &mut MeshBuilder {
        Self::bucket(&mut self.opaque, mat)
    }

    #[inline]
    pub fn glow(&mut self, mat: Mat) -> &mut MeshBuilder {
        Self::bucket(&mut self.emissive, mat)
    }

    pub fn opaque_total_verts(&self) -> usize {
        self.opaque.iter().map(|(_, b)| b.verts.len()).sum()
    }

    pub fn emissive_total_verts(&self) -> usize {
        self.emissive.iter().map(|(_, b)| b.verts.len()).sum()
    }

    pub fn finish(self) -> (Vec<MeshData>, Vec<MeshData>) {
        let conv = |list: Vec<(Mat, MeshBuilder)>| -> Vec<MeshData> {
            list.into_iter()
                .filter(|(_, b)| !b.is_empty())
                .map(|(mat, b)| MeshData { mat, verts: b.verts, indices: b.indices })
                .collect()
        };
        (conv(self.opaque), conv(self.emissive))
    }
}

/// A reusable prefab (car, pedestrian, prop) as per-material meshes.
#[derive(Clone, Default)]
pub struct Prefab {
    pub parts: Vec<MeshData>,
}

impl Prefab {
    pub fn from_batches(b: Batches) -> Prefab {
        let (opaque, _glow) = b.finish();
        Prefab { parts: opaque }
    }

    pub fn tri_count(&self) -> usize {
        self.parts.iter().map(|p| p.indices.len() / 3).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_has_twelve_triangles_and_outward_normals() {
        let mut mb = MeshBuilder::new();
        mb.box3(Vec3::new(-1.0, 0.0, -1.0), Vec3::new(1.0, 2.0, 1.0), rgba(1.0, 1.0, 1.0), 1.0);
        assert_eq!(mb.tri_count(), 12);
        assert_eq!(mb.vertex_count(), 24);
        // Every normal should point away from the center.
        let c = Vec3::new(0.0, 1.0, 0.0);
        for v in &mb.verts {
            let p = Vec3::new(v.pos[0], v.pos[1], v.pos[2]);
            let n = Vec3::new(v.normal[0], v.normal[1], v.normal[2]);
            let d = p - c;
            assert!(d.dot(n) > 0.0, "normal {n:?} not outward at {p:?}");
        }
    }

    #[test]
    fn cylinder_has_caps_and_sides() {
        let mut mb = MeshBuilder::new();
        mb.cylinder(0.0, 0.0, 1.0, 0.0, 2.0, 8, rgba(1.0, 1.0, 1.0), 1.0, true);
        assert!(mb.tri_count() >= 16);
    }

    #[test]
    fn append_applies_transform() {
        let mut a = MeshBuilder::new();
        a.box3(Vec3::ZERO, Vec3::splat(1.0), rgba(1.0, 1.0, 1.0), 1.0);
        let mut b = MeshBuilder::new();
        b.append(&a, Mat4::translate(Vec3::new(10.0, 0.0, 0.0)));
        assert_eq!(b.vertex_count(), a.vertex_count());
        let (lo, hi) = b.bounds();
        assert!((lo.x - 10.0).abs() < 1e-4);
        assert!((hi.x - 11.0).abs() < 1e-4);
    }

    #[test]
    fn batches_group_by_material() {
        let mut bs = Batches::new();
        bs.get(Mat::Brick).box3(Vec3::ZERO, Vec3::ONE, rgba(1.0, 1.0, 1.0), 1.0);
        bs.get(Mat::Brick).box3(Vec3::ZERO, Vec3::ONE, rgba(1.0, 1.0, 1.0), 1.0);
        bs.get(Mat::Concrete).box3(Vec3::ZERO, Vec3::ONE, rgba(1.0, 1.0, 1.0), 1.0);
        let (opaque, _) = bs.finish();
        assert_eq!(opaque.len(), 2);
        assert_eq!(opaque[0].mat, Mat::Brick);
        assert_eq!(opaque[0].indices.len(), 72);
    }

    #[test]
    fn ground_quad_faces_up() {
        let mut mb = MeshBuilder::new();
        mb.ground(0.0, 0.0, 4.0, 4.0, 0.5, rgba(1.0, 1.0, 1.0), 1.0);
        assert_eq!(mb.tri_count(), 2);
        for v in &mb.verts {
            assert!(v.normal[1] > 0.9, "ground normal not up: {:?}", v.normal);
        }
    }
}
