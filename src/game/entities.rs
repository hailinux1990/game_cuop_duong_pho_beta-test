//! Entity data and per-entity physics / steering.

use crate::math::{angle_delta, approach_angle, clamp, move_toward, Vec3};
use crate::prefab::{CarKind, CarSpec, PedLook, PedPose};
use crate::world::{ground_y, is_open_water, World};

pub const GRAVITY: f32 = 20.0;
pub const PLAYER_RADIUS: f32 = 0.36;
pub const PLAYER_WALK: f32 = 4.3;
pub const PLAYER_RUN: f32 = 7.4;
pub const JUMP_SPEED: f32 = 6.8;

// ---------------------------------------------------------------------------
// Input
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Default, Debug)]
pub struct InputState {
    /// -1..1, forward positive.
    pub forward: f32,
    /// -1..1, strafe right positive.
    pub strafe: f32,
    pub jump: bool,
    pub sprint: bool,
    pub crouch: bool,
    pub crawl: bool,
    pub roll: bool,
    pub fire: bool,
    pub aim: bool,
    pub reload: bool,
    pub enter: bool,
    pub mouse_dx: f32,
    pub mouse_dy: f32,
    pub wheel: f32,
    pub weapon_sel: Option<usize>,
    pub cycle: i32,
    pub toggle_hud: bool,
    pub toggle_weather: bool,
    pub toggle_map: bool,
    pub pause: bool,
}

// ---------------------------------------------------------------------------
// Player
// ---------------------------------------------------------------------------

#[derive(Clone)]
pub struct Player {
    pub pos: Vec3,
    pub vel: Vec3,
    /// Facing direction of the body.
    pub yaw: f32,
    pub on_ground: bool,
    pub health: f32,
    pub armor: f32,
    pub weapon: usize,
    /// Rounds currently in the magazine, and spare rounds carried.
    pub ammo: [u32; 6],
    pub reserve: [u32; 6],
    pub fire_cd: f32,
    pub reload_t: f32,
    /// Index into `Game::cars` while driving.
    pub car: Option<usize>,
    pub crouch: bool,
    pub crawl: bool,
    /// Dodge-roll timer (i-frames while > 0).
    pub roll_t: f32,
    pub roll_dir: f32,
    pub walk_phase: f32,
    pub walk_amt: f32,
    pub money: f32,
    pub in_water: bool,
    pub dead: bool,
    pub respawn_t: f32,
    /// Recoil applied to the camera, decays over time.
    pub recoil: f32,
    pub hurt_flash: f32,
    pub aim_blend: f32,
    pub shots_fired: u32,
}

impl Player {
    pub fn new(spawn: Vec3) -> Player {
        Player {
            pos: spawn,
            vel: Vec3::ZERO,
            yaw: 0.0,
            on_ground: true,
            health: 100.0,
            armor: 0.0,
            weapon: 2,
            ammo: [0, 0, 12, 30, 1, 5],
            reserve: [0, 0, 60, 150, 6, 20],
            fire_cd: 0.0,
            reload_t: 0.0,
            car: None,
            crouch: false,
            crawl: false,
            roll_t: 0.0,
            roll_dir: 1.0,
            walk_phase: 0.0,
            walk_amt: 0.0,
            money: 0.0,
            in_water: false,
            dead: false,
            respawn_t: 0.0,
            recoil: 0.0,
            hurt_flash: 0.0,
            aim_blend: 0.0,
            shots_fired: 0,
        }
    }

    pub fn pose(&self) -> PedPose {
        PedPose {
            walk_phase: self.walk_phase,
            walk_amt: self.walk_amt,
            crouch: if self.crawl {
                1.0
            } else if self.crouch {
                0.5
            } else if self.roll_t > 0.0 {
                0.8
            } else {
                0.0
            },
            aim: self.aim_blend,
            seated: self.car.is_some(),
            // The hero carries whatever slot the HUD shows.
            weapon: self.weapon as u8,
        }
    }

    pub fn eye(&self) -> Vec3 {
        Vec3::new(self.pos.x, self.pos.y + if self.crouch || self.crawl { 1.05 } else { 1.55 }, self.pos.z)
    }
}

/// Move a walking body with collision against the city and the water edge.
///
/// `wish` is a world-space direction (already scaled by the desired speed).
pub fn step_body(world: &World, pos: &mut Vec3, vel: &mut Vec3, wish: Vec3, dt: f32, on_ground: &mut bool, radius: f32) {
    // Horizontal control: accelerate hard toward the wish velocity.
    let accel = if *on_ground { 46.0 } else { 14.0 };
    vel.x = move_toward(vel.x, wish.x, accel * dt);
    vel.z = move_toward(vel.z, wish.z, accel * dt);

    // Gravity.
    vel.y -= GRAVITY * dt;

    let mut nx = pos.x + vel.x * dt;
    let mut nz = pos.z + vel.z * dt;

    // Buildings.
    let (rx, rz) = world.resolve_circle(nx, nz, radius);
    if (rx - nx).abs() > 1e-4 || (rz - nz).abs() > 1e-4 {
        // Kill the velocity component that pushed into the wall.
        let pushed_x = rx - nx;
        let pushed_z = rz - nz;
        if pushed_x.abs() > 1e-3 {
            vel.x = 0.0;
        }
        if pushed_z.abs() > 1e-3 {
            vel.z = 0.0;
        }
        nx = rx;
        nz = rz;
    }

    // Keep walkers out of deep water: they stop at the bank. A bridge deck
    // over the channel is solid ground, not water.
    if is_open_water(nx, nz) && !is_open_water(pos.x, pos.z) {
        nx = pos.x;
        nz = pos.z;
        vel.x = 0.0;
        vel.z = 0.0;
    }

    pos.x = nx;
    pos.z = nz;

    // Vertical.
    let surface = ground_y(pos.x, pos.z).unwrap_or(-2.0);
    pos.y += vel.y * dt;
    if pos.y <= surface {
        pos.y = surface;
        vel.y = 0.0;
        *on_ground = true;
    } else {
        *on_ground = false;
    }
}

// ---------------------------------------------------------------------------
// NPCs
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NpcKind {
    Ped,
    Cop,
    Gang,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NpcState {
    Wander,
    Flee,
    Chase,
    Shoot,
    Patrol,
    /// Standing your ground: cops and gang crews trading shots.
    Brawl,
}

#[derive(Clone)]
pub struct Npc {
    pub pos: Vec3,
    pub vel: Vec3,
    pub yaw: f32,
    pub kind: NpcKind,
    pub look: PedLook,
    pub health: f32,
    pub state: NpcState,
    /// Where the NPC is heading (or its post when standing still).
    pub goal: Vec3,
    pub walk_phase: f32,
    pub walk_amt: f32,
    pub fire_cd: f32,
    pub dead: bool,
    pub dead_t: f32,
    /// Gang territory id, 0 for non-gang.
    pub gang: u8,
    pub on_ground: bool,
    pub think_t: f32,
    pub aim: f32,
    /// Temporary stun / flinch timer.
    pub hurt_t: f32,
    /// Index of the NPC this one is fighting, when it is not the player.
    pub target_npc: Option<u32>,
}

impl Npc {
    pub fn pose(&self) -> PedPose {
        PedPose {
            walk_phase: self.walk_phase,
            walk_amt: self.walk_amt,
            crouch: if self.dead { 1.0 } else { 0.0 },
            aim: self.aim,
            seated: false,
            weapon: match self.kind {
                NpcKind::Cop | NpcKind::Gang => 2,
                NpcKind::Ped => 0,
            },
        }
    }

    pub fn eye(&self) -> Vec3 {
        Vec3::new(self.pos.x, self.pos.y + 1.5, self.pos.z)
    }

    pub fn is_hostile(&self) -> bool {
        matches!(self.kind, NpcKind::Cop | NpcKind::Gang)
    }
}

// ---------------------------------------------------------------------------
// Vehicles
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CarRole {
    Traffic,
    Parked,
    Police,
    Player,
}

#[derive(Clone)]
pub struct Car {
    pub pos: Vec3,
    pub yaw: f32,
    /// Forward speed in m/s (negative when reversing).
    pub speed: f32,
    /// Steering angle, -1..1.
    pub steer: f32,
    pub spec: CarSpec,
    pub role: CarRole,
    pub health: f32,
    pub max_health: f32,
    /// Driver NPC index while the car is on the road.
    pub driver: Option<usize>,
    /// Traffic graph position.
    pub from_node: usize,
    pub to_node: usize,
    pub wheel_spin: f32,
    pub roll: f32,
    pub pitch: f32,
    pub light_phase: f32,
    pub burning: f32,
    pub dead: bool,
    pub dead_t: f32,
    /// Distance travelled, for the odometer / HUD.
    pub odo: f32,
    /// AI driver seated in the cabin, visible through the glass.
    pub driver_look: Option<crate::prefab::PedLook>,
    /// Officers this patrol car has dropped off.
    pub deployed: u32,
}

impl Car {
    pub fn half_length(&self) -> f32 {
        self.spec.kind.length() * 0.5
    }

    pub fn half_width(&self) -> f32 {
        self.spec.kind.width() * 0.5
    }

    pub fn forward(&self) -> Vec3 {
        Vec3::from_yaw(self.yaw)
    }

    pub fn velocity(&self) -> Vec3 {
        self.forward() * self.speed
    }

    pub fn pose(&self) -> crate::prefab::CarPose {
        crate::prefab::CarPose {
            pos: self.pos,
            yaw: self.yaw,
            roll: self.roll,
            pitch: self.pitch,
            wheel_spin: self.wheel_spin,
            steer: self.steer * 0.5,
            damage: 1.0 - clamp(self.health / self.max_health, 0.0, 1.0),
            light_phase: self.light_phase,
        }
    }

    /// Corners of the car footprint in world space (for collision tests).
    pub fn corners(&self) -> [Vec3; 4] {
        let f = self.forward();
        let r = Vec3::new(f.z, 0.0, -f.x);
        let hl = self.half_length();
        let hw = self.half_width();
        [
            self.pos + f * hl + r * hw,
            self.pos + f * hl - r * hw,
            self.pos - f * hl + r * hw,
            self.pos - f * hl - r * hw,
        ]
    }
}

/// Arcade driving: throttle/brake along the heading, steering proportional to speed.
///
/// Returns true when the car hit something solid this step.
#[allow(clippy::too_many_arguments)]
pub fn drive_car(world: &World, car: &mut Car, throttle: f32, steer_in: f32, handbrake: bool, dt: f32) -> bool {
    let h = car.spec.handling;
    let max_speed = 26.0 * h;
    let reverse_speed = 8.0 * h;

    // Steering rate falls off with speed so fast driving stays controllable.
    let speed_abs = car.speed.abs();
    let steer_rate = (2.6 - (speed_abs / max_speed) * 0.9).max(0.7);
    car.steer = move_toward(car.steer, clamp(steer_in, -1.0, 1.0), steer_rate * dt);

    // Longitudinal.
    if handbrake {
        car.speed = move_toward(car.speed, 0.0, 26.0 * dt);
    } else if throttle > 0.01 {
        let accel = 11.0 * h * throttle;
        car.speed += accel * dt;
    } else if throttle < -0.01 {
        car.speed += 9.0 * h * throttle * dt;
    } else {
        // Engine braking.
        car.speed = move_toward(car.speed, 0.0, 5.0 * dt);
    }
    // Drag.
    car.speed -= car.speed * 0.55 * dt;
    car.speed = clamp(car.speed, -reverse_speed, max_speed);
    if car.speed.abs() < 0.05 {
        car.speed = 0.0;
    }

    // Heading: steering only bites while moving.
    let turn = car.steer * (speed_abs / max_speed).sqrt() * 2.4 * car.speed.signum();
    car.yaw += turn * dt;

    // Advance.
    let f = car.forward();
    let nx = car.pos.x + f.x * car.speed * dt;
    let nz = car.pos.z + f.z * car.speed * dt;
    let mut hit = false;

    // Building collision: test the four corners plus the centre.
    let r = car.half_width().max(0.9);
    let probe = [
        (nx + f.x * car.half_length(), nz + f.z * car.half_length()),
        (nx - f.x * car.half_length(), nz - f.z * car.half_length()),
        (nx, nz),
    ];
    for (px, pz) in probe {
        if world.blocked(px, pz, r * 0.62) {
            hit = true;
            break;
        }
    }
    if hit {
        car.speed *= -0.22;
        return true;
    }

    // Water: cars cannot drive off a quay (bridge decks are solid).
    if is_open_water(nx, nz) && !is_open_water(car.pos.x, car.pos.z) {
        car.speed *= -0.25;
        return true;
    }

    // Follow the bridge deck.
    let deck = ground_y(nx, nz).unwrap_or(0.0);
    let rise = deck - car.pos.y;
    car.pitch = crate::math::lerp(car.pitch, clamp(rise * 1.4, -0.22, 0.22), dt * 6.0);

    car.pos.x = nx;
    car.pos.z = nz;
    car.pos.y = crate::math::lerp(car.pos.y, deck, clamp(dt * 9.0, 0.0, 1.0));

    // Body roll while cornering.
    let target_roll = -car.steer * (speed_abs / max_speed) * 0.11;
    car.roll = crate::math::lerp(car.roll, target_roll, clamp(dt * 7.0, 0.0, 1.0));

    car.wheel_spin += car.speed * dt / car.spec.kind.wheel_radius();
    car.light_phase += dt;
    car.odo += car.speed.abs() * dt;
    false
}

// ---------------------------------------------------------------------------
// Projectiles & particles
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ProjKind {
    Bullet,
    Grenade,
}

#[derive(Clone)]
pub struct Projectile {
    pub kind: ProjKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    pub damage: f32,
    /// Who fired it: true = the player.
    pub from_player: bool,
    pub color: [f32; 3],
    /// Tracer end points, so the renderer can draw the shot.
    pub tracer_from: Vec3,
    pub tracer_life: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FxKind {
    Smoke,
    Spark,
    Blood,
    Dust,
    Glass,
    Steam,
}

#[derive(Clone)]
pub struct Fx {
    pub kind: FxKind,
    pub pos: Vec3,
    pub vel: Vec3,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color: [f32; 3],
}

/// A floating pickup (health, armour, ammo, cash).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PickupKind {
    Health,
    Armor,
    Ammo,
    Cash,
}

#[derive(Clone)]
pub struct Pickup {
    pub kind: PickupKind,
    pub pos: Vec3,
    pub taken: bool,
    pub spawn_t: f32,
    pub amount: f32,
}

/// A short-lived floating number for the HUD/world feedback.
#[derive(Clone)]
pub struct FloatText {
    pub pos: Vec3,
    pub text: String,
    pub color: [f32; 3],
    pub life: f32,
}

/// Nearest hostile or pedestrian within `radius`, optionally filtered.
pub fn nearest_npc(npcs: &[Npc], from: Vec3, radius: f32, filter: impl Fn(&Npc) -> bool) -> Option<usize> {
    let mut best = None;
    let mut best_d = radius * radius;
    for (i, n) in npcs.iter().enumerate() {
        if n.dead || !filter(n) {
            continue;
        }
        let d = (n.pos.x - from.x).powi(2) + (n.pos.z - from.z).powi(2);
        if d < best_d {
            best_d = d;
            best = Some(i);
        }
    }
    best
}

/// Turn a body smoothly toward a heading.
#[inline]
pub fn face(player_yaw: f32, target_yaw: f32, dt: f32, rate: f32) -> f32 {
    approach_angle(player_yaw, target_yaw, rate * dt)
}

/// Signed angle from `yaw` to the direction of `target` (flat).
#[inline]
pub fn bearing_from(pos: Vec3, target: Vec3) -> f32 {
    let dx = target.x - pos.x;
    let dz = target.z - pos.z;
    dx.atan2(dz)
}

#[inline]
pub fn bearing_error(yaw: f32, pos: Vec3, target: Vec3) -> f32 {
    angle_delta(yaw, bearing_from(pos, target))
}

/// Is `kind` a car that should be spawned as emergency traffic?
pub fn is_police_kind(k: CarKind) -> bool {
    matches!(k, CarKind::Police | CarKind::Fbi)
}

/// Default player look.
pub fn player_look() -> PedLook {
    crate::prefab::claude_look()
}
