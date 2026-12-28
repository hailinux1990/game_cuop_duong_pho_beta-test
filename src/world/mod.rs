//! Liberty City layout: districts, water, bridges, the road graph and collision queries.
//!
//! The map is a 768 m square grid of 64 m blocks. Two north–south channels split
//! it into three islands — Shoreside Vale (west), Staunton Island (centre) and
//! Portland (east) — joined by three bridges.

use crate::math::{clamp, Aabb, Vec3};

pub mod gen;

pub const CELL: f32 = 64.0;
pub const ROAD_W: f32 = 13.0;
pub const SIDEWALK_W: f32 = 3.6;
pub const GRID_MIN: i32 = -6;
pub const GRID_MAX: i32 = 6;
/// Half extent of the whole map; beyond this is open ocean.
pub const WORLD_HALF: f32 = GRID_MAX as f32 * CELL;

/// Water channel between Shoreside Vale and Staunton.
pub const WATER_A: (f32, f32) = (-192.0, -128.0);
/// Water channel between Staunton and Portland.
pub const WATER_B: (f32, f32) = (128.0, 192.0);

/// Bridge centre lines (Z) for each channel.
pub const BRIDGE_Z: [f32; 3] = [-256.0, 0.0, 256.0];
pub const BRIDGE_HALF_W: f32 = 7.0;
pub const BRIDGE_PEAK: f32 = 4.5;

/// Height of the elevated railway deck over Portland.
pub const EL_TRAIN_Y: f32 = 9.0;
pub const EL_TRAIN_X: f32 = 288.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum District {
    Shoreside,
    Staunton,
    Portland,
    /// The two channels + open ocean.
    Water,
}

impl District {
    pub fn name(self) -> &'static str {
        match self {
            District::Shoreside => "SHORESIDE VALE",
            District::Staunton => "STAUNTON ISLAND",
            District::Portland => "PORTLAND",
            District::Water => "LIBERTY HARBOUR",
        }
    }
}

/// Which island a point belongs to (ignores Z edges).
#[inline]
pub fn district_at(x: f32, _z: f32) -> District {
    if x > WATER_B.1 {
        District::Portland
    } else if x > WATER_B.0 {
        District::Water
    } else if x > WATER_A.1 {
        District::Staunton
    } else if x > WATER_A.0 {
        District::Water
    } else {
        District::Shoreside
    }
}

#[inline]
fn in_channel(x: f32) -> bool {
    (x > WATER_A.0 && x < WATER_A.1) || (x > WATER_B.0 && x < WATER_B.1)
}

/// True when the point is open water (not counting bridge decks).
#[inline]
pub fn is_water(x: f32, z: f32) -> bool {
    if x.abs() > WORLD_HALF || z.abs() > WORLD_HALF {
        return true;
    }
    in_channel(x)
}

/// Open water: the channels and the ocean, but **not** a bridge deck spanning
/// them. Walkers and cars use this so they can drive up onto a bridge.
#[inline]
pub fn is_open_water(x: f32, z: f32) -> bool {
    is_water(x, z) && bridge_deck(x, z).is_none()
}

/// True when the point sits on a bridge deck; returns `(deck height, centre z)`.
pub fn bridge_deck(x: f32, z: f32) -> Option<(f32, f32)> {
    for &bz in BRIDGE_Z.iter() {
        if (z - bz).abs() <= BRIDGE_HALF_W {
            for (x0, x1) in [(WATER_A.0 - 6.0, WATER_A.1 + 6.0), (WATER_B.0 - 6.0, WATER_B.1 + 6.0)] {
                if x >= x0 && x <= x1 {
                    let t = (x - x0) / (x1 - x0);
                    let h = BRIDGE_PEAK * (core::f32::consts::PI * t).sin();
                    return Some((h, bz));
                }
            }
        }
    }
    None
}

/// Walkable surface height, or `None` for water.
pub fn ground_y(x: f32, z: f32) -> Option<f32> {
    if let Some((h, _)) = bridge_deck(x, z) {
        return Some(h);
    }
    if is_water(x, z) {
        None
    } else {
        Some(0.0)
    }
}

/// Can a ground vehicle drive on this point?
#[inline]
pub fn drivable(x: f32, z: f32) -> bool {
    bridge_deck(x, z).is_some() || !is_water(x, z)
}

/// Grid intersection index → world coordinate.
#[inline]
pub fn road_x(i: i32) -> f32 {
    i as f32 * CELL
}

#[inline]
pub fn road_z(j: i32) -> f32 {
    j as f32 * CELL
}

/// Is the intersection (i, j) usable (on land)?
#[inline]
pub fn node_ok(i: i32, j: i32) -> bool {
    if i < GRID_MIN || i > GRID_MAX || j < GRID_MIN || j > GRID_MAX {
        return false;
    }
    !is_water(road_x(i), road_z(j))
}

/// Is the road segment between two adjacent intersections drivable?
pub fn edge_ok(i: i32, j: i32, i2: i32, j2: i32) -> bool {
    if !node_ok(i, j) || !node_ok(i2, j2) {
        return false;
    }
    let (mx, mz) = ((road_x(i) + road_x(i2)) * 0.5, (road_z(j) + road_z(j2)) * 0.5);
    drivable(mx, mz)
}

/// A node in the traffic graph.
#[derive(Clone, Copy, Debug)]
pub struct RoadNode {
    pub i: i32,
    pub j: i32,
    pub x: f32,
    pub z: f32,
    pub y: f32,
}

/// Block column (x) and row (z) index → the world rect of that block's building area.
#[inline]
pub fn block_rect(i: i32, j: i32) -> (f32, f32, f32, f32) {
    let x0 = road_x(i) + ROAD_W * 0.5 + SIDEWALK_W;
    let x1 = road_x(i + 1) - ROAD_W * 0.5 - SIDEWALK_W;
    let z0 = road_z(j) + ROAD_W * 0.5 + SIDEWALK_W;
    let z1 = road_z(j + 1) - ROAD_W * 0.5 - SIDEWALK_W;
    (x0, z0, x1, z1)
}

/// Whole generated world: collision, road graph and the radar image.
pub struct World {
    pub colliders: Vec<Aabb>,
    /// Spatial hash over colliders, `HASH_N x HASH_N` cells.
    hash: Vec<Vec<u32>>,
    pub nodes: Vec<RoadNode>,
    /// `neighbours[node] = (neighbour index, compass 0=N 1=E 2=S 3=W)`
    pub neighbours: Vec<Vec<(u32, u8)>>,
    pub radar: crate::texture::Texture,
    pub radar_world: f32,
    pub spawn: Vec3,
    pub landmark_count: usize,
}

pub const HASH_N: i32 = 32;
pub const HASH_CELL: f32 = WORLD_HALF * 2.0 / HASH_N as f32;

impl World {
    pub fn build_hash(colliders: &[Aabb]) -> Vec<Vec<u32>> {
        let mut hash = vec![Vec::new(); (HASH_N * HASH_N) as usize];
        for (idx, c) in colliders.iter().enumerate() {
            let cx0 = clamp(((c.min_x + WORLD_HALF) / HASH_CELL).floor(), 0.0, (HASH_N - 1) as f32) as i32;
            let cx1 = clamp(((c.max_x + WORLD_HALF) / HASH_CELL).floor(), 0.0, (HASH_N - 1) as f32) as i32;
            let cz0 = clamp(((c.min_z + WORLD_HALF) / HASH_CELL).floor(), 0.0, (HASH_N - 1) as f32) as i32;
            let cz1 = clamp(((c.max_z + WORLD_HALF) / HASH_CELL).floor(), 0.0, (HASH_N - 1) as f32) as i32;
            for iz in cz0..=cz1 {
                for ix in cx0..=cx1 {
                    hash[(iz * HASH_N + ix) as usize].push(idx as u32);
                }
            }
        }
        hash
    }

    /// Colliders whose hash cell is within one cell of `(x, z)`.
    pub fn nearby(&self, x: f32, z: f32, out: &mut Vec<u32>) {
        out.clear();
        let cx = clamp(((x + WORLD_HALF) / HASH_CELL).floor(), 0.0, (HASH_N - 1) as f32) as i32;
        let cz = clamp(((z + WORLD_HALF) / HASH_CELL).floor(), 0.0, (HASH_N - 1) as f32) as i32;
        for dz in -1..=1 {
            for dx in -1..=1 {
                let ix = cx + dx;
                let iz = cz + dz;
                if ix < 0 || ix >= HASH_N || iz < 0 || iz >= HASH_N {
                    continue;
                }
                out.extend_from_slice(&self.hash[(iz * HASH_N + ix) as usize]);
            }
        }
    }

    /// Push a circle out of every nearby collider. Returns the corrected position.
    pub fn resolve_circle(&self, x: f32, z: f32, r: f32) -> (f32, f32) {
        let mut px = x;
        let mut pz = z;
        let mut ids = Vec::new();
        for _ in 0..3 {
            self.nearby(px, pz, &mut ids);
            let mut moved = false;
            for &id in &ids {
                let c = &self.colliders[id as usize];
                let (nx, nz, hit) = c.push_out(px, pz, r);
                if hit {
                    px = nx;
                    pz = nz;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        (px, pz)
    }

    /// True when a circle at (x, z) overlaps any collider.
    pub fn blocked(&self, x: f32, z: f32, r: f32) -> bool {
        let mut ids = Vec::new();
        self.nearby(x, z, &mut ids);
        for &id in &ids {
            let c = &self.colliders[id as usize];
            let (nx, nz) = c.nearest_xz(x, z);
            let dx = x - nx;
            let dz = z - nz;
            if dx * dx + dz * dz < r * r {
                return true;
            }
        }
        false
    }

    /// Nearest node index to a point.
    pub fn nearest_node(&self, x: f32, z: f32) -> usize {
        let mut best = 0usize;
        let mut best_d = f32::INFINITY;
        for (idx, n) in self.nodes.iter().enumerate() {
            let d = (n.x - x) * (n.x - x) + (n.z - z) * (n.z - z);
            if d < best_d {
                best_d = d;
                best = idx;
            }
        }
        best
    }

    pub fn node_index(&self, i: i32, j: i32) -> Option<usize> {
        self.nodes.iter().position(|n| n.i == i && n.j == j)
    }

    /// A random road point away from `away`.
    pub fn random_road_point(&self, rng: &mut crate::rng::Rng, away: Vec3, min_dist: f32) -> Vec3 {
        for _ in 0..64 {
            let idx = (rng.next_u32() as usize) % self.nodes.len();
            let n = self.nodes[idx];
            if (n.x - away.x).abs() + (n.z - away.z).abs() > min_dist {
                return Vec3::new(n.x, n.y, n.z);
            }
        }
        let n = self.nodes[0];
        Vec3::new(n.x, n.y, n.z)
    }

    /// A random walkable point on land, away from `away`.
    pub fn random_land_point(&self, rng: &mut crate::rng::Rng, away: Vec3, min_dist: f32) -> Vec3 {
        for _ in 0..96 {
            let x = rng.range(-WORLD_HALF + 8.0, WORLD_HALF - 8.0);
            let z = rng.range(-WORLD_HALF + 8.0, WORLD_HALF - 8.0);
            if is_water(x, z) || self.blocked(x, z, 1.2) {
                continue;
            }
            if (x - away.x).abs() + (z - away.z).abs() > min_dist {
                return Vec3::new(x, 0.0, z);
            }
        }
        Vec3::new(0.0, 0.0, 0.0)
    }
}

/// Compass index for a step between adjacent grid nodes.
pub fn step_dir(i: i32, j: i32, i2: i32, j2: i32) -> u8 {
    if i2 == i && j2 < j {
        0
    } else if i2 > i {
        1
    } else if i2 == i && j2 > j {
        2
    } else {
        3
    }
}

/// Heading (yaw) for a compass direction, matching `Vec3::from_yaw`.
pub fn dir_yaw(dir: u8) -> f32 {
    match dir {
        0 => core::f32::consts::PI,
        1 => core::f32::consts::FRAC_PI_2,
        2 => 0.0,
        _ => -core::f32::consts::FRAC_PI_2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channels_are_water_and_land_is_not() {
        assert!(is_water(-160.0, 0.0), "channel A");
        assert!(is_water(160.0, 0.0), "channel B");
        assert!(!is_water(0.0, 0.0), "staunton centre");
        assert!(!is_water(-300.0, 100.0), "shoreside");
        assert!(!is_water(300.0, 100.0), "portland");
        assert!(is_water(500.0, 0.0), "outside the map is ocean");
    }

    #[test]
    fn districts_line_up() {
        assert_eq!(district_at(-300.0, 0.0), District::Shoreside);
        assert_eq!(district_at(-160.0, 0.0), District::Water);
        assert_eq!(district_at(0.0, 0.0), District::Staunton);
        assert_eq!(district_at(160.0, 0.0), District::Water);
        assert_eq!(district_at(300.0, 0.0), District::Portland);
    }

    #[test]
    fn bridges_rise_and_meet_the_street() {
        let (h, _) = bridge_deck(-160.0, 0.0).expect("mid channel A bridge");
        assert!((h - BRIDGE_PEAK).abs() < 0.2, "peak height {h}");
        let (h0, _) = bridge_deck(WATER_A.0 - 6.0, 0.0).unwrap();
        assert!(h0.abs() < 0.05, "ramp end {h0}");
        assert!(bridge_deck(-160.0, 20.0).is_none());
    }

    #[test]
    fn bridges_exist_only_at_the_three_crossings() {
        for &bz in BRIDGE_Z.iter() {
            assert!(bridge_deck(-160.0, bz).is_some(), "no bridge at z={bz}");
            assert!(bridge_deck(160.0, bz).is_some(), "no bridge at z={bz}");
        }
        assert!(bridge_deck(-160.0, 100.0).is_none());
    }

    #[test]
    fn ground_y_is_none_over_open_water() {
        assert!(ground_y(-160.0, 20.0).is_none());
        assert_eq!(ground_y(0.0, 0.0), Some(0.0));
        assert!(ground_y(-160.0, 0.0).unwrap() > 3.0);
    }

    #[test]
    fn road_graph_connects_all_three_islands() {
        let mut node_count = 0;
        for j in GRID_MIN..=GRID_MAX {
            for i in GRID_MIN..=GRID_MAX {
                if node_ok(i, j) {
                    node_count += 1;
                }
            }
        }
        assert!(node_count > 100, "expected a full grid, got {node_count}");

        assert!(edge_ok(-3, 0, -2, 0), "channel A bridge at z=0");
        assert!(!edge_ok(-3, 1, -2, 1), "channel A at z=64 must be blocked");
        assert!(edge_ok(2, 0, 3, 0), "channel B bridge at z=0");
        assert!(!edge_ok(2, 1, 3, 1), "channel B at z=64 must be blocked");
    }

    #[test]
    fn blocks_leave_room_for_sidewalks() {
        for i in GRID_MIN..GRID_MAX {
            for j in GRID_MIN..GRID_MAX {
                let (x0, z0, x1, z1) = block_rect(i, j);
                assert!(x1 > x0 && z1 > z0);
                assert!((x1 - x0 - (CELL - ROAD_W - SIDEWALK_W * 2.0)).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn dir_yaw_matches_compass() {
        use crate::math::*;
        // North is -Z, which Vec3::from_yaw(PI) gives.
        let n = Vec3::from_yaw(dir_yaw(0));
        assert!((n.z + 1.0).abs() < 1e-5, "{n:?}");
        let e = Vec3::from_yaw(dir_yaw(1));
        assert!((e.x - 1.0).abs() < 1e-5, "{e:?}");
        let s = Vec3::from_yaw(dir_yaw(2));
        assert!((s.z - 1.0).abs() < 1e-5, "{s:?}");
        let w = Vec3::from_yaw(dir_yaw(3));
        assert!((w.x + 1.0).abs() < 1e-5, "{w:?}");
    }
}
