//! Liberty City geometry generation.
//!
//! One pass over the 64 m block grid emits the whole static world: terrain,
//! roads, lane markings, buildings, props, bridges, the elevated railway, the
//! harbour, the airport and the park. Everything lands in two batch sets —
//! an albedo set and an additive emissive set (lit windows, sodium lamps).

use crate::math::{clamp, Aabb, Vec3};
use crate::mesh::{emissive, rgb8, Batches, MeshBuilder, MeshData};
use crate::rng::Rng;
use crate::texture::{Mat, Texture};

use super::*;

const TINT_WHITE: [f32; 4] = [1.0, 1.0, 1.0, 0.0];

/// Facade texture tiles: 4 windows across, 3 floors down.
const FACADE_U: f32 = 12.8;
const FACADE_V: f32 = 9.6;
/// Building storefront band height.
const STORE_H: f32 = 4.2;

/// A reserved rectangle where normal blocks are not built.
#[derive(Clone, Copy)]
pub struct Region {
    pub x0: f32,
    pub z0: f32,
    pub x1: f32,
    pub z1: f32,
}

impl Region {
    pub fn contains(&self, x: f32, z: f32) -> bool {
        x >= self.x0 && x <= self.x1 && z >= self.z0 && z <= self.z1
    }
    pub fn overlaps_block(&self, bx0: f32, bz0: f32, bx1: f32, bz1: f32) -> bool {
        !(bx1 < self.x0 || bx0 > self.x1 || bz1 < self.z0 || bz0 > self.z1)
    }
}

/// The airport sits on Shoreside Vale's southern end.
pub const AIRPORT: Region = Region { x0: -384.0, z0: 128.0, x1: -256.0, z1: 384.0 };
/// The park in central Staunton.
pub const PARK: Region = Region { x0: -64.0, z0: -64.0, x1: 64.0, z1: 64.0 };
/// The construction site on Portland.
pub const CONSTRUCTION: Region = Region { x0: 192.0, z0: -128.0, x1: 256.0, z1: -64.0 };

struct Gen {
    batches: Batches,
    colliders: Vec<Aabb>,
    radar: Texture,
    landmark_count: usize,
}

impl Gen {
    fn new() -> Gen {
        let mut radar = Texture::new(512, 512);
        // Start with water everywhere.
        for y in 0..512 {
            for x in 0..512 {
                radar.set(x, y, crate::texture::pal::WATER);
            }
        }
        Gen {
            batches: Batches::new(),
            colliders: Vec::new(),
            radar,
            landmark_count: 0,
        }
    }

    #[inline]
    fn mat(&mut self, m: Mat) -> &mut MeshBuilder {
        self.batches.get(m)
    }

    #[inline]
    fn glow(&mut self, m: Mat) -> &mut MeshBuilder {
        self.batches.glow(m)
    }

    fn solid(&mut self, min: Vec3, max: Vec3) {
        self.colliders.push(Aabb::from_min_max(min, max));
    }

    /// World → radar pixel.
    #[inline]
    fn radar_px(&self, x: f32, z: f32) -> (i32, i32) {
        let s = 512.0 / (WORLD_HALF * 2.0);
        (
            clamp((x + WORLD_HALF) * s, 0.0, 511.0) as i32,
            clamp((z + WORLD_HALF) * s, 0.0, 511.0) as i32,
        )
    }

    fn radar_rect(&mut self, x0: f32, z0: f32, x1: f32, z1: f32, c: [f32; 4]) {
        let (px0, pz0) = self.radar_px(x0, z0);
        let (px1, pz1) = self.radar_px(x1, z1);
        let col = [c[0], c[1], c[2]];
        for y in pz0..=pz1.max(pz0) {
            for x in px0..=px1.max(px0) {
                self.radar.set(x as u32, y as u32, col);
            }
        }
    }

    /// Albedo facade wall quad, CCW from outside, with matching emissive copy.
    #[allow(clippy::too_many_arguments)]
    fn wall(&mut self, a: (f32, f32), b: (f32, f32), y0: f32, y1: f32, mat: Mat, tint: [f32; 4], u_scale: f32, v_scale: f32) {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let u1 = len / u_scale;
        let v0 = y1 / v_scale;
        let uvs = [[0.0, v0], [u1, v0], [u1, 0.0], [0.0, 0.0]];
        let p0 = Vec3::new(a.0, y0, a.1);
        let p1 = Vec3::new(b.0, y0, b.1);
        let p2 = Vec3::new(b.0, y1, b.1);
        let p3 = Vec3::new(a.0, y1, a.1);
        self.mat(mat).quad(p0, p1, p2, p3, uvs, tint);
        // Emissive twin: only window pixels light up, the mask does the rest.
        self.glow(mat).quad(p0, p1, p2, p3, uvs, TINT_WHITE);
    }

    fn emit(self) -> (Vec<MeshData>, Vec<MeshData>) {
        self.batches.finish()
    }
}

// ---------------------------------------------------------------------------
// Terrain
// ---------------------------------------------------------------------------

fn is_reserved(x: f32, z: f32) -> bool {
    AIRPORT.contains(x, z) || PARK.contains(x, z) || CONSTRUCTION.contains(x, z)
}

fn build_terrain(g: &mut Gen) {
    // --- ocean + channels ------------------------------------------------
    let w = g.mat(Mat::Water);
    w.ground(-1400.0, -1400.0, 1400.0, 1400.0, -0.55, TINT_WHITE, 26.0);
    // Channel floors are part of the ocean plane, so nothing else is needed.

    // Radar: land mass rectangles.
    let land_rects = [
        (-WORLD_HALF, -WORLD_HALF, WATER_A.0, WORLD_HALF),
        (WATER_A.1, -WORLD_HALF, WATER_B.0, WORLD_HALF),
        (WATER_B.1, -WORLD_HALF, WORLD_HALF, WORLD_HALF),
    ];
    for (x0, z0, x1, z1) in land_rects {
        g.radar_rect(x0, z0, x1, z1, rgb8(0x3A, 0x3B, 0x3D));
        let r = g.mat(Mat::Asphalt);
        r.ground(x0, z0, x1, z1, 0.0, TINT_WHITE, 9.0);
    }

    // --- sidewalks (one slab per land block) -----------------------------
    for j in GRID_MIN..GRID_MAX {
        for i in GRID_MIN..GRID_MAX {
            let (x0, z0, x1, z1) = block_rect(i, j);
            let cx = (x0 + x1) * 0.5;
            let cz = (z0 + z1) * 0.5;
            if is_water(cx, cz) {
                continue;
            }
            // Outer ring: road edge to building line.
            let sx0 = road_x(i) + ROAD_W * 0.5;
            let sx1 = road_x(i + 1) - ROAD_W * 0.5;
            let sz0 = road_z(j) + ROAD_W * 0.5;
            let sz1 = road_z(j + 1) - ROAD_W * 0.5;
            g.mat(Mat::Sidewalk).ground(sx0, sz0, sx1, sz1, 0.14, TINT_WHITE, 4.0);
            // Raise the kerb: a thin skirt around the slab so it reads as a step.
            let k = 0.14;
            let kerb = rgb8(0x8E, 0x8B, 0x84);
            g.mat(Mat::Plain).quad(
                Vec3::new(sx0, 0.0, sz1),
                Vec3::new(sx1, 0.0, sz1),
                Vec3::new(sx1, k, sz1),
                Vec3::new(sx0, k, sz1),
                [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                kerb,
            );
            g.mat(Mat::Plain).quad(
                Vec3::new(sx1, 0.0, sz0),
                Vec3::new(sx0, 0.0, sz0),
                Vec3::new(sx0, k, sz0),
                Vec3::new(sx1, k, sz0),
                [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                kerb,
            );
            g.mat(Mat::Plain).quad(
                Vec3::new(sx1, 0.0, sz1),
                Vec3::new(sx1, 0.0, sz0),
                Vec3::new(sx1, k, sz0),
                Vec3::new(sx1, k, sz1),
                [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                kerb,
            );
            g.mat(Mat::Plain).quad(
                Vec3::new(sx0, 0.0, sz0),
                Vec3::new(sx0, 0.0, sz1),
                Vec3::new(sx0, k, sz1),
                Vec3::new(sx0, k, sz0),
                [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                kerb,
            );
        }
    }

    build_roads(g);
}

/// Road surfaces, intersections, zebra crossings and lane paint.
fn build_roads(g: &mut Gen) {
    let hw = ROAD_W * 0.5;
    let road_paint = rgb8(0xC8, 0xA8, 0x30); // worn yellow centre line
    let white_paint = rgb8(0xC6, 0xC4, 0xBC);

    for j in GRID_MIN..=GRID_MAX {
        for i in GRID_MIN..=GRID_MAX {
            if !node_ok(i, j) {
                continue;
            }
            let cx = road_x(i);
            let cz = road_z(j);

            // Intersection box.
            g.mat(Mat::Asphalt).ground(cx - hw, cz - hw, cx + hw, cz + hw, 0.0, TINT_WHITE, 9.0);
            g.radar_rect(cx - hw, cz - hw, cx + hw, cz + hw, rgb8(0x52, 0x52, 0x54));

            // Zebra crossings on each approach that has a road.
            for &(di, dj) in [(0i32, -1i32), (1, 0), (0, 1), (-1, 0)].iter() {
                if !edge_ok(i, j, i + di, j + dj) {
                    continue;
                }
                // Stripes sit just outside the intersection box and span the
                // approach, perpendicular to the direction of travel.
                for s in 0..4 {
                    let off = -3.9 + s as f32 * 2.6;
                    if di == 0 {
                        let zc = cz + dj as f32 * (hw + 2.4);
                        g.mat(Mat::Plain).decal(cx + off, zc, 1.5, 4.4, 0.018, 0.0, white_paint);
                    } else {
                        let xc = cx + di as f32 * (hw + 2.4);
                        g.mat(Mat::Plain).decal(xc, cz + off, 4.4, 1.5, 0.018, 0.0, white_paint);
                    }
                }
            }
        }
    }

    // Centre lines along each road segment.
    for j in GRID_MIN..=GRID_MAX {
        for i in GRID_MIN..=GRID_MAX {
            if !node_ok(i, j) {
                continue;
            }
            let cx = road_x(i);
            let cz = road_z(j);
            // East arm
            if edge_ok(i, j, i + 1, j) {
                let x0 = cx + hw;
                let x1 = cx + CELL - hw;
                g.mat(Mat::Plain).ground(x0, cz - 0.28, x1, cz - 0.06, 0.02, road_paint, 1.0);
                g.mat(Mat::Plain).ground(x0, cz + 0.06, x1, cz + 0.28, 0.02, road_paint, 1.0);
                // Dashed lane divider.
                let mut x = x0 + 2.0;
                while x < x1 - 3.0 {
                    g.mat(Mat::Plain).ground(x, cz - 6.4, x + 2.4, cz - 6.15, 0.02, white_paint, 1.0);
                    x += 7.0;
                }
            }
            // South arm
            if edge_ok(i, j, i, j + 1) {
                let z0 = cz + hw;
                let z1 = cz + CELL - hw;
                g.mat(Mat::Plain).ground(cx - 0.28, z0, cx - 0.06, z1, 0.02, road_paint, 1.0);
                g.mat(Mat::Plain).ground(cx + 0.06, z0, cx + 0.28, z1, 0.02, road_paint, 1.0);
            }
        }
    }

    // Road surfaces between intersections (connectors).
    for j in GRID_MIN..GRID_MAX {
        for i in GRID_MIN..GRID_MAX {
            let cx = road_x(i);
            let cz = road_z(j);
            // Vertical connector at x = cx between z and z+CELL
            if edge_ok(i, j, i, j + 1) {
                g.mat(Mat::Asphalt).ground(cx - hw, cz + hw, cx + hw, cz + CELL - hw, 0.0, TINT_WHITE, 9.0);
                g.radar_rect(cx - hw, cz + hw, cx + hw, cz + CELL - hw, rgb8(0x52, 0x52, 0x54));
            }
            // Horizontal connector at z = cz between x and x+CELL
            if edge_ok(i, j, i + 1, j) {
                g.mat(Mat::Asphalt).ground(cx + hw, cz - hw, cx + CELL - hw, cz + hw, 0.0, TINT_WHITE, 9.0);
                g.radar_rect(cx + hw, cz - hw, cx + CELL - hw, cz + hw, rgb8(0x52, 0x52, 0x54));
            }
        }
    }
}


// ---------------------------------------------------------------------------
// Buildings
// ---------------------------------------------------------------------------

fn facade_for(district: District, rng: &mut Rng) -> Mat {
    match district {
        District::Portland => {
            // Mostly red/brown brick with a few concrete warehouses.
            if rng.chance(0.72) {
                *rng.pick(&[Mat::FacadeA, Mat::FacadeC, Mat::FacadeE])
            } else {
                Mat::FacadeB
            }
        }
        District::Staunton => {
            if rng.chance(0.5) {
                *rng.pick(&[Mat::FacadeB, Mat::FacadeD])
            } else {
                *rng.pick(&[Mat::FacadeA, Mat::FacadeC])
            }
        }
        _ => {
            if rng.chance(0.6) {
                *rng.pick(&[Mat::FacadeB, Mat::FacadeD])
            } else {
                Mat::FacadeC
            }
        }
    }
}

fn height_range(district: District, x: f32, z: f32, rng: &mut Rng) -> f32 {
    match district {
        District::Staunton => {
            // Skyscrapers cluster near the middle of the island.
            let core = 1.0 - clamp(((x - 0.0f32).abs() / 150.0).max((z - 0.0f32).abs() / 220.0), 0.0, 1.0);
            let base = 14.0 + core * 46.0;
            rng.range(base, base + 34.0)
        }
        District::Portland => rng.range(12.0, 30.0),
        _ => rng.range(7.0, 16.0),
    }
}

/// A single building: storefront band, tiled facade walls, parapet, roof clutter.
#[allow(clippy::too_many_arguments)]
fn add_building(g: &mut Gen, x0: f32, z0: f32, x1: f32, z1: f32, height: f32, facade: Mat, district: District, rng: &mut Rng) {
    // Snap the height to whole floors so windows line up with the roofline.
    let floors = (height / 3.2).max(1.0).round();
    let h = floors * 3.2;

    let tint = match district {
        District::Portland => [1.0, 1.0, 1.0, 0.0],
        District::Staunton => [0.97, 0.97, 1.0, 0.0],
        _ => [1.0, 0.99, 0.96, 0.0],
    };
    let _ = tint;

    // Walls: bottom band is a storefront/plinth, above that the tiled facade.
    let plinth = STORE_H.min(h * 0.5);
    let body_color = match facade {
        Mat::FacadeA | Mat::FacadeC | Mat::FacadeE => rgb8(0xA8, 0x8E, 0x80),
        _ => rgb8(0xA0, 0x9E, 0x98),
    };

    let corners = [
        ((x0, z1), (x1, z1)), // +Z face
        ((x1, z0), (x0, z0)), // -Z face
        ((x1, z1), (x1, z0)), // +X face
        ((x0, z0), (x0, z1)), // -X face
    ];

    for (a, b) in corners {
        // Storefront / plinth band.
        g.mat(Mat::Concrete).quad(
            Vec3::new(a.0, 0.0, a.1),
            Vec3::new(b.0, 0.0, b.1),
            Vec3::new(b.0, plinth, b.1),
            Vec3::new(a.0, plinth, a.1),
            [[0.0, plinth / 4.0], [((b.0 - a.0).abs() + (b.1 - a.1).abs()) / 4.0, plinth / 4.0], [((b.0 - a.0).abs() + (b.1 - a.1).abs()) / 4.0, 0.0], [0.0, 0.0]],
            body_color,
        );
        // Tiled facade above the plinth.
        g.wall(a, b, plinth, h, facade, TINT_WHITE, FACADE_U, FACADE_V);
    }

    // Parapet: a low rim around the roof so the silhouette is not a bare box.
    let p = 0.55;
    let ph = 0.75;
    let rim = rgb8(0x74, 0x72, 0x6C);
    g.mat(Mat::Plain).box3(Vec3::new(x0 - p, h, z0 - p), Vec3::new(x1 + p, h + ph, z0), rim, 2.0);
    g.mat(Mat::Plain).box3(Vec3::new(x0 - p, h, z1), Vec3::new(x1 + p, h + ph, z1 + p), rim, 2.0);
    g.mat(Mat::Plain).box3(Vec3::new(x0 - p, h, z0 - p), Vec3::new(x0, h + ph, z1 + p), rim, 2.0);
    g.mat(Mat::Plain).box3(Vec3::new(x1, h, z0 - p), Vec3::new(x1 + p, h + ph, z1 + p), rim, 2.0);

    // Roof deck.
    g.mat(Mat::Roof).ground(x0, z0, x1, z1, h, TINT_WHITE, 6.0);

    // Roof clutter: water tanks, vents, antenna masts.
    let cx = (x0 + x1) * 0.5;
    let cz = (z0 + z1) * 0.5;
    let bw = x1 - x0;
    let bd = z1 - z0;
    if rng.chance(0.55) && bw > 9.0 && bd > 9.0 {
        let tx = cx + rng.range(-bw * 0.25, bw * 0.25);
        let tz = cz + rng.range(-bd * 0.25, bd * 0.25);
        // Classic wooden rooftop water tank on legs.
        let leg = 1.6;
        for (ox, oz) in [(-1.1, -1.1), (1.1, -1.1), (-1.1, 1.1), (1.1, 1.1)] {
            g.mat(Mat::Wood).box3(
                Vec3::new(tx + ox - 0.12, h, tz + oz - 0.12),
                Vec3::new(tx + ox + 0.12, h + leg, tz + oz + 0.12),
                rgb8(0x50, 0x3A, 0x28),
                1.0,
            );
        }
        g.mat(Mat::Wood).cylinder(tx, tz, 1.55, h + leg, h + leg + 3.0, 10, rgb8(0x6A, 0x52, 0x38), 1.6, false);
        g.mat(Mat::Plain).cylinder(tx, tz, 1.75, h + leg + 3.0, h + leg + 3.7, 10, rgb8(0x44, 0x46, 0x4A), 1.2, true);
    }
    if rng.chance(0.7) {
        // Vent boxes.
        for _ in 0..rng.range_i(1, 3) {
            let vx = cx + rng.range(-bw * 0.3, bw * 0.3);
            let vz = cz + rng.range(-bd * 0.3, bd * 0.3);
            let s = rng.range(0.7, 1.4);
            g.mat(Mat::Metal).box3(
                Vec3::new(vx - s, h, vz - s),
                Vec3::new(vx + s, h + s * 0.9, vz + s),
                rgb8(0x84, 0x86, 0x8A),
                2.0,
            );
        }
    }
    if height > 26.0 && rng.chance(0.6) {
        let mast = rng.range(4.0, 9.0);
        g.mat(Mat::Metal).box3(
            Vec3::new(cx - 0.12, h, cz - 0.12),
            Vec3::new(cx + 0.12, h + mast, cz + 0.12),
            rgb8(0x7A, 0x7C, 0x80),
            1.0,
        );
        // Red aviation beacon.
        g.glow(Mat::Plain).sphere(cx, h + mast + 0.2, cz, 0.34, 4, 6, emissive(1.0, 0.18, 0.12));
    }

    // Fire escape on brick walk-ups — the signature GTA III detail.
    if matches!(facade, Mat::FacadeA | Mat::FacadeC | Mat::FacadeE) && floors >= 3.0 && rng.chance(0.6) {
        let on_z = rng.chance(0.5);
        let level = rng.range(0.35, 0.65);
        let iron = rgb8(0x2E, 0x30, 0x33);
        let mut f = 2;
        while f < floors as i32 {
            let y = f as f32 * 3.2;
            if on_z {
                let fx = x0 + bw * level;
                g.mat(Mat::Metal).box3(Vec3::new(fx - 2.0, y - 0.12, z0 - 1.35), Vec3::new(fx + 2.0, y, z0), iron, 1.4);
                // Railing.
                g.mat(Mat::Metal).box3(Vec3::new(fx - 2.0, y, z0 - 1.35), Vec3::new(fx + 2.0, y + 1.0, z0 - 1.27), iron, 1.4);
            } else {
                let fz = z0 + bd * level;
                g.mat(Mat::Metal).box3(Vec3::new(x1, y - 0.12, fz - 2.0), Vec3::new(x1 + 1.35, y, fz + 2.0), iron, 1.4);
                g.mat(Mat::Metal).box3(Vec3::new(x1 + 1.27, y, fz - 2.0), Vec3::new(x1 + 1.35, y + 1.0, fz + 2.0), iron, 1.4);
            }
            f += 1;
        }
    }

    // Awning over some storefronts.
    if rng.chance(0.35) {
        let awnings = [
            rgb8(0x8A, 0x2E, 0x2A),
            rgb8(0x2E, 0x5A, 0x3A),
            rgb8(0x3A, 0x40, 0x6A),
            rgb8(0x7A, 0x68, 0x30),
        ];
        let aw = *rng.pick(&awnings);
        let side = rng.range_i(0, 3);
        let over = 1.5;
        match side {
            0 => g.mat(Mat::Plain).box3(Vec3::new(x0, STORE_H - 0.5, z1), Vec3::new(x1, STORE_H, z1 + over), aw, 1.0),
            1 => g.mat(Mat::Plain).box3(Vec3::new(x0, STORE_H - 0.5, z0 - over), Vec3::new(x1, STORE_H, z0), aw, 1.0),
            2 => g.mat(Mat::Plain).box3(Vec3::new(x1, STORE_H - 0.5, z0), Vec3::new(x1 + over, STORE_H, z1), aw, 1.0),
            _ => g.mat(Mat::Plain).box3(Vec3::new(x0 - over, STORE_H - 0.5, z0), Vec3::new(x0, STORE_H, z1), aw, 1.0),
        };
    }

    g.solid(Vec3::new(x0, 0.0, z0), Vec3::new(x1, h, z1));
    g.radar_rect(x0, z0, x1, z1, rgb8(0x8A, 0x7E, 0x6A));
}

/// A glass office tower on a concrete podium.
fn add_tower(g: &mut Gen, x0: f32, z0: f32, x1: f32, z1: f32, height: f32, rng: &mut Rng) {
    let floors = (height / 3.6).max(3.0).round();
    let h = floors * 3.6;

    // Podium.
    let pod_h = 4.4;
    g.mat(Mat::Concrete).box3(Vec3::new(x0 - 0.6, 0.0, z0 - 0.6), Vec3::new(x1 + 0.6, pod_h, z1 + 0.6), rgb8(0x94, 0x92, 0x8E), 3.0);

    // Glass shaft, inset from the podium.
    let ix0 = x0 + 1.4;
    let ix1 = x1 - 1.4;
    let iz0 = z0 + 1.4;
    let iz1 = z1 - 1.4;
    let tint = rgb8(0xC8, 0xD2, 0xDC);
    let u_scale = 9.0;
    let v_scale = 3.6 * 8.0 / 8.0 * 8.0 / 8.0; // one tile == 8 floors
    let v_scale = 28.8f32.max(v_scale);
    let corners = [
        ((ix0, iz1), (ix1, iz1)),
        ((ix1, iz0), (ix0, iz0)),
        ((ix1, iz1), (ix1, iz0)),
        ((ix0, iz0), (ix0, iz1)),
    ];
    for (a, b) in corners {
        let len = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt();
        let uvs = [[0.0, h / v_scale], [len / u_scale, h / v_scale], [len / u_scale, 0.0], [0.0, 0.0]];
        let p0 = Vec3::new(a.0, pod_h, a.1);
        let p1 = Vec3::new(b.0, pod_h, b.1);
        let p2 = Vec3::new(b.0, h, b.1);
        let p3 = Vec3::new(a.0, h, a.1);
        g.mat(Mat::Glass).quad(p0, p1, p2, p3, uvs, tint);
    }
    // Roof cap + mechanical floor.
    g.mat(Mat::Metal).box3(Vec3::new(ix0, h, iz0), Vec3::new(ix1, h + 1.2, iz1), rgb8(0x6A, 0x6E, 0x74), 3.0);
    let mw = (ix1 - ix0) * 0.4;
    g.mat(Mat::Concrete).box3(
        Vec3::new((ix0 + ix1) * 0.5 - mw * 0.5, h + 1.2, (iz0 + iz1) * 0.5 - mw * 0.5),
        Vec3::new((ix0 + ix1) * 0.5 + mw * 0.5, h + 4.2, (iz0 + iz1) * 0.5 + mw * 0.5),
        rgb8(0x7E, 0x7C, 0x78),
        3.0,
    );
    // Antenna with beacon.
    let mast = rng.range(6.0, 13.0);
    let cx = (ix0 + ix1) * 0.5;
    let cz = (iz0 + iz1) * 0.5;
    g.mat(Mat::Metal).box3(Vec3::new(cx - 0.15, h + 4.2, cz - 0.15), Vec3::new(cx + 0.15, h + 4.2 + mast, cz + 0.15), rgb8(0x78, 0x7A, 0x7E), 1.0);
    g.glow(Mat::Plain).sphere(cx, h + 4.2 + mast + 0.25, cz, 0.4, 4, 6, emissive(1.0, 0.16, 0.1));

    g.solid(Vec3::new(x0 - 0.6, 0.0, z0 - 0.6), Vec3::new(x1 + 0.6, h, z1 + 0.6));
    g.radar_rect(x0, z0, x1, z1, rgb8(0x6E, 0x76, 0x82));

    // Lit window bands so towers glow at night.
    let mut f = 1;
    while f < floors as i32 {
        let y = pod_h + f as f32 * 3.6;
        if rng.chance(0.55) {
            let band = rgb8(0xFF, 0xE2, 0xB0);
            let c = emissive(band[0], band[1], band[2]);
            g.glow(Mat::Plain).box3(Vec3::new(ix0 + 0.2, y + 1.1, iz0 + 0.2), Vec3::new(ix1 - 0.2, y + 1.9, iz1 - 0.2), c, 1.0);
        }
        f += 1;
    }
}

/// Fill a block with one or more buildings.
fn build_block(g: &mut Gen, i: i32, j: i32, rng: &mut Rng) {
    let (x0, z0, x1, z1) = block_rect(i, j);
    let cx = (x0 + x1) * 0.5;
    let cz = (z0 + z1) * 0.5;
    if is_water(cx, cz) || is_reserved(cx, cz) {
        return;
    }
    let district = district_at(cx, cz);

    // Split the block into 1, 2 or 4 lots.
    let split = match district {
        District::Staunton => rng.range_i(1, 2),
        _ => rng.range_i(1, 2),
    };
    let mut lots: Vec<(f32, f32, f32, f32)> = Vec::new();
    let gap = 1.6;
    if split == 1 {
        lots.push((x0, z0, x1, z1));
    } else if rng.chance(0.5) {
        let cut = cx + rng.range(-6.0, 6.0);
        lots.push((x0, z0, cut - gap * 0.5, z1));
        lots.push((cut + gap * 0.5, z0, x1, z1));
    } else {
        let cut = cz + rng.range(-6.0, 6.0);
        lots.push((x0, z0, x1, cut - gap * 0.5));
        lots.push((x0, cut + gap * 0.5, x1, z1));
    }

    for (lx0, lz0, lx1, lz1) in lots {
        // Inset a little so buildings do not touch the kerb.
        let m = 1.2;
        let (bx0, bz0, bx1, bz1) = (lx0 + m, lz0 + m, lx1 - m, lz1 - m);
        if bx1 - bx0 < 6.0 || bz1 - bz0 < 6.0 {
            continue;
        }
        let h = height_range(district, cx, cz, rng);
        if district == District::Staunton && h > 42.0 && rng.chance(0.7) {
            add_tower(g, bx0, bz0, bx1, bz1, h, rng);
        } else {
            let facade = facade_for(district, rng);
            add_building(g, bx0, bz0, bx1, bz1, h, facade, district, rng);
        }
        g.landmark_count += 0;
    }
}

// ---------------------------------------------------------------------------
// Props
// ---------------------------------------------------------------------------

fn add_street_lamp(g: &mut Gen, x: f32, z: f32, dir: u8) {
    add_street_lamp_at(g, x, z, dir, 0.0);
}

/// Street lamp standing on a surface at height `base_y` (0 on the street, the
/// deck height on a bridge).
fn add_street_lamp_at(g: &mut Gen, x: f32, z: f32, dir: u8, base_y: f32) {
    // Pole on the kerb, arm reaching over the road.
    let (dx, dz) = match dir {
        0 => (0.0, -1.0),
        1 => (1.0, 0.0),
        2 => (0.0, 1.0),
        _ => (-1.0, 0.0),
    };
    let pole = rgb8(0x4A, 0x4C, 0x4F);
    let h = 7.4;
    let y0 = base_y;
    g.mat(Mat::Metal).cylinder(x, z, 0.13, y0, y0 + h, 6, pole, 1.0, false);
    g.mat(Mat::Metal).box3(
        Vec3::new(x - 0.09 + dx * 1.2, y0 + h - 0.12, z - 0.09 + dz * 1.2),
        Vec3::new(x + 0.09 + dx * 1.2, y0 + h + 0.06, z + 0.09 + dz * 1.2),
        pole,
        1.0,
    );
    // Lampshade.
    let lx = x + dx * 2.3;
    let lz = z + dz * 2.3;
    g.mat(Mat::Metal).box3(
        Vec3::new(lx - 0.42, y0 + h + 0.06, lz - 0.42),
        Vec3::new(lx + 0.42, y0 + h + 0.34, lz + 0.42),
        rgb8(0x54, 0x56, 0x58),
        1.0,
    );
    // Sodium glow — GTA III's signature orange pools of light at night.
    g.glow(Mat::Plain).box3(
        Vec3::new(lx - 0.34, y0 + h - 0.06, lz - 0.34),
        Vec3::new(lx + 0.34, y0 + h + 0.06, lz + 0.34),
        emissive(1.0, 0.62, 0.24),
        1.0,
    );
}

fn add_traffic_light(g: &mut Gen, x: f32, z: f32, yaw: f32) {
    let pole = rgb8(0x3E, 0x40, 0x43);
    g.mat(Mat::Metal).cylinder(x, z, 0.11, 0.0, 5.6, 6, pole, 1.0, false);
    // Horizontal arm + signal head.
    let (s, c) = yaw.sin_cos();
    let ax = x + s * 2.0;
    let az = z + c * 2.0;
    g.mat(Mat::Metal).box3(
        Vec3::new(ax.min(x) - 0.1, 5.3, az.min(z) - 0.1),
        Vec3::new(ax.max(x) + 0.1, 5.5, az.max(z) + 0.1),
        pole,
        1.0,
    );
    g.mat(Mat::Metal).box3(
        Vec3::new(ax - 0.22, 4.5, az - 0.22),
        Vec3::new(ax + 0.22, 5.5, az + 0.22),
        rgb8(0x2A, 0x2C, 0x2E),
        1.0,
    );
    // Red lamp lit (additive so it glows at night).
    g.glow(Mat::Plain).sphere(ax, 5.15, az, 0.16, 4, 6, emissive(1.0, 0.16, 0.12));
}

fn add_hydrant(g: &mut Gen, x: f32, z: f32) {
    let red = rgb8(0xA8, 0x2E, 0x28);
    g.mat(Mat::Plain).cylinder(x, z, 0.16, 0.0, 0.62, 8, red, 1.0, true);
    g.mat(Mat::Plain).cylinder(x, z, 0.22, 0.62, 0.78, 8, red, 1.0, true);
}

fn add_trash_can(g: &mut Gen, x: f32, z: f32) {
    g.mat(Mat::Metal).cylinder(x, z, 0.34, 0.0, 0.92, 8, rgb8(0x44, 0x50, 0x46), 1.0, true);
}

fn add_bench(g: &mut Gen, x: f32, z: f32, yaw: f32) {
    let wood = rgb8(0x6A, 0x4F, 0x34);
    let iron = rgb8(0x2E, 0x30, 0x33);
    let (s, c) = yaw.sin_cos();
    let place = |mb: &mut MeshBuilder, ox: f32, oy: f32, oz: f32, w: f32, h: f32, d: f32, col: [f32; 4]| {
        // Axis-aligned box rotated by yaw around its own centre.
        let cx = x + ox * c + oz * s;
        let cz = z - ox * s + oz * c;
        let (hw, hd) = if s.abs() > 0.5 { (d * 0.5, w * 0.5) } else { (w * 0.5, d * 0.5) };
        mb.box3(Vec3::new(cx - hw, oy, cz - hd), Vec3::new(cx + hw, oy + h, cz + hd), col, 1.0);
    };
    place(g.mat(Mat::Wood), 0.0, 0.45, 0.0, 1.9, 0.12, 0.55, wood);
    place(g.mat(Mat::Wood), 0.0, 0.6, 0.28, 1.9, 0.5, 0.12, wood);
    place(g.mat(Mat::Metal), -0.8, 0.0, 0.0, 0.12, 0.45, 0.55, iron);
    place(g.mat(Mat::Metal), 0.8, 0.0, 0.0, 0.12, 0.45, 0.55, iron);
}

fn add_tree(g: &mut Gen, x: f32, z: f32, rng: &mut Rng) {
    let trunk = rgb8(0x4A, 0x3A, 0x28);
    let th = rng.range(2.2, 3.4);
    g.mat(Mat::Wood).cylinder(x, z, 0.2, 0.0, th, 6, trunk, 1.0, false);
    let leaf = [
        rgb8(0x33, 0x48, 0x2A),
        rgb8(0x3C, 0x52, 0x30),
        rgb8(0x2C, 0x40, 0x26),
    ];
    let c = *rng.pick(&leaf);
    for k in 0..3 {
        let r = rng.range(1.5, 2.4) * (1.0 - k as f32 * 0.2);
        let y = th + 0.6 + k as f32 * rng.range(0.9, 1.4);
        g.mat(Mat::Grass).sphere(x + rng.range(-0.5, 0.5), y, z + rng.range(-0.5, 0.5), r, 5, 7, c);
    }
    g.solid(Vec3::new(x - 0.3, 0.0, z - 0.3), Vec3::new(x + 0.3, th, z + 0.3));
}

fn add_billboard(g: &mut Gen, x: f32, z: f32, yaw: f32, rng: &mut Rng) {
    let (s, c) = yaw.sin_cos();
    let w = 6.4;
    let h = 3.2;
    let top = 8.0;
    // Two posts.
    for side in [-1.0f32, 1.0] {
        let px = x + side * (w * 0.35) * c;
        let pz = z - side * (w * 0.35) * s;
        g.mat(Mat::Metal).box3(
            Vec3::new(px - 0.16, 0.0, pz - 0.16),
            Vec3::new(px + 0.16, top, pz + 0.16),
            rgb8(0x4C, 0x4E, 0x51),
            1.0,
        );
    }
    // Panel, facing the yaw direction.
    let panels = [
        rgb8(0xB8, 0x34, 0x2A),
        rgb8(0x2A, 0x6A, 0x9A),
        rgb8(0xC8, 0x9A, 0x2A),
        rgb8(0x2E, 0x2E, 0x34),
    ];
    let panel = *rng.pick(&panels);
    let hw = if s.abs() > 0.5 { 0.12 } else { w * 0.5 };
    let hd = if s.abs() > 0.5 { w * 0.5 } else { 0.12 };
    g.mat(Mat::Plain).box3(
        Vec3::new(x - hw, top - h, z - hd),
        Vec3::new(x + hw, top, z + hd),
        panel,
        1.0,
    );
    // Lit strip on the panel so billboards glow after dark.
    g.glow(Mat::Plain).box3(
        Vec3::new(x - hw * 0.9, top - h + 0.5, z - hd * 0.9),
        Vec3::new(x + hw * 0.9, top - 0.5, z + hd * 0.9),
        emissive(0.95, 0.72, 0.42),
        1.0,
    );
    g.solid(Vec3::new(x - hw, 0.0, z - hd), Vec3::new(x + hw, top, z + hd));
}

fn build_props(g: &mut Gen, rng: &mut Rng) {
    let hw = ROAD_W * 0.5;
    for j in GRID_MIN..=GRID_MAX {
        for i in GRID_MIN..=GRID_MAX {
            if !node_ok(i, j) {
                continue;
            }
            let cx = road_x(i);
            let cz = road_z(j);

            // Traffic lights on two corners of every intersection.
            if (i + j) % 2 == 0 {
                add_traffic_light(g, cx - hw - 1.2, cz - hw - 1.2, 0.5);
                add_traffic_light(g, cx + hw + 1.2, cz + hw + 1.2, -2.6);
            }

            // Street lamps along each road arm that exists.
            for (di, dj, dir) in [(0i32, 1i32, 0u8), (1, 0, 1), (0, -1, 2), (-1, 0, 3)] {
                if !edge_ok(i, j, i + di, j + dj) {
                    continue;
                }
                // Lamps on alternating sides so they do not clutter the kerb.
                let (lx, lz) = match dir {
                    0 => (cx - hw - 1.0, cz + CELL * 0.5),
                    1 => (cx + CELL * 0.5, cz - hw - 1.0),
                    2 => (cx + hw + 1.0, cz - CELL * 0.5),
                    _ => (cx - CELL * 0.5, cz + hw + 1.0),
                };
                add_street_lamp(g, lx, lz, dir);

                // Sidewalk furniture.
                if rng.chance(0.4) {
                    let k = 0.5;
                    add_hydrant(g, lx + di as f32 * k - 2.0, lz + dj as f32 * k);
                }
                if rng.chance(0.35) {
                    add_trash_can(g, lx - di as f32 * 2.0, lz + dj as f32 * 2.0);
                }
                if rng.chance(0.18) {
                    add_bench(g, lx + dj as f32 * 2.5, lz - di as f32 * 2.5, 0.0);
                }
                if rng.chance(0.07) {
                    add_billboard(g, lx + di as f32 * 6.0, lz + dj as f32 * 6.0, dir as f32 * core::f32::consts::FRAC_PI_2, rng);
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Bridges, elevated railway, harbour, airport, park, construction site
// ---------------------------------------------------------------------------

fn build_bridges(g: &mut Gen) {
    let deck_col = rgb8(0xA6, 0xA2, 0x9A);
    let steel = rgb8(0x6A, 0x6E, 0x74);
    let truss = rgb8(0x7A, 0x4A, 0x38); // rusted Callahan-bridge red

    for &bz in BRIDGE_Z.iter() {
        for (x0, x1) in [(WATER_A.0 - 6.0, WATER_A.1 + 6.0), (WATER_B.0 - 6.0, WATER_B.1 + 6.0)] {
            let seg = 24;
            for k in 0..seg {
                let t0 = k as f32 / seg as f32;
                let t1 = (k + 1) as f32 / seg as f32;
                let xa = x0 + (x1 - x0) * t0;
                let xb = x0 + (x1 - x0) * t1;
                let ha = BRIDGE_PEAK * (core::f32::consts::PI * t0).sin();
                let hb = BRIDGE_PEAK * (core::f32::consts::PI * t1).sin();

                // Deck surface (albedo) — a sloped quad.
                let hwid = BRIDGE_HALF_W;
                g.mat(Mat::Concrete).quad(
                    Vec3::new(xa, ha, bz + hwid),
                    Vec3::new(xb, hb, bz + hwid),
                    Vec3::new(xb, hb, bz - hwid),
                    Vec3::new(xa, ha, bz - hwid),
                    [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                    deck_col,
                );
                // Centre line paint.
                g.mat(Mat::Plain).quad(
                    Vec3::new(xa, ha + 0.03, bz - 0.3),
                    Vec3::new(xb, hb + 0.03, bz - 0.3),
                    Vec3::new(xb, hb + 0.03, bz + 0.3),
                    Vec3::new(xa, ha + 0.03, bz + 0.3),
                    [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
                    rgb8(0xC8, 0xA8, 0x30),
                );
                // Side barriers.
                for side in [-1.0f32, 1.0] {
                    let zs = bz + side * hwid;
                    g.mat(Mat::Concrete).box3(
                        Vec3::new(xa, ha, zs - 0.4),
                        Vec3::new(xb, hb + 1.05, zs + 0.4),
                        deck_col,
                        2.0,
                    );
                }
            }

            // Truss towers at both ends and a pair of arches.
            for tx in [x0 + 10.0, (x0 + x1) * 0.5, x1 - 10.0] {
                let t = (tx - x0) / (x1 - x0);
                let base = BRIDGE_PEAK * (core::f32::consts::PI * t).sin();
                for side in [-1.0f32, 1.0] {
                    let zs = bz + side * (BRIDGE_HALF_W + 0.5);
                    g.mat(Mat::Metal).box3(
                        Vec3::new(tx - 1.1, base, zs - 1.1),
                        Vec3::new(tx + 1.1, base + 13.0, zs + 1.1),
                        truss,
                        3.0,
                    );
                }
                // Cross beam.
                g.mat(Mat::Metal).box3(
                    Vec3::new(tx - 0.6, base + 12.0, bz - BRIDGE_HALF_W - 1.0),
                    Vec3::new(tx + 0.6, base + 13.0, bz + BRIDGE_HALF_W + 1.0),
                    truss,
                    3.0,
                );
            }

            // Piers down into the water.
            for px in [x0 + (x1 - x0) * 0.33, x0 + (x1 - x0) * 0.67] {
                let t = (px - x0) / (x1 - x0);
                let top = BRIDGE_PEAK * (core::f32::consts::PI * t).sin() - 0.6;
                g.mat(Mat::Concrete).box3(
                    Vec3::new(px - 1.8, -1.5, bz - BRIDGE_HALF_W + 1.0),
                    Vec3::new(px + 1.8, top, bz + BRIDGE_HALF_W - 1.0),
                    rgb8(0x84, 0x82, 0x7C),
                    3.0,
                );
            }

            // Lamps along the deck, on the kerb (never in the middle of the
            // roadway — a post there would block the player crossing).
            for lx in [x0 + 16.0, (x0 + x1) * 0.5, x1 - 16.0] {
                let t = (lx - x0) / (x1 - x0);
                let base = BRIDGE_PEAK * (core::f32::consts::PI * t).sin();
                let lz = bz - BRIDGE_HALF_W + 0.9;
                add_street_lamp_at(g, lx, lz, 2, base);
                g.solid(Vec3::new(lx - 0.2, base, lz - 0.2), Vec3::new(lx + 0.2, base + 7.0, lz + 0.2));
            }
            g.landmark_count += 1;
        }
    }
    let _ = steel;
}

/// Steel elevated railway running up Portland, with a station.
fn build_el_train(g: &mut Gen) {
    let x = EL_TRAIN_X;
    let y = EL_TRAIN_Y;
    let steel = rgb8(0x59, 0x5C, 0x62);
    let dark = rgb8(0x3E, 0x40, 0x44);
    let deck_half = 4.2;

    // Columns + cross girders every 16 m.
    let mut z = -WORLD_HALF + 8.0;
    while z <= WORLD_HALF - 8.0 {
        if !is_water(x, z) {
            for side in [-1.0f32, 1.0] {
                g.mat(Mat::Metal).box3(
                    Vec3::new(x + side * 3.0 - 0.35, 0.0, z - 0.35),
                    Vec3::new(x + side * 3.0 + 0.35, y - 0.7, z + 0.35),
                    steel,
                    2.0,
                );
                g.solid(
                    Vec3::new(x + side * 3.0 - 0.5, 0.0, z - 0.5),
                    Vec3::new(x + side * 3.0 + 0.5, 3.0, z + 0.5),
                );
            }
            // Cross girder.
            g.mat(Mat::Metal).box3(
                Vec3::new(x - 4.0, y - 0.7, z - 0.45),
                Vec3::new(x + 4.0, y, z + 0.45),
                dark,
                2.0,
            );
        }
        z += 16.0;
    }

    // Deck: eight-metre bays that stop as soon as they reach the map edge.
    let mut z = -WORLD_HALF + 8.0;
    while z < WORLD_HALF - 8.0 {
        if is_water(x, z) {
            z += 8.0;
            continue;
        }
        let z0 = z;
        let z1 = (z + 8.0).min(WORLD_HALF - 8.0);
        if z1 <= z0 {
            break;
        }
        g.mat(Mat::Concrete).ground(x - deck_half, z0, x + deck_half, z1, y, rgb8(0x78, 0x76, 0x72), 4.0);
        // Rails.
        g.mat(Mat::Metal).ground(x - 1.9, z0, x - 1.7, z1, y + 0.08, steel, 1.0);
        g.mat(Mat::Metal).ground(x + 1.7, z0, x + 1.9, z1, y + 0.08, steel, 1.0);
        // Side walls of the viaduct.
        g.mat(Mat::Metal).box3(
            Vec3::new(x - deck_half - 0.3, y - 1.0, z0),
            Vec3::new(x - deck_half, y + 0.5, z1),
            dark,
            2.0,
        );
        g.mat(Mat::Metal).box3(
            Vec3::new(x + deck_half, y - 1.0, z0),
            Vec3::new(x + deck_half + 0.3, y + 0.5, z1),
            dark,
            2.0,
        );
        z = z1;
    }

    // Station at z = 0: platforms and a canopy.
    for side in [-1.0f32, 1.0] {
        g.mat(Mat::Concrete).ground(x + side * 4.8, -14.0, x + side * 6.5, 14.0, y + 0.2, rgb8(0x8C, 0x8A, 0x84), 3.0);
        for cz in [-12.0f32, 0.0, 12.0] {
            g.mat(Mat::Metal).box3(
                Vec3::new(x + side * 5.2 - 0.16, y, cz - 0.16),
                Vec3::new(x + side * 5.2 + 0.16, y + 3.4, cz + 0.16),
                steel,
                2.0,
            );
        }
        // Canopy.
        g.mat(Mat::Metal).box3(
            Vec3::new(x + side * 4.4 - 1.9, y + 3.4, -15.0),
            Vec3::new(x + side * 4.4 + 1.9, y + 3.75, 15.0),
            dark,
            3.0,
        );
    }
    // Station sign glow.
    g.glow(Mat::Plain).box3(
        Vec3::new(x - 2.2, y + 4.4, -2.0),
        Vec3::new(x + 2.2, y + 5.2, 2.0),
        emissive(2.0, 0.55, 0.2),
        1.0,
    );
    g.mat(Mat::Metal).box3(
        Vec3::new(x - 2.4, y + 4.2, -2.2),
        Vec3::new(x + 2.4, y + 5.4, 2.2),
        rgb8(0x2A, 0x2C, 0x2E),
        1.0,
    );
    g.landmark_count += 1;
}

/// Shipping containers, cranes and a quay along Portland's waterfront.
fn build_docks(g: &mut Gen, rng: &mut Rng) {
    let quay_x0 = WATER_B.1 + 2.0;
    let quay_x1 = WATER_B.1 + 34.0;
    let colours = [
        rgb8(0x8A, 0x3A, 0x2E),
        rgb8(0x2E, 0x5A, 0x86),
        rgb8(0x3A, 0x6A, 0x44),
        rgb8(0x9A, 0x76, 0x2C),
        rgb8(0xB4, 0xB0, 0xA4),
    ];

    // Quay apron.
    for (z0, z1) in [(-384.0f32, -128.0), (128.0, 384.0)] {
        g.mat(Mat::Concrete).ground(quay_x0, z0, quay_x1, z1, 0.2, rgb8(0x80, 0x7E, 0x78), 5.0);
        g.radar_rect(quay_x0, z0, quay_x1, z1, rgb8(0x6A, 0x66, 0x5E));

        // Container stacks.
        let mut z = z0 + 12.0;
        while z < z1 - 12.0 {
            for row in 0..2 {
                let cx = quay_x0 + 8.0 + row as f32 * 12.0;
                let colour = *rng.pick(&colours);
                let stack = rng.range_i(1, 3);
                for s in 0..stack {
                    let y0 = 0.2 + s as f32 * 2.7;
                    g.mat(Mat::Metal).box3(
                        Vec3::new(cx - 3.0, y0, z - 1.3),
                        Vec3::new(cx + 3.0, y0 + 2.6, z + 1.3),
                        colour,
                        3.0,
                    );
                }
                if rng.chance(0.5) {
                    g.solid(Vec3::new(cx - 3.0, 0.0, z - 1.3), Vec3::new(cx + 3.0, 2.6 * stack as f32, z + 1.3));
                }
            }
            z += 14.0;
        }
    }

    // Two gantry cranes silhouetted against the sky.
    for cz in [-300.0f32, -200.0, 200.0, 300.0] {
        let cx = quay_x0 + 16.0;
        let crane = rgb8(0xC0, 0x5A, 0x22);
        let steel = rgb8(0x9A, 0x4A, 0x1C);
        for side in [-1.0f32, 1.0] {
            g.mat(Mat::Metal).box3(
                Vec3::new(cx - 0.7, 0.0, cz + side * 7.0 - 0.7),
                Vec3::new(cx + 0.7, 26.0, cz + side * 7.0 + 0.7),
                crane,
                4.0,
            );
            g.mat(Mat::Metal).box3(
                Vec3::new(cx + side * 7.0 - 0.7, 0.0, cz - 0.7),
                Vec3::new(cx + side * 7.0 + 0.7, 26.0, cz + 0.7),
                crane,
                4.0,
            );
        }
        // Boom reaching out over the water.
        g.mat(Mat::Metal).box3(
            Vec3::new(cx - 30.0, 26.0, cz - 1.2),
            Vec3::new(cx + 10.0, 28.4, cz + 1.2),
            steel,
            5.0,
        );
        // Cab.
        g.mat(Mat::Metal).box3(
            Vec3::new(cx - 2.4, 28.4, cz - 2.4),
            Vec3::new(cx + 2.4, 32.0, cz + 2.4),
            rgb8(0xD8, 0xD4, 0xC8),
            3.0,
        );
        g.glow(Mat::Plain).sphere(cx, 33.0, cz, 0.4, 4, 6, emissive(1.0, 0.25, 0.15));
        g.solid(Vec3::new(cx - 8.0, 0.0, cz - 8.0), Vec3::new(cx + 8.0, 12.0, cz + 8.0));
    }

    // Wooden pier jetties poking into the channel.
    for pz in [-230.0f32, -160.0, 170.0, 240.0] {
        g.mat(Mat::Wood).ground(WATER_B.0 - 22.0, pz - 3.0, WATER_B.1 + 4.0, pz + 3.0, 0.6, rgb8(0x8A, 0x72, 0x52), 4.0);
        for px in [WATER_B.0 - 18.0f32, WATER_B.0 - 4.0, WATER_B.1 - 4.0] {
            for side in [-1.0f32, 1.0] {
                g.mat(Mat::Wood).cylinder(px, pz + side * 2.6, 0.28, -1.5, 1.5, 6, rgb8(0x5A, 0x48, 0x32), 1.0, true);
            }
        }
    }
    g.landmark_count += 1;
}

/// Francis International style airstrip on Shoreside Vale.
fn build_airport(g: &mut Gen, rng: &mut Rng) {
    let (x0, z0, x1, z1) = (AIRPORT.x0, AIRPORT.z0, AIRPORT.x1, AIRPORT.z1);

    // Grass field.
    g.mat(Mat::Grass).ground(x0, z0, x1, z1, 0.05, TINT_WHITE, 12.0);
    g.radar_rect(x0, z0, x1, z1, rgb8(0x4E, 0x5A, 0x36));

    // Runway running north–south.
    let rw = 15.0;
    let cx = x0 + 34.0;
    g.mat(Mat::Asphalt).ground(cx - rw, z0 + 18.0, cx + rw, z1 - 18.0, 0.08, rgb8(0x4A, 0x4C, 0x50), 10.0);
    // Centre dashes and threshold bars.
    let mut z = z0 + 26.0;
    while z < z1 - 30.0 {
        g.mat(Mat::Plain).ground(cx - 0.55, z, cx + 0.55, z + 6.0, 0.12, rgb8(0xD0, 0xCE, 0xC4), 1.0);
        z += 14.0;
    }
    for k in 0..6 {
        let bx = cx - rw + 2.0 + k as f32 * 4.6;
        g.mat(Mat::Plain).ground(bx, z0 + 20.0, bx + 2.4, z0 + 26.0, 0.12, rgb8(0xD0, 0xCE, 0xC4), 1.0);
        g.mat(Mat::Plain).ground(bx, z1 - 26.0, bx + 2.4, z1 - 20.0, 0.12, rgb8(0xD0, 0xCE, 0xC4), 1.0);
    }
    g.radar_rect(cx - rw, z0 + 18.0, cx + rw, z1 - 18.0, rgb8(0x52, 0x52, 0x56));

    // Terminal building with a glass front.
    let tx0 = x1 - 14.0;
    let tx1 = x1 - 4.0;
    let tz0 = (z0 + z1) * 0.5 - 26.0;
    let tz1 = (z0 + z1) * 0.5 + 26.0;
    g.mat(Mat::Concrete).box3(Vec3::new(tx0, 0.0, tz0), Vec3::new(tx1, 8.5, tz1), rgb8(0x9A, 0x98, 0x94), 4.0);
    g.mat(Mat::Glass).box3(Vec3::new(tx0 - 0.2, 3.0, tz0 + 3.0), Vec3::new(tx0 + 0.1, 7.6, tz1 - 3.0), rgb8(0xC0, 0xCE, 0xDA), 3.0);
    g.solid(Vec3::new(tx0, 0.0, tz0), Vec3::new(tx1, 8.5, tz1));

    // Control tower.
    let twx = tx0 - 12.0;
    let twz = tz0 - 6.0;
    g.mat(Mat::Concrete).cylinder(twx, twz, 2.1, 0.0, 22.0, 10, rgb8(0xA4, 0xA2, 0x9C), 4.0, false);
    g.mat(Mat::Glass).cylinder(twx, twz, 3.4, 22.0, 26.6, 10, rgb8(0xC4, 0xD2, 0xDE), 3.0, false);
    g.mat(Mat::Concrete).cylinder(twx, twz, 4.0, 26.6, 27.6, 10, rgb8(0x86, 0x84, 0x80), 3.0, true);
    g.mat(Mat::Metal).box3(Vec3::new(twx - 0.12, 27.6, twz - 0.12), Vec3::new(twx + 0.12, 34.0, twz + 0.12), rgb8(0x78, 0x7A, 0x7E), 1.0);
    g.glow(Mat::Plain).sphere(twx, 34.2, twz, 0.42, 4, 6, emissive(0.9, 0.95, 1.0));
    g.solid(Vec3::new(twx - 2.4, 0.0, twz - 2.4), Vec3::new(twx + 2.4, 24.0, twz + 2.4));

    // Hangar.
    let hx0 = x0 + 76.0;
    let hz0 = z1 - 46.0;
    g.mat(Mat::Metal).box3(Vec3::new(hx0, 0.0, hz0), Vec3::new(hx0 + 26.0, 9.0, hz0 + 18.0), rgb8(0x8E, 0x92, 0x96), 5.0);
    g.mat(Mat::Metal).box3(Vec3::new(hx0 - 0.4, 9.0, hz0 - 0.4), Vec3::new(hx0 + 26.4, 9.9, hz0 + 18.4), rgb8(0x70, 0x74, 0x78), 5.0);
    g.solid(Vec3::new(hx0, 0.0, hz0), Vec3::new(hx0 + 26.0, 9.0, hz0 + 18.0));

    // Windsock and a couple of fuel tanks.
    for k in 0..2 {
        let fx = x1 - 22.0 + k as f32 * 8.0;
        let fz = z0 + 26.0;
        g.mat(Mat::Metal).cylinder(fx, fz, 2.0, 0.0, 4.2, 10, rgb8(0xB0, 0xAC, 0xA2), 3.0, true);
        g.solid(Vec3::new(fx - 2.0, 0.0, fz - 2.0), Vec3::new(fx + 2.0, 4.2, fz + 2.0));
    }
    let _ = rng;
    g.landmark_count += 1;
}

/// A city park with an iron fence, benches and trees.
fn build_park(g: &mut Gen, rng: &mut Rng) {
    let (x0, z0, x1, z1) = (PARK.x0, PARK.z0, PARK.x1, PARK.z1);
    g.mat(Mat::Grass).ground(x0, z0, x1, z1, 0.16, TINT_WHITE, 10.0);
    g.radar_rect(x0, z0, x1, z1, rgb8(0x40, 0x56, 0x2E));

    // Crossing footpaths.
    let path = rgb8(0xB4, 0xAC, 0x98);
    g.mat(Mat::Sand).ground((x0 + x1) * 0.5 - 2.5, z0, (x0 + x1) * 0.5 + 2.5, z1, 0.18, path, 3.0);
    g.mat(Mat::Sand).ground(x0, (z0 + z1) * 0.5 - 2.5, x1, (z0 + z1) * 0.5 + 2.5, 0.18, path, 3.0);
    // Fountain pool in the middle.
    let cx = (x0 + x1) * 0.5;
    let cz = (z0 + z1) * 0.5;
    g.mat(Mat::Concrete).cylinder(cx, cz, 6.4, 0.16, 0.9, 14, rgb8(0x9A, 0x96, 0x8E), 3.0, false);
    g.mat(Mat::Water).cylinder(cx, cz, 5.8, 0.7, 0.95, 14, TINT_WHITE, 8.0, true);
    g.mat(Mat::Concrete).cylinder(cx, cz, 1.1, 0.9, 3.2, 10, rgb8(0x9A, 0x96, 0x8E), 2.0, true);
    g.solid(Vec3::new(cx - 6.6, 0.0, cz - 6.6), Vec3::new(cx + 6.6, 0.9, cz + 6.6));

    // Trees in a loose scatter.
    for _ in 0..26 {
        let tx = rng.range(x0 + 4.0, x1 - 4.0);
        let tz = rng.range(z0 + 4.0, z1 - 4.0);
        if (tx - cx).abs() < 10.0 && (tz - cz).abs() < 10.0 {
            continue;
        }
        add_tree(g, tx, tz, rng);
    }
    // Benches around the fountain.
    for k in 0..8 {
        let a = k as f32 / 8.0 * core::f32::consts::TAU;
        add_bench(g, cx + a.sin() * 9.0, cz + a.cos() * 9.0, a);
    }
    // Lamp posts along the paths.
    for k in 0..6 {
        let t = (k as f32 + 0.5) / 6.0;
        add_street_lamp(g, x0 + (x1 - x0) * t, z0 + 1.5, 2);
        add_street_lamp(g, x0 + (x1 - x0) * t, z1 - 1.5, 0);
    }
    g.landmark_count += 1;
}

/// An unfinished concrete frame — bare slabs and columns.
fn build_construction(g: &mut Gen, rng: &mut Rng) {
    let (x0, z0, x1, z1) = (CONSTRUCTION.x0 + 1.0, CONSTRUCTION.z0 + 1.0, CONSTRUCTION.x1 - 1.0, CONSTRUCTION.z1 - 1.0);
    let conc = rgb8(0x9E, 0x9C, 0x96);
    let dark = rgb8(0x84, 0x82, 0x7C);

    g.mat(Mat::Sand).ground(x0, z0, x1, z1, 0.16, rgb8(0x8A, 0x7E, 0x66), 4.0);
    g.radar_rect(x0, z0, x1, z1, rgb8(0x8A, 0x7E, 0x66));

    let floors = 4;
    let fh = 3.6;
    let cols = 3;
    let rows = 3;
    for f in 0..=floors {
        let y = 0.16 + f as f32 * fh;
        if f > 0 {
            // Slab with open edges.
            g.mat(Mat::Concrete).box3(Vec3::new(x0, y - 0.3, z0), Vec3::new(x1, y, z1), dark, 3.0);
        }
        if f < floors {
            for c in 0..cols {
                for r in 0..rows {
                    let cx = x0 + 1.5 + c as f32 * (x1 - x0 - 3.0) / (cols - 1) as f32;
                    let cz = z0 + 1.5 + r as f32 * (z1 - z0 - 3.0) / (rows - 1) as f32;
                    g.mat(Mat::Concrete).box3(
                        Vec3::new(cx - 0.45, y, cz - 0.45),
                        Vec3::new(cx + 0.45, y + fh - 0.3, cz + 0.45),
                        conc,
                        2.0,
                    );
                }
            }
        }
    }
    // Safety barriers (orange/white).
    for k in 0..10 {
        let t = k as f32 / 9.0;
        let bx = x0 + (x1 - x0) * t;
        let c = if k % 2 == 0 { rgb8(0xC8, 0x62, 0x1E) } else { rgb8(0xCE, 0xC8, 0xBA) };
        g.mat(Mat::Plain).box3(Vec3::new(bx - 0.9, 0.16, z0 - 1.2), Vec3::new(bx + 0.9, 1.1, z0 - 0.7), c, 1.0);
    }
    // A tower crane.
    let cx = x0 + 4.0;
    let cz = z0 + 4.0;
    g.mat(Mat::Metal).box3(Vec3::new(cx - 0.8, 0.0, cz - 0.8), Vec3::new(cx + 0.8, 34.0, cz + 0.8), rgb8(0xD8, 0x8A, 0x20), 3.0);
    g.mat(Mat::Metal).box3(Vec3::new(cx - 20.0, 34.0, cz - 0.7), Vec3::new(cx + 8.0, 36.4, cz + 0.7), rgb8(0xC8, 0x7E, 0x1C), 4.0);
    g.mat(Mat::Metal).box3(Vec3::new(cx + 8.0, 30.0, cz - 1.2), Vec3::new(cx + 11.0, 34.0, cz + 1.2), rgb8(0x6A, 0x6C, 0x70), 2.0);
    g.glow(Mat::Plain).sphere(cx, 37.0, cz, 0.36, 4, 6, emissive(1.0, 0.22, 0.14));
    g.solid(Vec3::new(cx - 1.2, 0.0, cz - 1.2), Vec3::new(cx + 1.2, 30.0, cz + 1.2));
    g.solid(Vec3::new(x0, 0.0, z0), Vec3::new(x1, 8.0, z1));
    let _ = rng;
    g.landmark_count += 1;
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub struct WorldBuild {
    pub world: World,
    pub opaque: Vec<MeshData>,
    pub emissive: Vec<MeshData>,
}

/// Build the whole static city.
pub fn generate(seed: u32) -> WorldBuild {
    let mut rng = Rng::new(seed);
    let mut g = Gen::new();

    build_terrain(&mut g);
    build_props(&mut g, &mut rng);

    for j in GRID_MIN..GRID_MAX {
        for i in GRID_MIN..GRID_MAX {
            build_block(&mut g, i, j, &mut rng);
        }
    }

    build_bridges(&mut g);
    build_el_train(&mut g);
    build_docks(&mut g, &mut rng);
    build_airport(&mut g, &mut rng);
    build_park(&mut g, &mut rng);
    build_construction(&mut g, &mut rng);

    // Road graph.
    let mut nodes = Vec::new();
    let mut index_of = std::collections::HashMap::new();
    for j in GRID_MIN..=GRID_MAX {
        for i in GRID_MIN..=GRID_MAX {
            if node_ok(i, j) {
                index_of.insert((i, j), nodes.len());
                nodes.push(RoadNode {
                    i,
                    j,
                    x: road_x(i),
                    z: road_z(j),
                    y: bridge_deck(road_x(i), road_z(j)).map(|(h, _)| h).unwrap_or(0.0),
                });
            }
        }
    }
    let mut neighbours = vec![Vec::new(); nodes.len()];
    for (idx, n) in nodes.iter().enumerate() {
        for (di, dj) in [(0i32, -1i32), (1, 0), (0, 1), (-1, 0)] {
            let (ni, nj) = (n.i + di, n.j + dj);
            if edge_ok(n.i, n.j, ni, nj) {
                if let Some(&other) = index_of.get(&(ni, nj)) {
                    neighbours[idx].push((other as u32, step_dir(n.i, n.j, ni, nj)));
                }
            }
        }
    }

    // Spawn point: a Staunton street corner near the middle.
    let spawn = Vec3::new(road_x(0) + 4.0, 0.0, road_z(1) + 4.0);

    let colliders = std::mem::take(&mut g.colliders);
    let hash = World::build_hash(&colliders);
    let radar = Texture {
        w: g.radar.w,
        h: g.radar.h,
        rgba: g.radar.rgba.clone(),
    };
    let landmarks = g.landmark_count;
    let (opaque, emissive) = g.emit();

    let world = World {
        colliders,
        hash,
        nodes,
        neighbours,
        radar,
        radar_world: WORLD_HALF,
        spawn,
        landmark_count: landmarks,
    };

    WorldBuild { world, opaque, emissive }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generation_produces_a_sizable_city() {
        let wb = generate(20240615);
        assert!(wb.world.colliders.len() > 150, "only {} colliders", wb.world.colliders.len());
        assert!(wb.world.nodes.len() > 100, "only {} road nodes", wb.world.nodes.len());
        assert!(wb.opaque.len() >= 8, "only {} material batches", wb.opaque.len());
        assert!(!wb.emissive.is_empty(), "no emissive geometry");
        let tris: usize = wb.opaque.iter().map(|m| m.indices.len() / 3).sum();
        assert!(tris > 20_000, "city too sparse: {tris} triangles");
    }

    #[test]
    fn generation_is_deterministic() {
        let a = generate(7);
        let b = generate(7);
        assert_eq!(a.world.colliders.len(), b.world.colliders.len());
        assert_eq!(a.opaque.len(), b.opaque.len());
        for (x, y) in a.opaque.iter().zip(b.opaque.iter()) {
            assert_eq!(x.mat, y.mat);
            assert_eq!(x.verts.len(), y.verts.len());
        }
    }

    #[test]
    fn spawn_point_is_on_land_and_not_inside_a_building() {
        let wb = generate(20240615);
        let s = wb.world.spawn;
        assert!(!is_water(s.x, s.z));
        assert!(!wb.world.blocked(s.x, s.z, 1.0), "spawn is blocked");
    }

    #[test]
    fn road_graph_is_fully_connected() {
        let wb = generate(20240615);
        let n = wb.world.nodes.len();
        let mut seen = vec![false; n];
        let mut stack = vec![0usize];
        seen[0] = true;
        while let Some(cur) = stack.pop() {
            for &(nb, _) in &wb.world.neighbours[cur] {
                let nb = nb as usize;
                if !seen[nb] {
                    seen[nb] = true;
                    stack.push(nb);
                }
            }
        }
        let unreachable: Vec<usize> = (0..n).filter(|&i| !seen[i]).collect();
        assert!(
            unreachable.is_empty(),
            "{} of {n} nodes unreachable, e.g. {:?}",
            unreachable.len(),
            unreachable
                .iter()
                .take(5)
                .map(|&i| (wb.world.nodes[i].i, wb.world.nodes[i].j))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn towers_and_bridges_and_train_exist() {
        let wb = generate(20240615);
        assert!(wb.world.landmark_count >= 10, "landmarks {}", wb.world.landmark_count);
        // Bridges must be reachable on all three crossings.
        for &bz in BRIDGE_Z.iter() {
            assert!(ground_y(-160.0, bz).unwrap() > 3.0);
            assert!(ground_y(160.0, bz).unwrap() > 3.0);
        }
    }

    #[test]
    fn radar_texture_covers_the_whole_map() {
        let wb = generate(20240615);
        assert_eq!(wb.world.radar.w, 512);
        // Centre of the map is near the park/roads — must not be raw water colour.
        let c = wb.world.radar.get(256, 256);
        let water = crate::texture::pal::WATER;
        assert!(
            (c[0] - water[0]).abs() + (c[1] - water[1]).abs() + (c[2] - water[2]).abs() > 0.01,
            "radar centre is still water"
        );
    }
}
