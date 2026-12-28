//! Game state and the per-frame simulation step.

pub mod combat;
pub mod entities;
mod lcs;

pub mod input;
pub mod mission;

use crate::math::{angle_delta, approach_angle, clamp, lerp, move_toward, Vec3};
use crate::prefab::{cop_look, mobster_look, random_car_spec, random_look, thug_look, CarSpec, DynMesh, PedLook};
use crate::rng::Rng;
use crate::world::gen::generate;
use crate::world::{self, is_water, World};

use combat::{weapon, WeaponKind, WEAPONS};
use input::{code_to_char, Action, Bindings, KeyResult, ALL_ACTIONS};
use entities::*;
use mission::Mission;

pub const CAM_SENS_X: f32 = 0.0032;
pub const CAM_SENS_Y: f32 = 0.0028;
pub const PITCH_MIN: f32 = -0.28;
pub const PITCH_MAX: f32 = 1.05;

/// Third-person orbit camera.
#[derive(Clone)]
pub struct Camera {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub pos: Vec3,
    pub target: Vec3,
    pub fov: f32,
    /// 0..1 blend into the sniper scope.
    pub scope: f32,
    /// Sideways offset (metres) putting the hero left of the reticle.
    pub shoulder: f32,
}

impl Camera {
    pub fn forward(&self) -> Vec3 {
        Vec3::new(self.yaw.sin() * self.pitch.cos(), -self.pitch.sin(), self.yaw.cos() * self.pitch.cos())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weather {
    Clear,
    Overcast,
    Rain,
    Storm,
}

impl Weather {
    pub fn label(self) -> &'static str {
        match self {
            Weather::Clear => "CLEAR",
            Weather::Overcast => "OVERCAST",
            Weather::Rain => "RAIN",
            Weather::Storm => "STORM",
        }
    }

    /// How much the clouds dim the sun (0 = full sun).
    pub fn gloom(self) -> f32 {
        match self {
            Weather::Clear => 0.06,
            Weather::Overcast => 0.34,
            Weather::Rain => 0.5,
            Weather::Storm => 0.68,
        }
    }

    pub fn rain_amount(self) -> f32 {
        match self {
            Weather::Clear => 0.0,
            Weather::Overcast => 0.0,
            Weather::Rain => 0.75,
            Weather::Storm => 1.0,
        }
    }
}

/// One-shot sound cues queued by the simulation for the platform audio layer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sound {
    /// 9mm / AK shot.
    Gunshot,
    /// Heavy rifle crack.
    Sniper,
    MeleeHit,
    /// Explosion (grenade or a car going up).
    Explosion,
    /// A body hitting the tarmac.
    BodyHit,
    CarCrash,
    /// The player takes damage.
    PlayerHurt,
    /// Something was picked up.
    Pickup,
    /// A car horn, played when a police cruiser spots you.
    Siren,
    /// Mission completed.
    Success,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BlipKind {
    Dot,
    Square,
    Mission,
}

/// A HUD blip drawn on the radar.
#[derive(Clone, Copy, Debug)]
pub struct Blip {
    pub pos: Vec3,
    pub color: [f32; 3],
    pub kind: BlipKind,
}

/// Snapshot of everything the HUD needs to draw, rebuilt each frame.
#[derive(Clone, Default)]
pub struct HudState {
    pub money: f32,
    pub health: f32,
    pub armor: f32,
    pub wanted: u32,
    pub weapon_name: String,
    pub ammo_clip: u32,
    pub ammo_reserve: u32,
    pub reloading: f32,
    pub clock: String,
    pub weather: String,
    pub speed_kmh: f32,
    pub car_name: String,
    pub in_car: bool,
    pub mission_title: String,
    pub mission_detail: String,
    pub district: String,
    pub blips: Vec<Blip>,
    /// Big centre-screen text (WASTED, BUSTED, MISSION PASSED), empty when none.
    pub banner: &'static str,
    /// Locked target: head position and remaining health 0..1.
    pub lock: Option<(Vec3, f32)>,
    pub wanted_decay: f32,
}

pub struct Game {
    pub world: World,
    pub player: Player,
    pub npcs: Vec<Npc>,
    pub cars: Vec<Car>,
    pub projectiles: Vec<Projectile>,
    pub fx: Vec<Fx>,
    pub pickups: Vec<Pickup>,
    pub floats: Vec<FloatText>,
    pub camera: Camera,
    pub rng: Rng,
    /// Hours since midnight.
    pub clock: f32,
    pub weather: Weather,
    /// Wanted level as a float so it can decay smoothly.
    pub wanted: f32,
    pub mission: Mission,
    pub hud_visible: bool,
    pub elapsed: f32,
    pub player_look: PedLook,
    pub seed: u32,
    pub deaths: u32,
    pub hurt_flash: f32,
    pub hud: HudState,
    /// Gang members killed by the player so far.
    pub gang_kills: u32,
    /// Sound cues queued this frame; the platform layer drains them.
    pub sounds: Vec<Sound>,
    /// Auto-aim lock: NPC index and its last position.
    pub lock: Option<(usize, Vec3)>,
    pub bust_t: f32,
    pub busted: bool,
    /// Pay 'n' Spray garage.
    pub spray: Vec3,
    in_spray: bool,

    /// Current keyboard bindings (rebindable from the settings menu).
    pub bindings: Bindings,
    /// Settings overlay: pauses the world while open.
    pub menu_open: bool,
    /// Highlighted row of the settings menu.
    pub menu_sel: usize,
    /// Action currently waiting for a new key.
    pub rebinding: Option<Action>,
    /// World point the weapon reticle is locked onto, if any.
    pub aim_target: Option<Vec3>,
    /// Bumped whenever the key bindings change, so the shell can persist them.
    pub bindings_version: u32,
    /// Cheat console (` opens it; typing a command and Enter runs it).
    pub cheat_open: bool,
    pub cheat_text: String,
    /// Result of the last cheat, shown for a couple of seconds.
    pub cheat_message: String,
    pub cheat_message_t: f32,
}

impl Game {
    pub fn new(seed: u32) -> Game {
        let build = generate(seed);
        let world = build.world;
        let spawn = world.spawn;

        let mut game = Game {
            world,
            player: Player::new(spawn),
            npcs: Vec::new(),
            cars: Vec::new(),
            projectiles: Vec::new(),
            fx: Vec::new(),
            pickups: Vec::new(),
            floats: Vec::new(),
            camera: Camera {
                yaw: 0.0,
                pitch: 0.3,
                dist: 6.4,
                pos: spawn + Vec3::new(0.0, 3.0, -6.0),
                target: spawn,
                fov: 62f32.to_radians(),
                scope: 0.0,
                shoulder: 0.0,
            },
            rng: Rng::new(seed ^ 0xA5A5_1234),
            clock: 18.5,
            weather: Weather::Overcast,
            wanted: 0.0,
            mission: Mission::new(seed),
            hud_visible: true,
            elapsed: 0.0,
            player_look: crate::prefab::claude_look(),
            seed,
            deaths: 0,
            hurt_flash: 0.0,
            hud: HudState::default(),
            gang_kills: 0,
            sounds: Vec::new(),
            lock: None,
            bust_t: 0.0,
            busted: false,
            spray: Vec3::ZERO,
            in_spray: false,

            bindings: Bindings::default(),
            menu_open: false,
            menu_sel: 0,
            rebinding: None,
            aim_target: None,
            bindings_version: 0,
            cheat_open: false,
            cheat_text: String::new(),
            cheat_message: String::new(),
            cheat_message_t: 0.0,
        };
        game.spray = game.find_spray();
        game.spawn_city_life();
        game.snap_camera();
        game.refresh_hud();
        game
    }

    // -----------------------------------------------------------------
    // Spawning
    // -----------------------------------------------------------------

    fn spawn_city_life(&mut self) {
        let nodes = self.world.nodes.len();

        // --- pedestrians ---
        for _ in 0..72 {
            let p = self.world.random_land_point(&mut self.rng, self.player.pos, 14.0);
            let look = random_look(&mut self.rng);
            let goal = self.world.random_land_point(&mut self.rng, p, 12.0);
            self.npcs.push(Npc {
                pos: p,
                vel: Vec3::ZERO,
                yaw: self.rng.range(-3.1, 3.1),
                kind: NpcKind::Ped,
                look,
                health: 40.0,
                state: NpcState::Wander,
                goal,
                walk_phase: self.rng.range(0.0, 6.0),
                walk_amt: 1.0,
                fire_cd: 0.0,
                dead: false,
                dead_t: 0.0,
                gang: 0,
                on_ground: true,
                think_t: self.rng.range(0.0, 4.0),
                aim: 0.0,
                hurt_t: 0.0,
                target_npc: None,
            });
        }

        // --- cops on patrol ---
        for _ in 0..16 {
            let n = self.world.nodes[(self.rng.next_u32() as usize) % nodes];
            let p = Vec3::new(n.x + self.rng.range(-4.0, 4.0), 0.0, n.z + self.rng.range(-4.0, 4.0));
            let goal = self.world.random_road_point(&mut self.rng, p, 20.0);
            self.npcs.push(Npc {
                pos: p,
                vel: Vec3::ZERO,
                yaw: self.rng.range(-3.1, 3.1),
                kind: NpcKind::Cop,
                look: cop_look(),
                health: 70.0,
                state: NpcState::Patrol,
                goal,
                walk_phase: self.rng.range(0.0, 6.0),
                walk_amt: 0.7,
                fire_cd: 0.0,
                dead: false,
                dead_t: 0.0,
                gang: 0,
                on_ground: true,
                think_t: self.rng.range(0.0, 3.0),
                aim: 0.0,
                hurt_t: 0.0,
                target_npc: None,
            });
        }

        // --- gang members ---
        for _ in 0..18 {
            let gang = (self.rng.next_u32() % 3) as u8 + 1;
            let p = self.world.random_land_point(&mut self.rng, self.player.pos, 26.0);
            let look = if self.rng.chance(0.25) {
                mobster_look()
            } else {
                thug_look(&mut self.rng)
            };
            self.npcs.push(Npc {
                pos: p,
                vel: Vec3::ZERO,
                yaw: self.rng.range(-3.1, 3.1),
                kind: NpcKind::Gang,
                look,
                health: 60.0,
                state: NpcState::Patrol,
                goal: p,
                walk_phase: self.rng.range(0.0, 6.0),
                walk_amt: 0.0,
                fire_cd: 0.0,
                dead: false,
                dead_t: 0.0,
                gang,
                on_ground: true,
                think_t: self.rng.range(0.0, 3.0),
                aim: 0.0,
                hurt_t: 0.0,
                target_npc: None,
            });
        }

        // --- traffic ---
        for _ in 0..26 {
            let start = (self.rng.next_u32() as usize) % nodes;
            if self.world.neighbours[start].len() < 2 {
                continue;
            }
            let (next, _) = self.world.neighbours[start][0];
            let spec = random_car_spec(&mut self.rng);
            let n = self.world.nodes[start];
            self.cars.push(Car {
                pos: Vec3::new(n.x, n.y, n.z),
                yaw: 0.0,
                speed: self.rng.range(6.0, 12.0),
                steer: 0.0,
                spec,
                role: CarRole::Traffic,
                health: 100.0,
                max_health: 100.0,
                driver: None,
                from_node: start,
                to_node: next as usize,
                wheel_spin: 0.0,
                roll: 0.0,
                pitch: 0.0,
                light_phase: self.rng.range(0.0, 3.0),
                burning: 0.0,
                dead: false,
                dead_t: 0.0,
                odo: 0.0,
                driver_look: Some(random_look(&mut self.rng)),
                deployed: 0,
            });
        }

        // --- parked cars ---
        for _ in 0..14 {
            let idx = (self.rng.next_u32() as usize) % nodes;
            let (nx, nz) = (self.world.nodes[idx].x, self.world.nodes[idx].z);
            let ang = (self.rng.next_u32() % 4) as usize;
            let (ox, oz) = match ang {
                0 => (0.0, -9.0),
                1 => (9.0, 0.0),
                2 => (0.0, 9.0),
                _ => (-9.0, 0.0),
            };
            let (px, pz) = (nx + ox, nz + oz);
            if is_water(px, pz) || self.world.blocked(px, pz, 2.0) {
                continue;
            }
            let spec = random_car_spec(&mut self.rng);
            let yaw = (ang as f32) * core::f32::consts::FRAC_PI_2 + self.rng.range(-0.2, 0.2);
            self.cars.push(Car {
                pos: Vec3::new(px, 0.0, pz),
                yaw,
                speed: 0.0,
                steer: 0.0,
                spec,
                role: CarRole::Parked,
                health: 100.0,
                max_health: 100.0,
                driver: None,
                from_node: 0,
                to_node: 0,
                wheel_spin: 0.0,
                roll: 0.0,
                pitch: 0.0,
                light_phase: 0.0,
                burning: 0.0,
                dead: false,
                dead_t: 0.0,
                odo: 0.0,
                driver_look: Some(random_look(&mut self.rng)),
                deployed: 0,
            });
        }
    }

    pub fn snap_camera(&mut self) {
        let pivot = self.player.pos + Vec3::new(0.0, 1.5, 0.0);
        let off = Vec3::new(
            -self.camera.yaw.sin() * self.camera.pitch.cos(),
            self.camera.pitch.sin(),
            -self.camera.yaw.cos() * self.camera.pitch.cos(),
        ) * self.camera.dist;
        let right = Vec3::new(-self.camera.yaw.cos(), 0.0, self.camera.yaw.sin());
        let shift = right * self.camera.shoulder;
        self.camera.target = pivot + shift;
        self.camera.pos = pivot + off + shift;
    }

    // -----------------------------------------------------------------
    // Main step
    // -----------------------------------------------------------------

    pub fn update(&mut self, dt: f32, input: &InputState) {
        self.cheat_message_t = (self.cheat_message_t - dt).max(0.0);
        let dt = clamp(dt, 0.0, 0.05);
        if dt <= 0.0 || self.menu_open || self.cheat_open {
            return;
        }
        self.elapsed += dt;

        // One game hour every 45 real seconds.
        self.clock = (self.clock + dt * (24.0 / 45.0)) % 24.0;

        if input.toggle_hud {
            self.hud_visible = !self.hud_visible;
        }
        if input.toggle_weather {
            self.weather = match self.weather {
                Weather::Clear => Weather::Overcast,
                Weather::Overcast => Weather::Rain,
                Weather::Rain => Weather::Storm,
                Weather::Storm => Weather::Clear,
            };
        }

        let mut input = *input;
        self.update_lock(dt, &mut input);
        let input = &input;
        self.update_player(dt, input);
        self.update_camera(dt, input);
        self.update_traffic(dt);
        self.update_npcs(dt);
        self.update_projectiles(dt);
        self.update_fx(dt);
        self.update_pickups(dt);
        self.update_wanted(dt);
        self.update_arrest(dt);
        self.update_spray();

        // What the reticle is locked onto this frame.
        self.aim_target = self.compute_aim_target();
        // Take the mission out so it can mutate the rest of the game.
        let mut mission = core::mem::take(&mut self.mission);
        mission.update(self, dt);
        self.mission = mission;
        self.hurt_flash = (self.hurt_flash - dt * 2.4).max(0.0);
        self.refresh_hud();
    }

    // -----------------------------------------------------------------
    // Player
    // -----------------------------------------------------------------

    fn update_player(&mut self, dt: f32, input: &InputState) {
        self.player.fire_cd = (self.player.fire_cd - dt).max(0.0);
        self.player.roll_t = (self.player.roll_t - dt).max(0.0);
        self.player.recoil = (self.player.recoil - dt * 0.9).max(0.0);

        if self.player.dead {
            self.player.respawn_t -= dt;
            if self.player.respawn_t <= 0.0 {
                self.respawn_player();
            }
            return;
        }

        if self.player.reload_t > 0.0 {
            self.player.reload_t -= dt;
            if self.player.reload_t <= 0.0 {
                self.finish_reload();
            }
        }

        if let Some(w) = input.weapon_sel {
            if w < WEAPONS.len() {
                self.player.weapon = w;
                self.player.reload_t = 0.0;
            }
        }
        if input.cycle != 0 {
            let n = WEAPONS.len() as i32;
            self.player.weapon = (((self.player.weapon as i32 + input.cycle) % n + n) % n) as usize;
            self.player.reload_t = 0.0;
        }
        if input.reload {
            self.start_reload();
        }

        if self.player.car.is_some() {
            self.player_in_car(dt, input);
        } else {
            self.player_on_foot(dt, input);
        }

        if input.enter {
            if self.player.car.is_some() {
                self.exit_car();
            } else {
                self.try_enter_car();
            }
        }
    }

    fn player_on_foot(&mut self, dt: f32, input: &InputState) {
        let cam_yaw = self.camera.yaw;
        let fwd = Vec3::from_yaw(cam_yaw);
        // Screen-right is `cross(forward, up)`, i.e. (-fz, 0, fx): with the
        // camera looking along +Z, +X is on the LEFT of the screen.
        let right = Vec3::new(-fwd.z, 0.0, fwd.x);

        let mut wish = fwd * input.forward + right * input.strafe;
        let mag = wish.len();
        if mag > 1.0 {
            wish = wish * (1.0 / mag);
        }

        let mut speed = if input.crouch || input.crawl {
            1.7
        } else if input.sprint {
            PLAYER_RUN
        } else {
            PLAYER_WALK
        };
        if self.player.in_water {
            speed *= 0.55;
        }
        if self.player.roll_t > 0.0 {
            wish = Vec3::from_yaw(self.player.yaw) * self.player.roll_dir;
            speed = 9.5;
        }

        let wish_vel = wish * speed;
        let mut pos = self.player.pos;
        let mut vel = self.player.vel;
        let mut on_ground = self.player.on_ground;

        if input.jump && on_ground && self.player.roll_t <= 0.0 && !self.player.in_water {
            vel.y = JUMP_SPEED;
            on_ground = false;
        }
        if input.roll && self.player.roll_t <= 0.0 && on_ground {
            self.player.roll_t = 0.42;
            self.player.roll_dir = if input.strafe.abs() > 0.1 {
                input.strafe.signum()
            } else {
                1.0
            };
        }

        if is_water(pos.x, pos.z) && world::bridge_deck(pos.x, pos.z).is_none() {
            self.player.in_water = true;
            vel.y = 0.0;
            pos.y = move_toward(pos.y, -0.55, 4.0 * dt);
            on_ground = true;
        } else {
            self.player.in_water = false;
        }

        step_body(&self.world, &mut pos, &mut vel, wish_vel, dt, &mut on_ground, PLAYER_RADIUS);

        let lim = world::WORLD_HALF + 40.0;
        pos.x = clamp(pos.x, -lim, lim);
        pos.z = clamp(pos.z, -lim, lim);

        self.player.pos = pos;
        self.player.vel = vel;
        self.player.on_ground = on_ground;

        let planar = vel.len_xz();
        if input.aim {
            self.player.yaw = approach_angle(self.player.yaw, cam_yaw, 9.0 * dt);
        } else if planar > 0.4 {
            let target = vel.x.atan2(vel.z);
            self.player.yaw = approach_angle(self.player.yaw, target, 12.0 * dt);
        }

        let stride = planar / PLAYER_RUN;
        self.player.walk_phase += planar * dt * 2.1;
        self.player.walk_amt = move_toward(self.player.walk_amt, clamp(stride * 1.6, 0.0, 1.0), 6.0 * dt);
        self.player.aim_blend = move_toward(
            self.player.aim_blend,
            if input.aim && !combat::is_melee(self.player.weapon) { 1.0 } else { 0.0 },
            7.0 * dt,
        );
        self.player.crouch = input.crouch;
        self.player.crawl = input.crawl;

        if input.fire {
            self.try_fire(input.aim);
        }
    }

    fn player_in_car(&mut self, dt: f32, input: &InputState) {
        let idx = match self.player.car {
            Some(i) if i < self.cars.len() && !self.cars[i].dead => i,
            _ => {
                self.player.car = None;
                return;
            }
        };

        let mut car = self.cars[idx].clone();
        // `drive_car` turns toward +yaw when `steer` is positive, and +yaw is
        // screen-left once the camera sits behind the car. Negate so "right"
        // on the keyboard really turns right.
        let crashed = drive_car(&self.world, &mut car, input.forward, -input.strafe, input.jump, dt);
        self.cars[idx] = car;
        if crashed {
            self.sounds.push(Sound::CarCrash);
            self.damage_car(idx, 4.0, true);
        }

        self.run_over(idx);
        let car = &self.cars[idx];
        self.player.pos = car.pos + Vec3::new(0.0, car.spec.kind.height() * 0.42, 0.0);
        self.player.yaw = car.yaw;
        self.player.vel = Vec3::ZERO;

        if input.fire {
            self.try_fire(input.aim);
        }
    }

    fn try_enter_car(&mut self) {
        let p = self.player.pos;
        let mut best = None;
        let mut best_d = 3.6f32 * 3.6;
        for (i, c) in self.cars.iter().enumerate() {
            if c.dead {
                continue;
            }
            let d = (c.pos.x - p.x).powi(2) + (c.pos.z - p.z).powi(2);
            if d < best_d {
                best_d = d;
                best = Some(i);
            }
        }
        let Some(i) = best else { return };
        if let Some(d) = self.cars[i].driver.take() {
            if d < self.npcs.len() {
                let cpos = self.cars[i].pos;
                self.npcs[d].pos = cpos + Vec3::new(2.0, 0.0, 0.0);
                self.npcs[d].state = NpcState::Flee;
                let goal = self.world.random_land_point(&mut self.rng, cpos, 30.0);
                self.npcs[d].goal = goal;
            }
        }
        self.cars[i].role = CarRole::Player;
        // Start the chase camera behind the car straight away.
        self.camera.yaw = self.cars[i].yaw;
        // The driver bails out beside the door and runs for it.
        if self.cars[i].driver_look.take().is_some() {
            let cpos = self.cars[i].pos;
            let f = self.cars[i].forward();
            let side = Vec3::new(f.z, 0.0, -f.x) * (self.cars[i].half_width() + 1.1);
            let spawn = cpos + side;
            let goal = self.world.random_land_point(&mut self.rng, spawn, 30.0);
            let look = random_look(&mut self.rng);
            self.npcs.push(Npc {
                pos: spawn,
                vel: Vec3::ZERO,
                yaw: self.cars[i].yaw,
                kind: NpcKind::Ped,
                look,
                health: 40.0,
                state: NpcState::Flee,
                goal,
                walk_phase: 0.0,
                walk_amt: 1.0,
                fire_cd: 0.0,
                dead: false,
                dead_t: 0.0,
                gang: 0,
                on_ground: true,
                think_t: 0.0,
                aim: 0.0,
                hurt_t: 0.0,
                target_npc: None,
            });
        }
        self.player.car = Some(i);
    }

    fn exit_car(&mut self) {
        let Some(i) = self.player.car.take() else { return };
        if i >= self.cars.len() {
            return;
        }
        let car = &self.cars[i];
        let side = Vec3::new(car.forward().z, 0.0, -car.forward().x) * (car.half_width() + 0.9);
        let mut p = car.pos + side;
        let (rx, rz) = self.world.resolve_circle(p.x, p.z, PLAYER_RADIUS);
        p.x = rx;
        p.z = rz;
        p.y = world::ground_y(p.x, p.z).unwrap_or(0.0);
        if world::is_open_water(p.x, p.z) {
            p = car.pos;
        }
        self.player.pos = p;
        self.player.vel = Vec3::ZERO;
        if self.cars[i].role == CarRole::Player {
            self.cars[i].role = CarRole::Parked;
        }
        self.cars[i].speed = 0.0;
    }

    // -----------------------------------------------------------------
    // Weapons
    // -----------------------------------------------------------------

    fn start_reload(&mut self) {
        let slot = self.player.weapon;
        let w = weapon(slot);
        if !combat::uses_ammo(slot) || self.player.reload_t > 0.0 {
            return;
        }
        if self.player.ammo[slot] >= w.mag || self.player.reserve[slot] == 0 {
            return;
        }
        self.player.reload_t = w.reload;
    }

    fn finish_reload(&mut self) {
        let slot = self.player.weapon;
        let w = weapon(slot);
        if !combat::uses_ammo(slot) {
            return;
        }
        let need = w.mag.saturating_sub(self.player.ammo[slot]);
        let take = need.min(self.player.reserve[slot]);
        self.player.ammo[slot] += take;
        self.player.reserve[slot] -= take;
    }

    fn try_fire(&mut self, aiming: bool) {
        if self.player.fire_cd > 0.0 || self.player.reload_t > 0.0 {
            return;
        }
        let slot = self.player.weapon;
        let w = *weapon(slot);

        match w.kind {
            WeaponKind::Melee => {
                self.player.fire_cd = w.cooldown;
                self.sounds.push(Sound::MeleeHit);
                self.melee_swing(slot);
            }
            WeaponKind::Gun => {
                if self.player.ammo[slot] == 0 {
                    self.start_reload();
                    return;
                }
                self.player.ammo[slot] -= 1;
                self.player.shots_fired += 1;
                self.player.fire_cd = w.cooldown;
                self.player.recoil += w.recoil;
                self.sounds.push(Sound::Gunshot);
                self.fire_gun(slot, aiming);
            }
            WeaponKind::Bomb => {
                if self.player.ammo[slot] == 0 {
                    self.start_reload();
                    return;
                }
                self.player.ammo[slot] -= 1;
                self.player.fire_cd = w.cooldown;
                self.throw_grenade();
            }
        }
    }

    fn melee_swing(&mut self, slot: usize) {
        let w = *weapon(slot);
        if w.noise > 40.0 {
            self.sounds.push(Sound::Sniper);
        }
        let origin = self.player.eye();
        let aim = Vec3::from_yaw(self.camera.yaw);
        let mut best: Option<usize> = None;
        let mut best_d = w.range + 0.6;
        for (i, n) in self.npcs.iter().enumerate() {
            if n.dead {
                continue;
            }
            let d = n.pos.dist_xz(self.player.pos);
            if d > best_d {
                continue;
            }
            let err = angle_delta(self.camera.yaw, bearing_from(self.player.pos, n.pos));
            if err.abs() < 1.0 {
                best_d = d;
                best = Some(i);
            }
        }
        if let Some(i) = best {
            self.damage_npc(i, w.damage, true, self.player.pos);
        } else if let Some(ci) = self.nearest_car_to(origin + aim * 1.4, 1.6) {
            self.damage_car(ci, 6.0, true);
        }
    }

    fn fire_gun(&mut self, slot: usize, aiming: bool) {
        let w = *weapon(slot);
        let origin = self.player.eye();
        let base_yaw = self.camera.yaw;
        let spread = if aiming { w.spread * 0.4 } else { w.spread };

        let cone = if aiming { combat::ASSIST_CONE_AIM } else { combat::ASSIST_CONE };
        let target = self
            .locked_aim()
            .or_else(|| self.find_assist_target(origin, base_yaw, w.range, cone));

        let dir = if let Some(t) = target {
            (t - origin).norm_or(Vec3::from_yaw(base_yaw))
        } else {
            let yaw = base_yaw + self.rng.gauss() * spread;
            let pitch = -self.camera.pitch + self.rng.gauss() * spread * 0.7;
            Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), yaw.cos() * pitch.cos())
                .norm_or(Vec3::from_yaw(base_yaw))
        };

        let muzzle = origin + dir * 0.7 + Vec3::new(0.0, -0.08, 0.0);
        self.fx.push(Fx {
            kind: FxKind::Spark,
            pos: muzzle,
            vel: Vec3::ZERO,
            life: 0.05,
            max_life: 0.05,
            size: 0.5,
            color: w.tracer,
        });

        let hit = self.raycast_shot(origin, dir, w.range);
        self.projectiles.push(Projectile {
            kind: ProjKind::Bullet,
            pos: origin,
            vel: dir * 300.0,
            life: 0.0001,
            damage: w.damage,
            from_player: true,
            color: w.tracer,
            tracer_from: origin + dir * 1.1,
            tracer_life: 0.07,
        });
        self.fx.push(Fx {
            kind: FxKind::Smoke,
            pos: hit.point,
            vel: Vec3::ZERO,
            life: 0.22,
            max_life: 0.22,
            size: 0.45,
            color: [0.7, 0.68, 0.62],
        });

        match hit.what {
            ShotHit::Npc(i, head) => {
                let dmg = if head { w.head_damage } else { w.damage };
                self.damage_npc(i, dmg, true, self.player.pos);
                for _ in 0..4 {
                    self.fx.push(Fx {
                        kind: FxKind::Blood,
                        pos: hit.point,
                        vel: Vec3::new(
                            self.rng.range(-1.5, 1.5),
                            self.rng.range(0.4, 2.0),
                            self.rng.range(-1.5, 1.5),
                        ),
                        life: 0.4,
                        max_life: 0.4,
                        size: 0.12,
                        color: [0.5, 0.05, 0.05],
                    });
                }
            }
            ShotHit::Car(i) => {
                self.damage_car(i, w.car_damage, true);
                for _ in 0..3 {
                    self.fx.push(Fx {
                        kind: FxKind::Spark,
                        pos: hit.point,
                        vel: Vec3::new(
                            self.rng.range(-2.0, 2.0),
                            self.rng.range(0.5, 2.5),
                            self.rng.range(-2.0, 2.0),
                        ),
                        life: 0.22,
                        max_life: 0.22,
                        size: 0.1,
                        color: [1.0, 0.8, 0.4],
                    });
                }
            }
            ShotHit::World => {}
        }

        self.add_wanted(0.055);
        self.alert_npcs(origin, 34.0);
    }

    fn throw_grenade(&mut self) {
        let origin = self.player.eye();
        let dir = Vec3::from_yaw(self.camera.yaw);
        self.projectiles.push(Projectile {
            kind: ProjKind::Grenade,
            pos: origin + dir * 0.6,
            vel: dir * 17.0 + Vec3::new(0.0, 5.0, 0.0),
            life: 2.4,
            damage: combat::BLAST_DAMAGE,
            from_player: true,
            color: [1.0, 0.6, 0.2],
            tracer_from: Vec3::ZERO,
            tracer_life: 0.0,
        });
    }

    /// Closest live target inside the auto-aim cone.
    fn find_assist_target(&self, origin: Vec3, yaw: f32, max_dist: f32, cone: f32) -> Option<Vec3> {
        let mut best = None;
        let mut best_score = f32::INFINITY;
        for n in &self.npcs {
            if n.dead {
                continue;
            }
            // Bystanders are only auto-aimed at once the player is wanted.
            if n.kind == NpcKind::Ped && self.wanted < 1.0 {
                continue;
            }
            let to = n.pos + Vec3::new(0.0, 1.1, 0.0) - origin;
            let d = to.len_xz();
            if d > max_dist || d < 0.5 {
                continue;
            }
            let err = angle_delta(yaw, to.x.atan2(to.z));
            if err.abs() > cone {
                continue;
            }
            let score = d + err.abs() * 60.0;
            if score < best_score {
                best_score = score;
                best = Some(n.eye());
            }
        }
        if best.is_none() && self.wanted >= 1.0 {
            let mut bd = max_dist.min(60.0);
            for c in &self.cars {
                if c.dead {
                    continue;
                }
                let to = c.pos - origin;
                let d = to.len_xz();
                if d > bd {
                    continue;
                }
                let err = angle_delta(yaw, to.x.atan2(to.z));
                if err.abs() < cone * 0.8 {
                    bd = d;
                    best = Some(c.pos + Vec3::new(0.0, 0.7, 0.0));
                }
            }
        }
        best
    }

    /// Trace a bullet through the world.
    fn raycast_shot(&self, origin: Vec3, dir: Vec3, range: f32) -> ShotResult {
        let flat = Vec3::new(dir.x, 0.0, dir.z).norm_or(Vec3::from_yaw(0.0));

        let mut best_npc: Option<(usize, bool, f32)> = None;
        for (i, n) in self.npcs.iter().enumerate() {
            if n.dead {
                continue;
            }
            // Horizontal miss distance only: `origin` is the eye, `n.pos` is
            // the feet, so subtracting them in 3D would always be ~1.5 m off.
            let to = Vec3::new(n.pos.x - origin.x, 0.0, n.pos.z - origin.z);
            let along = to.dot(flat);
            if along < 0.0 || along > range {
                continue;
            }
            let perp = (to - flat * along).len();
            if perp < 0.55 {
                // The round must also be at body height when it arrives.
                let y = origin.y + dir.y * along;
                if y < n.pos.y - 0.15 || y > n.pos.y + 1.95 {
                    continue;
                }
                let is_head = y > n.pos.y + 1.35;
                if best_npc.map(|(_, _, d)| along < d).unwrap_or(true) {
                    best_npc = Some((i, is_head, along));
                }
            }
        }

        let mut best_car: Option<(usize, f32)> = None;
        for (i, c) in self.cars.iter().enumerate() {
            if c.dead {
                continue;
            }
            let to = Vec3::new(c.pos.x - origin.x, 0.0, c.pos.z - origin.z);
            let along = to.dot(flat);
            if along < 0.0 || along > range {
                continue;
            }
            let perp = (to - flat * along).len();
            if perp < c.half_width() + 0.4 {
                let y = origin.y + dir.y * along;
                if y < c.pos.y - 0.2 || y > c.pos.y + c.spec.kind.height() + 0.2 {
                    continue;
                }
                if best_car.map(|(_, d)| along < d).unwrap_or(true) {
                    best_car = Some((i, along));
                }
            }
        }

        // Walls.
        let mut wall_t = range;
        let mut t = 2.0;
        while t < range {
            let p = origin + flat * t;
            if self.world.blocked(p.x, p.z, 0.35) {
                wall_t = t;
                break;
            }
            t += 2.0;
        }

        let npc_t = best_npc.map(|(_, _, d)| d).unwrap_or(f32::INFINITY);
        let car_t = best_car.map(|(_, d)| d).unwrap_or(f32::INFINITY);

        if npc_t <= car_t && npc_t <= wall_t {
            let (i, head, d) = best_npc.unwrap();
            ShotResult { point: origin + flat * d, what: ShotHit::Npc(i, head) }
        } else if car_t <= wall_t {
            let (i, d) = best_car.unwrap();
            ShotResult { point: origin + flat * d, what: ShotHit::Car(i) }
        } else {
            ShotResult { point: origin + flat * wall_t, what: ShotHit::World }
        }
    }

    // -----------------------------------------------------------------
    // Damage
    // -----------------------------------------------------------------

    pub fn damage_npc(&mut self, idx: usize, dmg: f32, by_player: bool, from: Vec3) {
        if idx >= self.npcs.len() || self.npcs[idx].dead {
            return;
        }
        self.npcs[idx].health -= dmg;
        self.npcs[idx].hurt_t = 0.4;
        let pos = self.npcs[idx].pos;
        if self.npcs[idx].health <= 0.0 {
            self.sounds.push(Sound::BodyHit);
            self.npcs[idx].dead = true;
            self.npcs[idx].dead_t = 0.0;
            self.npcs[idx].walk_amt = 0.0;
            if by_player {
                let kind = self.npcs[idx].kind;
                let reward = match kind {
                    NpcKind::Gang => 150.0,
                    NpcKind::Cop => 90.0,
                    NpcKind::Ped => 20.0,
                };
                self.player.money += reward;
                self.floats.push(FloatText {
                    pos: pos + Vec3::new(0.0, 2.0, 0.0),
                    text: format!("+${}", reward as i32),
                    color: [0.45, 0.95, 0.45],
                    life: 1.4,
                });
                match kind {
                    NpcKind::Cop => self.add_wanted(0.9),
                    NpcKind::Ped => self.add_wanted(0.55),
                    NpcKind::Gang => {
                        self.add_wanted(0.18);
                        self.gang_kills += 1;
                    }
                }
            }
            if self.rng.chance(0.42) {
                let roll = self.rng.next_u32() % 100;
                let kind = if roll < 40 {
                    PickupKind::Cash
                } else if roll < 68 {
                    PickupKind::Ammo
                } else if roll < 86 {
                    PickupKind::Armor
                } else {
                    PickupKind::Health
                };
                let amount = match kind {
                    PickupKind::Cash => 60.0,
                    PickupKind::Armor => 50.0,
                    PickupKind::Health => 30.0,
                    PickupKind::Ammo => 12.0,
                };
                self.pickups.push(Pickup {
                    kind,
                    pos: pos + Vec3::new(0.0, 0.6, 0.0),
                    taken: false,
                    spawn_t: 0.0,
                    amount,
                });
            }
        }
        if by_player {
            let _ = from;
            self.alert_npcs(self.player.pos, 30.0);
        }
    }

    pub fn damage_car(&mut self, idx: usize, dmg: f32, by_player: bool) {
        if idx >= self.cars.len() || self.cars[idx].dead {
            return;
        }
        self.cars[idx].health -= dmg * 2.0;
        if self.cars[idx].health <= 0.0 {
            self.explode_car(idx, by_player);
        }
    }

    pub fn explode_car(&mut self, idx: usize, by_player: bool) {
        if idx >= self.cars.len() || self.cars[idx].dead {
            return;
        }
        let pos = self.cars[idx].pos;
        self.sounds.push(Sound::Explosion);
        self.cars[idx].driver_look = None;
        self.cars[idx].dead = true;
        self.cars[idx].health = 0.0;
        self.cars[idx].dead_t = 0.0;
        self.cars[idx].speed = 0.0;
        if self.player.car == Some(idx) {
            self.player.car = None;
            self.hurt_player(46.0);
        }
        self.explosion(pos + Vec3::new(0.0, 0.8, 0.0), 8.0, 80.0, by_player);
    }

    /// Radial blast: hurts NPCs, wrecks nearby cars, hits the player.
    pub fn explosion(&mut self, center: Vec3, radius: f32, damage: f32, by_player: bool) {
        for _ in 0..26 {
            self.fx.push(Fx {
                kind: FxKind::Spark,
                pos: center
                    + Vec3::new(
                        self.rng.range(-1.0, 1.0),
                        self.rng.range(0.0, 1.6),
                        self.rng.range(-1.0, 1.0),
                    ),
                vel: Vec3::new(
                    self.rng.range(-6.0, 6.0),
                    self.rng.range(2.0, 9.0),
                    self.rng.range(-6.0, 6.0),
                ),
                life: self.rng.range(0.4, 0.9),
                max_life: 0.9,
                size: self.rng.range(0.25, 0.6),
                color: [1.0, 0.55 + self.rng.range(0.0, 0.35), 0.18],
            });
        }
        for _ in 0..10 {
            self.fx.push(Fx {
                kind: FxKind::Smoke,
                pos: center
                    + Vec3::new(
                        self.rng.range(-1.2, 1.2),
                        self.rng.range(0.2, 1.8),
                        self.rng.range(-1.2, 1.2),
                    ),
                vel: Vec3::new(self.rng.range(-1.0, 1.0), self.rng.range(1.6, 3.6), self.rng.range(-1.0, 1.0)),
                life: self.rng.range(1.0, 2.0),
                max_life: 2.0,
                size: self.rng.range(0.7, 1.5),
                color: [0.22, 0.2, 0.19],
            });
        }

        let mut hits = Vec::new();
        for (i, n) in self.npcs.iter().enumerate() {
            if n.dead {
                continue;
            }
            let d = n.pos.dist(center);
            if d < radius {
                hits.push((i, combat::blast_damage_at(d) * (damage / combat::BLAST_DAMAGE)));
            }
        }
        for (i, dmg) in hits {
            self.damage_npc(i, dmg, by_player, center);
        }

        let mut car_hits = Vec::new();
        for (i, c) in self.cars.iter().enumerate() {
            if c.dead {
                continue;
            }
            let d = c.pos.dist(center);
            if d < radius * 1.2 {
                car_hits.push((i, d));
            }
        }
        for (i, d) in car_hits {
            self.cars[i].health -= 90.0 * (1.0 - d / (radius * 1.2)).max(0.2);
            if self.cars[i].health <= 0.0 && !self.cars[i].dead {
                self.explode_car(i, by_player);
            }
        }

        let pd = self.player.pos.dist(center);
        if pd < radius {
            let dmg = combat::blast_damage_at(pd) * 0.5;
            self.hurt_player(dmg);
        }
        self.add_wanted(0.35);
    }

    pub fn hurt_player(&mut self, dmg: f32) {
        if self.player.dead {
            return;
        }
        if self.player.roll_t > 0.0 {
            return;
        }
        // While seated in a car, incoming fire chews the car instead.
        if let Some(ci) = self.player.car {
            self.damage_car(ci, dmg * 0.35, false);
            return;
        }
        let mut left = dmg;
        if self.player.armor > 0.0 {
            let absorbed = left.min(self.player.armor * 0.75);
            self.player.armor -= absorbed;
            left -= absorbed;
        }
        self.player.health -= left;
        self.sounds.push(Sound::PlayerHurt);
        self.hurt_flash = (self.hurt_flash + dmg / 60.0).min(1.0);
        if self.player.health <= 0.0 {
            self.player.health = 0.0;
            self.player.dead = true;
            self.player.respawn_t = 2.6;
            self.deaths += 1;
            self.player.car = None;
        }
    }

    fn respawn_player(&mut self) {
        let spawn = self.world.spawn;
        self.player.pos = spawn;
        self.player.vel = Vec3::ZERO;
        self.player.health = 100.0;
        self.player.armor = 0.0;
        self.player.dead = false;
        let busted = core::mem::take(&mut self.busted);
        self.player.money = (self.player.money * 0.85).max(0.0);
        self.wanted = 0.0;
        for slot in 0..WEAPONS.len() {
            let w = weapon(slot);
            if w.kind != WeaponKind::Melee {
                self.player.ammo[slot] = w.mag;
                self.player.reserve[slot] = self.player.reserve[slot].max(w.reserve / 2);
            }
        }
        if busted {
            self.confiscate();
        }
        self.snap_camera();
    }

    /// Make nearby NPCs react to a disturbance at `at`.
    pub fn alert_npcs(&mut self, at: Vec3, radius: f32) {
        for n in self.npcs.iter_mut() {
            if n.dead || n.pos.dist_xz(at) > radius {
                continue;
            }
            n.think_t = 0.0;
            if matches!(n.kind, NpcKind::Gang | NpcKind::Cop) {
                n.state = NpcState::Chase;
            } else if n.state == NpcState::Wander {
                n.state = NpcState::Flee;
            }
        }
    }

    /// The cheat commands offered by the console, with a short description.
    pub const CHEATS: [(&'static str, &'static str); 4] = [
        ("health", "FULL HEALTH"),
        ("armor", "FULL ARMOR"),
        ("reload", "FULL WEAPONS & AMMO"),
        ("leavemealone", "CLEAR WANTED"),
    ];

    /// Run a cheat by name. Returns `false` for an unknown command.
    pub fn apply_cheat(&mut self, name: &str) -> bool {
        match name {
            "health" => {
                self.player.health = 100.0;
                self.player.dead = false;
                self.player.respawn_t = 0.0;
            }
            "armor" => {
                self.player.armor = 100.0;
            }
            "reload" => {
                for slot in 0..WEAPONS.len() {
                    let w = *weapon(slot);
                    if combat::uses_ammo(slot) {
                        self.player.ammo[slot] = w.mag;
                        self.player.reserve[slot] = w.reserve;
                    }
                }
                self.player.reload_t = 0.0;
            }
            "leavemealone" => {
                self.wanted = 0.0;
                for n in self.npcs.iter_mut() {
                    if n.kind == NpcKind::Cop {
                        n.state = NpcState::Patrol;
                        n.target_npc = None;
                    }
                }
                self.lock = None;
            }
            _ => return false,
        }
        true
    }

    /// Number of rows in the settings menu (one per action, plus "reset").
    pub const MENU_LEN: usize = input::ACTION_COUNT + 1;

    /// Rows of the settings menu: `(label, bound key, selected)`.
    pub fn menu_rows(&self) -> Vec<(String, String, bool)> {
        let mut rows = Vec::with_capacity(Self::MENU_LEN);
        for (i, a) in ALL_ACTIONS.iter().enumerate() {
            rows.push((a.label().to_string(), self.bindings.label_of(*a), i == self.menu_sel));
        }
        rows.push(("RESET TO DEFAULTS".to_string(), String::new(), self.menu_sel == input::ACTION_COUNT));
        rows
    }

    /// Label of the action waiting for a new key, if any.
    pub fn rebinding_label(&self) -> Option<String> {
        self.rebinding.map(|a| a.label().to_string())
    }

    fn menu_activate(&mut self) {
        if self.menu_sel < input::ACTION_COUNT {
            self.rebinding = Some(ALL_ACTIONS[self.menu_sel]);
        } else {
            self.bindings.reset();
            self.bindings_version = self.bindings_version.wrapping_add(1);
        }
    }

    /// Resolve a raw key event through the bindings and the settings menu.
    pub fn map_key(&mut self, code: &str, down: bool) -> KeyResult {
        // 0. The cheat console swallows typing.
        if self.cheat_open {
            if down {
                match code {
                    "Escape" => {
                        self.cheat_open = false;
                        self.cheat_text.clear();
                    }
                    "Enter" | "NumpadEnter" => {
                        let cmd = self.cheat_text.trim().to_ascii_lowercase();
                        self.cheat_text.clear();
                        if cmd.is_empty() {
                            self.cheat_open = false;
                        } else if self.apply_cheat(&cmd) {
                            self.cheat_message = format!("APPLIED: {cmd}");
                            self.cheat_message_t = 2.5;
                        } else {
                            self.cheat_message = format!("UNKNOWN COMMAND: {cmd}");
                            self.cheat_message_t = 2.5;
                        }
                    }
                    "Backspace" => {
                        self.cheat_text.pop();
                    }
                    other => {
                        if let Some(ch) = code_to_char(other) {
                            if self.cheat_text.len() < 24 {
                                self.cheat_text.push(ch);
                            }
                        }
                    }
                }
            }
            return KeyResult::Consumed;
        }

        // 1. Waiting for the player to press the replacement key.
        if let Some(action) = self.rebinding {
            if down {
                if code == "Escape" {
                    self.rebinding = None;
                } else {
                    self.bindings.set(action, code);
                    self.bindings_version = self.bindings_version.wrapping_add(1);
                    self.rebinding = None;
                }
            }
            return KeyResult::Consumed;
        }
        // 2. Menu navigation.
        if self.menu_open {
            if down {
                match code {
                    "ArrowUp" | "KeyW" => self.menu_sel = self.menu_sel.saturating_sub(1),
                    "ArrowDown" | "KeyS" => {
                        self.menu_sel = (self.menu_sel + 1).min(Self::MENU_LEN - 1)
                    }
                    "Enter" | "Space" => self.menu_activate(),
                    "Escape" => self.menu_open = false,
                    _ => {}
                }
            }
            return KeyResult::Consumed;
        }
        // 3. Normal play.
        match self.bindings.action_for(code) {
            Some(Action::Pause) => {
                if down {
                    self.menu_open = true;
                    self.menu_sel = 0;
                }
                // The menu owns the pause key; nothing reaches gameplay.
                KeyResult::Consumed
            }
            Some(Action::Cheats) => {
                if down {
                    self.cheat_open = true;
                    self.cheat_text.clear();
                    self.cheat_message.clear();
                    self.menu_open = false;
                }
                KeyResult::Consumed
            }
            Some(a) => KeyResult::Action(a),
            None => KeyResult::None,
        }
    }

    pub fn add_wanted(&mut self, amount: f32) {
        self.wanted = clamp(self.wanted + amount, 0.0, 5.0);
    }

    // -----------------------------------------------------------------
    // Traffic
    // -----------------------------------------------------------------

    fn update_traffic(&mut self, dt: f32) {
        let player_pos = self.player.pos;
        let wanted = self.wanted;
        let n_nodes = self.world.nodes.len();

        for i in 0..self.cars.len() {
            let role = self.cars[i].role;
            match role {
                CarRole::Player => continue,
                CarRole::Parked => {
                    self.cars[i].light_phase += dt;
                    continue;
                }
                CarRole::Traffic | CarRole::Police => {}
            }
            if self.cars[i].dead {
                self.cars[i].dead_t += dt;
                continue;
            }
            let to = self.cars[i].to_node;
            if to >= n_nodes {
                continue;
            }
            let target = self.world.nodes[to];
            let dir_from = self.cars[i].from_node.min(n_nodes - 1);
            let from = self.world.nodes[dir_from];

            // Keep to the right of the direction of travel.
            let dx = target.x - from.x;
            let dz = target.z - from.z;
            let dl = (dx * dx + dz * dz).sqrt().max(1e-3);
            let lx = -dz / dl;
            let lz = dx / dl;
            let lane = 3.2;
            let mut tx = target.x + lx * lane;
            let mut tz = target.z + lz * lane;

            let mut chase = false;
            if role == CarRole::Police && wanted >= 1.0 {
                if self.cars[i].pos.dist_xz(player_pos) < 55.0 {
                    tx = player_pos.x;
                    tz = player_pos.z;
                    chase = true;
                }
            }

            let bearing = (tx - self.cars[i].pos.x).atan2(tz - self.cars[i].pos.z);
            let err = angle_delta(self.cars[i].yaw, bearing);
            let steer = clamp(err * 1.9, -1.0, 1.0);
            let throttle = if err.abs() > 1.6 && !chase { 0.45 } else { 1.0 };

            let mut car = self.cars[i].clone();
            let crashed = drive_car(&self.world, &mut car, throttle, steer, false, dt);
            if crashed {
                car.speed *= 0.5;
            }
            self.cars[i] = car;

            // A patrol car that has pulled up drops its officers out to fight.
            if role == CarRole::Police && wanted >= 1.0 && self.cars[i].deployed < 2 {
                let d = self.cars[i].pos.dist_xz(player_pos);
                if d < 44.0 && self.cars[i].speed.abs() < 6.0 && self.rng.chance(dt * 1.6) {
                    let f = self.cars[i].forward();
                    let side = Vec3::new(f.z, 0.0, -f.x) * (self.cars[i].half_width() + 1.1);
                    let at = self.cars[i].pos + side;
                    let (rx, rz) = self.world.resolve_circle(at.x, at.z, 0.34);
                    self.npcs.push(Npc {
                        pos: Vec3::new(rx, 0.0, rz),
                        vel: Vec3::ZERO,
                        yaw: self.cars[i].yaw,
                        kind: NpcKind::Cop,
                        look: cop_look(),
                        health: 70.0,
                        state: NpcState::Chase,
                        goal: player_pos,
                        walk_phase: 0.0,
                        walk_amt: 1.0,
                        fire_cd: self.rng.range(0.4, 1.0),
                        dead: false,
                        dead_t: 0.0,
                        gang: 0,
                        on_ground: true,
                        think_t: 0.0,
                        aim: 0.0,
                        hurt_t: 0.0,
                        target_npc: None,
                    });
                    self.cars[i].deployed += 1;
                }
            }

            if !chase && self.cars[i].pos.dist_xz(Vec3::new(target.x, 0.0, target.z)) < 5.5 {
                let came_from = self.cars[i].from_node;
                let options: Vec<(u32, u8)> = self.world.neighbours[to]
                    .iter()
                    .copied()
                    .filter(|&(nb, _)| nb as usize != came_from)
                    .collect();
                let choice = if options.is_empty() {
                    self.world.neighbours[to].first().copied()
                } else {
                    Some(*self.rng.pick(&options))
                };
                if let Some((next, _)) = choice {
                    self.cars[i].from_node = to;
                    self.cars[i].to_node = next as usize;
                }
            }
        }

        // Escalation: more cruisers as the wanted level climbs.
        if wanted >= 1.0 {
            let police_count = self.cars.iter().filter(|c| c.role == CarRole::Police && !c.dead).count();
            let want = (wanted.ceil() as usize).min(5) * 2;
            if police_count < want {
                self.spawn_police_car();
            }
        }
        // Recycle burnt-out wrecks so the streets do not fill with husks.
        let decals = self.cars.iter().filter(|c| c.dead).count();
        if decals > 14 {
            if let Some(pos) = self.cars.iter().position(|c| c.dead && c.dead_t > 20.0) {
                self.cars.remove(pos);
                if let Some(pc) = self.player.car {
                    self.player.car = if pc > pos { Some(pc - 1) } else { Some(pc) };
                }
            }
        }
    }

    fn spawn_police_car(&mut self) {
        let player_pos = self.player.pos;
        let n_nodes = self.world.nodes.len();
        if n_nodes == 0 {
            return;
        }
        let mut best = None;
        for _ in 0..48 {
            let idx = (self.rng.next_u32() as usize) % n_nodes;
            let n = self.world.nodes[idx];
            let d = ((n.x - player_pos.x).powi(2) + (n.z - player_pos.z).powi(2)).sqrt();
            if (55.0..150.0).contains(&d) && self.world.neighbours[idx].len() >= 2 {
                best = Some(idx);
                break;
            }
        }
        let Some(start) = best else { return };
        let (next, _) = self.world.neighbours[start][0];
        let n = self.world.nodes[start];
        let spec = if self.wanted >= 4.0 && self.rng.chance(0.4) {
            CarSpec::fbi()
        } else {
            CarSpec::police()
        };
        let light_phase = self.rng.range(0.0, 3.0);
        self.cars.push(Car {
            pos: Vec3::new(n.x, n.y, n.z),
            yaw: 0.0,
            speed: 14.0,
            steer: 0.0,
            spec,
            role: CarRole::Police,
            health: 120.0,
            max_health: 120.0,
            driver: None,
            from_node: start,
            to_node: next as usize,
            wheel_spin: 0.0,
            roll: 0.0,
            pitch: 0.0,
            light_phase,
            burning: 0.0,
            dead: false,
            dead_t: 0.0,
            odo: 0.0,
            driver_look: Some(if spec.kind.is_emergency() { cop_look() } else { random_look(&mut self.rng) }),
            deployed: 0,
        });
    }

    fn nearest_car_to(&self, p: Vec3, radius: f32) -> Option<usize> {
        let mut best = None;
        let mut bd = radius * radius;
        for (i, c) in self.cars.iter().enumerate() {
            if c.dead {
                continue;
            }
            let d = (c.pos.x - p.x).powi(2) + (c.pos.z - p.z).powi(2);
            if d < bd {
                bd = d;
                best = Some(i);
            }
        }
        best
    }

    // -----------------------------------------------------------------
    // NPCs
    // -----------------------------------------------------------------

    fn update_npcs(&mut self, dt: f32) {
        let player_pos = self.player.pos;
        let wanted = self.wanted;
        let player_dead = self.player.dead;

        // Snapshot of the living so the state machine can look around without
        // borrowing `npcs` twice.
        let live: Vec<(u32, NpcKind, Vec3)> = self
            .npcs
            .iter()
            .enumerate()
            .filter(|(_, n)| !n.dead)
            .map(|(i, n)| (i as u32, n.kind, n.pos))
            .collect();
        let nearest_of = |from: Vec3, want: NpcKind, skip: usize, range: f32| -> Option<u32> {
            let mut best = None;
            let mut bd = range * range;
            for &(i, k, p) in &live {
                if i as usize == skip || k != want {
                    continue;
                }
                let d = (p.x - from.x).powi(2) + (p.z - from.z).powi(2);
                if d < bd {
                    bd = d;
                    best = Some(i);
                }
            }
            best
        };

        for i in 0..self.npcs.len() {
            if self.npcs[i].dead {
                self.npcs[i].dead_t += dt;
                continue;
            }
            self.npcs[i].hurt_t = (self.npcs[i].hurt_t - dt).max(0.0);
            self.npcs[i].think_t -= dt;
            self.npcs[i].fire_cd = (self.npcs[i].fire_cd - dt).max(0.0);

            let kind = self.npcs[i].kind;
            let pos = self.npcs[i].pos;
            let to_player = pos.dist_xz(player_pos);

            // ---- gang crews go hostile the moment the hero walks onto their
            // block (14 m), exactly like the original thugs. ----------------
            if kind == NpcKind::Gang {
                if !player_dead && to_player < 14.0 && self.npcs[i].state != NpcState::Brawl {
                    self.npcs[i].state = NpcState::Chase;
                    self.npcs[i].target_npc = None;
                }
                if self.npcs[i].state == NpcState::Chase && (to_player > 50.0 || player_dead) {
                    self.npcs[i].state = NpcState::Patrol;
                    self.npcs[i].target_npc = None;
                }
            }

            if self.npcs[i].think_t <= 0.0 {
                self.npcs[i].think_t = self.rng.range(0.5, 1.4);
                match kind {
                    NpcKind::Ped => {
                        if wanted >= 1.0 && to_player < 26.0 {
                            self.npcs[i].state = NpcState::Flee;
                        } else if self.npcs[i].state == NpcState::Flee && to_player > 40.0 {
                            self.npcs[i].state = NpcState::Wander;
                        }
                    }
                    NpcKind::Cop => {
                        if wanted >= 1.0 && to_player < 60.0 && !player_dead {
                            // On duty: hunt the hero.
                            self.npcs[i].state = NpcState::Chase;
                            self.npcs[i].target_npc = None;
                        } else if self.npcs[i].state != NpcState::Chase {
                            // Off duty: keep the beat, and take on armed thugs.
                            let g = nearest_of(pos, NpcKind::Gang, i, 18.0);
                            self.npcs[i].target_npc = g;
                            if g.is_some() {
                                self.npcs[i].state = NpcState::Brawl;
                            } else if self.npcs[i].state == NpcState::Brawl {
                                self.npcs[i].state = NpcState::Patrol;
                            }
                        }
                    }
                    NpcKind::Gang => {
                        if self.npcs[i].state == NpcState::Patrol {
                            // Defend the turf against the police beat.
                            let c = nearest_of(pos, NpcKind::Cop, i, 18.0);
                            self.npcs[i].target_npc = c;
                            if c.is_some() {
                                self.npcs[i].state = NpcState::Brawl;
                            }
                        } else if self.npcs[i].state == NpcState::Brawl {
                            // Lost the fight? Back to the street.
                            let still = self.npcs[i]
                                .target_npc
                                .and_then(|t| self.npcs.get(t as usize))
                                .map(|n| !n.dead && n.pos.dist_xz(pos) < 22.0)
                                .unwrap_or(false);
                            if !still {
                                self.npcs[i].target_npc = None;
                                self.npcs[i].state = NpcState::Patrol;
                            }
                        }
                    }
                }
            }

            let state = self.npcs[i].state;

            // Who are we fighting, if anyone?
            let target: Option<(Vec3, Option<usize>)> = if state == NpcState::Brawl {
                self.npcs[i]
                    .target_npc
                    .map(|t| t as usize)
                    .filter(|&t| self.npcs.get(t).map(|n| !n.dead).unwrap_or(false))
                    .map(|t| (self.npcs[t].pos, Some(t)))
            } else if matches!(state, NpcState::Chase | NpcState::Shoot) && !player_dead {
                Some((player_pos, None))
            } else {
                None
            };
            let target_pos = target.map(|(p, _)| p);

            // Pick a destination.
            match state {
                NpcState::Wander | NpcState::Patrol => {
                    if pos.dist_xz(self.npcs[i].goal) < 3.0 || self.rng.chance(0.0015) {
                        let g = match kind {
                            NpcKind::Cop | NpcKind::Gang => {
                                self.world.random_road_point(&mut self.rng, pos, 8.0)
                            }
                            _ => self.world.random_land_point(&mut self.rng, pos, 10.0),
                        };
                        self.npcs[i].goal = g;
                    }
                }
                NpcState::Flee => {
                    if self.npcs[i].goal.dist_xz(player_pos) < 22.0 {
                        let away = (pos - player_pos).norm_xz();
                        if away.len() > 0.01 {
                            self.npcs[i].goal = pos + away * 34.0;
                        }
                    }
                }
                NpcState::Chase | NpcState::Shoot | NpcState::Brawl => {
                    if let Some(t) = target_pos {
                        self.npcs[i].goal = t;
                    }
                }
            }

            let goal = self.npcs[i].goal;
            let dist_target = target_pos.map(|t| pos.dist_xz(t)).unwrap_or(f32::INFINITY);
            let arresting = kind == NpcKind::Cop
                && state == NpcState::Chase
                && wanted <= 1.0
                && self.player.car.is_none();
            // Close the distance, then stand and shoot from 9 m out.
            let speed = match state {
                NpcState::Flee => 5.6,
                // One star: officers run in to arrest instead of shooting.
                NpcState::Chase if arresting => if dist_target > 1.2 { 5.4 } else { 0.0 },
                NpcState::Chase => if dist_target > 9.0 { 4.9 } else { 0.0 },
                NpcState::Shoot => 0.0,
                NpcState::Brawl => if dist_target > 9.0 { 4.3 } else { 0.0 },
                NpcState::Patrol => 1.5,
                _ => 1.35,
            };
            let wish = (goal - pos).norm_xz() * speed;
            let mut p = pos;
            let mut v = self.npcs[i].vel;
            let mut on_ground = self.npcs[i].on_ground;
            step_body(&self.world, &mut p, &mut v, wish, dt, &mut on_ground, 0.34);
            self.npcs[i].pos = p;
            self.npcs[i].vel = v;
            self.npcs[i].on_ground = on_ground;

            let moving = v.len_xz();
            self.npcs[i].walk_phase += moving * dt * 2.3;
            self.npcs[i].walk_amt = move_toward(self.npcs[i].walk_amt, clamp(moving / 3.0, 0.0, 1.0), 5.0 * dt);

            let want_yaw = if let Some(t) = target_pos {
                bearing_from(p, t)
            } else if moving > 0.3 {
                v.x.atan2(v.z)
            } else {
                self.npcs[i].yaw
            };
            self.npcs[i].yaw = approach_angle(self.npcs[i].yaw, want_yaw, 7.0 * dt);

            // ---- shooting -------------------------------------------------
            let armed = matches!(kind, NpcKind::Cop | NpcKind::Gang);
            let in_range = dist_target < 30.0;
            let facing = target_pos
                .map(|t| angle_delta(self.npcs[i].yaw, bearing_from(p, t)).abs() < 0.6)
                .unwrap_or(false);
            let fighting = armed && target_pos.is_some() && in_range && facing;
            self.npcs[i].aim = move_toward(self.npcs[i].aim, if fighting { 1.0 } else { 0.0 }, 6.0 * dt);

            if fighting && !arresting {
                if state != NpcState::Brawl && dist_target < 9.0 {
                    self.npcs[i].state = NpcState::Shoot;
                }
                if self.npcs[i].fire_cd <= 0.0 {
                    self.npcs[i].fire_cd = match (kind, state == NpcState::Brawl) {
                        (NpcKind::Cop, false) => self.rng.range(1.1, 1.9),
                        (NpcKind::Gang, false) => self.rng.range(1.4, 2.6),
                        _ => self.rng.range(1.6, 2.6),
                    };
                    let at = target.and_then(|(_, t)| t);
                    self.npc_shoot(i, target_pos.unwrap_or(player_pos), at);
                }
            } else if state == NpcState::Shoot {
                self.npcs[i].state = NpcState::Chase;
            }
        }

        self.npcs.retain(|n| !(n.dead && n.dead_t > 45.0));
        if self.npcs.len() < 80 {
            self.respawn_ped();
        }
    }

    /// Fire one round. `target_npc` is `None` when shooting at the player.
    fn npc_shoot(&mut self, idx: usize, target_pos: Vec3, target_npc: Option<usize>) {
        let from = self.npcs[idx].eye();
        let kind = self.npcs[idx].kind;
        let at_player = target_npc.is_none();

        let aim_at = if at_player {
            match self.player.car {
                Some(ci) => self.cars[ci].pos + Vec3::new(0.0, 0.8, 0.0),
                None => target_pos + Vec3::new(0.0, 1.0, 0.0),
            }
        } else {
            target_pos + Vec3::new(0.0, 1.0, 0.0)
        };

        let dir = (aim_at - from).norm_or(Vec3::from_yaw(self.npcs[idx].yaw));
        let muzzle = from + dir * 0.6;
        let tracer = match kind {
            NpcKind::Cop => [1.0, 0.69, 0.62],
            _ => [1.0, 0.48, 0.35],
        };

        self.sounds.push(Sound::Gunshot);
        self.fx.push(Fx {
            kind: FxKind::Spark,
            pos: muzzle,
            vel: Vec3::ZERO,
            life: 0.05,
            max_life: 0.05,
            size: 0.45,
            color: [1.0, 0.85, 0.5],
        });
        self.projectiles.push(Projectile {
            kind: ProjKind::Bullet,
            pos: from,
            vel: dir * 260.0,
            life: 0.0001,
            damage: 7.0,
            from_player: false,
            color: tracer,
            tracer_from: muzzle,
            tracer_life: 0.06,
        });

        let dist = from.dist_xz(aim_at);
        if at_player {
            let hit_chance = match kind {
                NpcKind::Cop => clamp(1.0 - dist / 30.0, 0.25, 0.95),
                _ => clamp(1.0 - dist / 22.0, 0.18, 0.9),
            };
            if self.rng.chance(hit_chance) {
                if let Some(ci) = self.player.car {
                    // Steel takes the round: the bodywork pays, not the hero.
                    self.damage_car(ci, 3.0, false);
                } else {
                    let dmg = match kind {
                        NpcKind::Cop => self.rng.range(7.0, 13.0),
                        _ => self.rng.range(4.0, 9.0),
                    };
                    self.hurt_player(dmg);
                }
            }
        } else if let Some(t) = target_npc {
            let hit_chance = clamp(1.0 - dist / 26.0, 0.2, 0.85);
            if self.rng.chance(hit_chance) {
                let dmg = self.rng.range(6.0, 14.0);
                self.damage_npc(t, dmg, false, from);
            }
        }
    }

    fn respawn_ped(&mut self) {
        let p = self.world.random_land_point(&mut self.rng, self.player.pos, 55.0);
        let look = random_look(&mut self.rng);
        let goal = self.world.random_land_point(&mut self.rng, p, 12.0);
        self.npcs.push(Npc {
            pos: p,
            vel: Vec3::ZERO,
            yaw: self.rng.range(-3.1, 3.1),
            kind: NpcKind::Ped,
            look,
            health: 40.0,
            state: NpcState::Wander,
            goal,
            walk_phase: 0.0,
            walk_amt: 1.0,
            fire_cd: 0.0,
            dead: false,
            dead_t: 0.0,
            gang: 0,
            on_ground: true,
            think_t: 0.0,
            aim: 0.0,
            hurt_t: 0.0,
            target_npc: None,
        });
    }

    // -----------------------------------------------------------------
    // Projectiles, FX, pickups
    // -----------------------------------------------------------------

    fn update_projectiles(&mut self, dt: f32) {
        let mut blasts: Vec<(Vec3, bool)> = Vec::new();
        self.projectiles.retain_mut(|p| {
            p.tracer_life -= dt;
            p.life -= dt;
            if p.kind == ProjKind::Grenade {
                p.vel.y -= GRAVITY * dt;
                p.pos += p.vel * dt;
                if let Some(g) = world::ground_y(p.pos.x, p.pos.z) {
                    if p.pos.y <= g + 0.16 {
                        p.pos.y = g + 0.16;
                        p.vel.y = -p.vel.y * 0.35;
                        p.vel.x *= 0.6;
                        p.vel.z *= 0.6;
                    }
                }
                if p.life <= 0.0 {
                    blasts.push((p.pos, p.from_player));
                    return false;
                }
                return true;
            }
            p.tracer_life > 0.0
        });
        for (pos, by_player) in blasts {
            self.explosion(pos, combat::BLAST_RADIUS, combat::BLAST_DAMAGE, by_player);
        }
    }

    fn update_fx(&mut self, dt: f32) {
        self.fx.retain_mut(|f| {
            f.life -= dt;
            f.pos += f.vel * dt;
            if f.kind == FxKind::Smoke {
                f.vel.y += 0.6 * dt;
                f.size += dt * 0.7;
            }
            f.life > 0.0
        });
        if self.fx.len() > 600 {
            let drop = self.fx.len() - 600;
            self.fx.drain(0..drop);
        }
        self.floats.retain_mut(|f| {
            f.life -= dt;
            f.pos.y += dt * 0.8;
            f.life > 0.0
        });
    }

    fn update_pickups(&mut self, dt: f32) {
        let ppos = self.player.pos;
        let mut gained_money = 0.0;
        let mut gained_health = 0.0;
        let mut gained_armor = 0.0;
        let mut gained_ammo = 0.0;

        for p in self.pickups.iter_mut() {
            p.spawn_t += dt;
            if p.taken {
                continue;
            }
            if p.pos.dist_xz(ppos) < 1.7 {
                p.taken = true;
                match p.kind {
                    PickupKind::Cash => gained_money += p.amount,
                    PickupKind::Health => gained_health += 30.0,
                    PickupKind::Armor => gained_armor += p.amount,
                    PickupKind::Ammo => gained_ammo += p.amount,
                }
            }
        }
        if gained_money > 0.0 {
            self.sounds.push(Sound::Pickup);
            self.player.money += gained_money;
        }
        if gained_health > 0.0 {
            self.player.health = (self.player.health + gained_health).min(100.0);
        }
        if gained_armor > 0.0 {
            self.player.armor = (self.player.armor + gained_armor).min(100.0);
        }
        if gained_ammo > 0.0 {
            for slot in 2..WEAPONS.len() {
                self.player.reserve[slot] += (gained_ammo * 0.4) as u32;
            }
        }
        self.pickups.retain(|p| !p.taken);

        // Keep a few supplies dotted around the city so armour and health are
        // always findable, not just dropped by the dead.
        let supplies = self
            .pickups
            .iter()
            .filter(|p| matches!(p.kind, PickupKind::Armor | PickupKind::Health))
            .count();
        if supplies < 8 && self.rng.chance(dt * 0.5) {
            let pos = self.world.random_land_point(&mut self.rng, self.player.pos, 26.0);
            let kind = if self.rng.chance(0.55) { PickupKind::Armor } else { PickupKind::Health };
            self.pickups.push(Pickup {
                kind,
                pos: pos + Vec3::new(0.0, 0.6, 0.0),
                taken: false,
                spawn_t: 0.0,
                amount: if kind == PickupKind::Armor { 50.0 } else { 30.0 },
            });
        }
    }

    // -----------------------------------------------------------------
    // Wanted level
    // -----------------------------------------------------------------

    fn update_wanted(&mut self, dt: f32) {
        let mut watching = false;
        for n in &self.npcs {
            if !n.dead && n.kind == NpcKind::Cop && n.pos.dist_xz(self.player.pos) < 45.0 {
                watching = true;
                break;
            }
        }
        if !watching && self.wanted > 0.0 {
            self.wanted = (self.wanted - dt * 0.06).max(0.0);
        }

        let level = self.wanted.ceil() as u32;
        if level >= 1 {
            let cop_count = self.npcs.iter().filter(|n| n.kind == NpcKind::Cop && !n.dead).count();
            let want = (level as usize) * 4 + 8;
            if cop_count < want && self.rng.chance(dt * 1.2) {
                let p = self.world.random_road_point(&mut self.rng, self.player.pos, 40.0);
                let goal = self.player.pos;
                self.npcs.push(Npc {
                    pos: p,
                    vel: Vec3::ZERO,
                    yaw: 0.0,
                    kind: NpcKind::Cop,
                    look: cop_look(),
                    health: 70.0,
                    state: NpcState::Chase,
                    goal,
                    walk_phase: 0.0,
                    walk_amt: 1.0,
                    fire_cd: 0.0,
                    dead: false,
                    dead_t: 0.0,
                    gang: 0,
                    on_ground: true,
                    think_t: 0.0,
                    aim: 0.0,
                    hurt_t: 0.0,
                    target_npc: None,
                });
            }
        }
    }

    // -----------------------------------------------------------------
    // Camera
    // -----------------------------------------------------------------

    fn update_camera(&mut self, dt: f32, input: &InputState) {
        self.camera.yaw -= input.mouse_dx * CAM_SENS_X;
        self.camera.pitch = clamp(self.camera.pitch + input.mouse_dy * CAM_SENS_Y, PITCH_MIN, PITCH_MAX);

        // While driving the camera swings round behind the car, so pressing
        // "forward" always sends the car away from the camera instead of
        // towards it. Moving the mouse takes over for a moment.
        if let Some(ci) = self.player.car {
            if ci < self.cars.len() && input.mouse_dx.abs() < 0.5 {
                let want = self.cars[ci].yaw;
                self.camera.yaw = approach_angle(self.camera.yaw, want, 3.4 * dt);
            }
        }

        let sniping = self.player.weapon == combat::SNIPER_SLOT && input.aim && self.player.car.is_none();
        self.camera.scope = move_toward(self.camera.scope, if sniping { 1.0 } else { 0.0 }, dt * 5.0);

        self.camera.dist = clamp(self.camera.dist + input.wheel * 0.0022 * self.camera.dist, 2.6, 12.0);

        let (pivot, base_dist) = match self.player.car {
            Some(ci) if ci < self.cars.len() => {
                let c = &self.cars[ci];
                (c.pos + Vec3::new(0.0, c.spec.kind.height() * 0.9, 0.0), 8.6)
            }
            _ => {
                let h = if self.player.crouch || self.player.crawl { 1.15 } else { 1.55 };
                (self.player.pos + Vec3::new(0.0, h, 0.0), 6.4)
            }
        };

        let scope_pull = self.camera.scope;
        let dist = lerp(self.camera.dist.min(base_dist), 0.35, scope_pull);
        let yaw = self.camera.yaw;
        let pitch = self.camera.pitch;

        let off = Vec3::new(-yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos()) * dist;

        // Over-the-shoulder while armed: shift the whole rig sideways so the
        // hero sits left of centre and the reticle points past him.
        let armed = matches!(combat::weapon(self.player.weapon).kind, WeaponKind::Gun | WeaponKind::Bomb)
            && self.player.car.is_none()
            && self.camera.scope < 0.5;
        let want_shoulder = if armed { 0.72 } else { 0.0 };
        self.camera.shoulder = lerp(self.camera.shoulder, want_shoulder, clamp(dt * 9.0, 0.0, 1.0));
        let right = Vec3::new(-yaw.cos(), 0.0, yaw.sin());
        let shift = right * self.camera.shoulder;

        // Pull the camera in when a building is in the way.
        let mut frac = 1.0f32;
        for _ in 0..6 {
            let test = pivot + off * frac + shift;
            if !self.world.blocked(test.x, test.z, 0.35) || frac <= 0.2 {
                break;
            }
            frac -= 0.16;
        }
        let mut want = pivot + off * frac + shift;

        let floor = world::ground_y(want.x, want.z).unwrap_or(-1.0) + 0.4;
        if want.y < floor {
            want.y = floor;
        }

        self.camera.pos = self.camera.pos.lerp(want, clamp(dt * 14.0, 0.0, 1.0));
        self.camera.target = pivot + shift;

        // FOV widens with speed and narrows down the scope.
        let spd = self.player.car.map(|ci| self.cars[ci].speed.abs()).unwrap_or(0.0);
        let want_fov = lerp(64.0, 76.0, clamp(spd / 30.0, 0.0, 1.0));
        let cur = self.camera.fov.to_degrees();
        let next = lerp(cur, want_fov, clamp(dt * 3.0, 0.0, 1.0));
        self.camera.fov = lerp(next, 24.0, scope_pull).to_radians();
    }

    // -----------------------------------------------------------------
    // HUD snapshot
    // -----------------------------------------------------------------

    /// The target the auto-aim would currently snap to, for the reticle.
    fn compute_aim_target(&self) -> Option<Vec3> {
        let slot = self.player.weapon;
        let w = weapon(slot);
        if w.kind != WeaponKind::Gun || self.player.car.is_some() {
            return None;
        }
        let cone = if self.player.aim_blend > 0.5 {
            combat::ASSIST_CONE_AIM
        } else {
            combat::ASSIST_CONE
        };
        self.find_assist_target(self.player.eye(), self.camera.yaw, w.range, cone)
    }

    pub fn refresh_hud(&mut self) {
        let w = weapon(self.player.weapon);
        let hour = self.clock as u32;
        let minute = ((self.clock - hour as f32) * 60.0) as u32;

        self.hud.money = self.player.money;
        self.hud.health = self.player.health;
        self.hud.armor = self.player.armor;
        self.hud.wanted = self.wanted.ceil() as u32;
        self.hud.wanted_decay = self.wanted;
        self.hud.weapon_name = w.name.to_string();
        self.hud.ammo_clip = self.player.ammo[self.player.weapon];
        self.hud.ammo_reserve = self.player.reserve[self.player.weapon];
        self.hud.reloading = self.player.reload_t;
        self.hud.clock = format!("{hour:02}:{minute:02}");
        self.hud.weather = self.weather.label().to_string();
        self.hud.district = world::district_at(self.player.pos.x, self.player.pos.z).name().to_string();
        self.hud.in_car = self.player.car.is_some();
        self.hud.speed_kmh = self.player.car.map(|ci| self.cars[ci].speed.abs() * 3.6).unwrap_or(0.0);
        self.hud.car_name = self
            .player
            .car
            .map(|ci| self.cars[ci].spec.kind.label().to_string())
            .unwrap_or_default();
        self.hud.mission_title = self.mission.title();
        self.hud.mission_detail = self.mission.detail();
        self.hud.blips = self.build_blips();
        self.hud.banner = self.banner();
        self.hud.lock = self.lock_marker();
    }

    fn build_blips(&self) -> Vec<Blip> {
        let mut blips = Vec::new();
        for n in &self.npcs {
            if n.dead {
                continue;
            }
            match n.kind {
                NpcKind::Cop => blips.push(Blip { pos: n.pos, color: [0.35, 0.6, 1.0], kind: BlipKind::Dot }),
                NpcKind::Gang => blips.push(Blip { pos: n.pos, color: [0.95, 0.3, 0.25], kind: BlipKind::Dot }),
                _ => {}
            }
        }
        for c in &self.cars {
            if c.role == CarRole::Police && !c.dead {
                blips.push(Blip { pos: c.pos, color: [0.3, 0.55, 1.0], kind: BlipKind::Square });
            }
        }
        if let Some(p) = self.mission.marker() {
            blips.push(Blip { pos: p, color: [1.0, 0.85, 0.2], kind: BlipKind::Mission });
        }
        blips.push(Blip { pos: self.spray, color: [1.0, 0.35, 0.85], kind: BlipKind::Square });
        for p in &self.pickups {
            blips.push(Blip { pos: p.pos, color: [0.4, 1.0, 0.5], kind: BlipKind::Dot });
        }
        blips
    }

    // -----------------------------------------------------------------
    // Visual output
    // -----------------------------------------------------------------

    /// Where the mission marker sits: an explicit point, or the nearest gang target.
    pub fn mission_marker(&self) -> Option<Vec3> {
        if let Some(m) = self.mission.marker() {
            return Some(m);
        }
        match self.mission.state {
            mission::MissionState::Kill { .. } => mission::nearest_gang_pos(self),
            _ => None,
        }
    }

    /// How many gang members are still standing.
    pub fn gang_alive(&self) -> usize {
        self.npcs.iter().filter(|n| !n.dead && n.kind == NpcKind::Gang).count()
    }

    /// Top the streets up with gang members so missions always have targets.
    pub fn ensure_gang_supply(&mut self, at_least: u32) {
        let mut have = self.gang_alive();
        let mut guard = 0;
        while have < at_least as usize && guard < 64 {
            guard += 1;
            let p = self.world.random_land_point(&mut self.rng, self.player.pos, 45.0);
            let look = if self.rng.chance(0.25) {
                mobster_look()
            } else {
                thug_look(&mut self.rng)
            };
            let gang = (self.rng.next_u32() % 3) as u8 + 1;
            self.npcs.push(Npc {
                pos: p,
                vel: Vec3::ZERO,
                yaw: 0.0,
                kind: NpcKind::Gang,
                look,
                health: 60.0,
                state: NpcState::Patrol,
                goal: p,
                walk_phase: 0.0,
                walk_amt: 0.0,
                fire_cd: 0.0,
                dead: false,
                dead_t: 0.0,
                gang,
                on_ground: true,
                think_t: 0.0,
                aim: 0.0,
                hurt_t: 0.0,
                target_npc: None,
            });
            have += 1;
        }
    }

    /// Fill the dynamic vertex buffers with everything near `cam`.
    pub fn build_dynamic(&self, dm: &mut DynMesh, cam: Vec3, cull: f32) {
        dm.clear();

        for c in &self.cars {
            if c.role != CarRole::Player && c.pos.dist_xz(cam) > cull {
                continue;
            }
            if c.dead && c.dead_t > 25.0 {
                continue;
            }
            let pose = c.pose();
            crate::prefab::emit_car(dm, &c.spec, &pose);
            // The AI driver stays visible through the glass.
            if c.role != CarRole::Player {
                if let Some(look) = &c.driver_look {
                    crate::prefab::emit_driver(dm, look, c.pos, c.yaw, c.spec.kind.height());
                }
            }
        }

        if self.player.car.is_none() {
            let pose = self.player.pose();
            crate::prefab::emit_ped(&mut dm.solid, &self.player_look, self.player.pos, self.player.yaw, &pose, 1.0);
        }

        for n in &self.npcs {
            if n.pos.dist_xz(cam) > cull {
                continue;
            }
            if n.dead && n.dead_t > 25.0 {
                continue;
            }
            let pose = n.pose();
            let tint = if n.dead { 0.62 } else if n.hurt_t > 0.0 { 1.25 } else { 1.0 };
            crate::prefab::emit_ped(&mut dm.solid, &n.look, n.pos, n.yaw, &pose, tint);
        }

        for p in &self.projectiles {
            if p.tracer_life <= 0.0 {
                continue;
            }
            let end = p.tracer_from + p.vel.norm_or(Vec3::from_yaw(0.0)) * 12.0;
            crate::prefab::emit_tracer(&mut dm.glow, p.tracer_from, end, p.color);
        }

        for f in &self.fx {
            let k = clamp(f.life / f.max_life.max(1e-3), 0.0, 1.0);
            match f.kind {
                FxKind::Smoke | FxKind::Dust | FxKind::Steam => {
                    let s = f.size * (0.6 + k * 0.6);
                    crate::prefab::emit_glow_ball(
                        &mut dm.solid,
                        f.pos,
                        s,
                        [f.color[0] * 0.5, f.color[1] * 0.5, f.color[2] * 0.5],
                    );
                }
                _ => {
                    crate::prefab::emit_glow_ball(&mut dm.glow, f.pos, f.size * (0.4 + k), f.color);
                }
            }
        }

        for p in &self.pickups {
            let bob = (p.spawn_t * 3.0).sin() * 0.16;
            let pos = p.pos + Vec3::new(0.0, bob, 0.0);
            let c = match p.kind {
                PickupKind::Health => [0.9, 0.25, 0.3],
                PickupKind::Armor => [0.35, 0.6, 0.95],
                PickupKind::Ammo => [0.95, 0.8, 0.3],
                PickupKind::Cash => [0.35, 0.95, 0.45],
            };
            crate::prefab::emit_glow_ball(&mut dm.glow, pos, 0.30, c);
            crate::prefab::emit_glow_box(
                &mut dm.glow,
                pos - Vec3::new(0.2, 0.2, 0.2),
                pos + Vec3::new(0.2, 0.2, 0.2),
                c,
            );
        }

        let s = self.spray;
        for dx in [-2.6f32, 2.6] {
            let p = Vec3::new(s.x + dx, s.y, s.z);
            crate::prefab::emit_glow_box(&mut dm.glow, p - Vec3::new(0.15, 0.0, 0.15), p + Vec3::new(0.15, 3.0, 0.15), [1.0, 0.35, 0.85]);
        }

        if let Some(m) = self.mission_marker() {
            let pulse = 0.5 + 0.5 * (self.elapsed * 2.4).sin();
            let r = 2.6 + pulse * 0.5;
            crate::prefab::emit_glow_ball(&mut dm.glow, Vec3::new(m.x, 1.1, m.z), 0.7, [1.0, 0.82, 0.2]);
            for k in 0..12 {
                let a = k as f32 / 12.0 * core::f32::consts::TAU + self.elapsed * 0.6;
                let p = Vec3::new(m.x + a.sin() * r, 0.45, m.z + a.cos() * r);
                crate::prefab::emit_glow_box(
                    &mut dm.glow,
                    p - Vec3::new(0.09, 0.45, 0.09),
                    p + Vec3::new(0.09, 0.45, 0.09),
                    [1.0, 0.85, 0.25],
                );
            }
        }
    }

}

#[derive(Clone, Copy)]
enum ShotHit {
    Npc(usize, bool),
    Car(usize),
    World,
}

#[derive(Clone, Copy)]
struct ShotResult {
    point: Vec3,
    what: ShotHit,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_game_has_a_living_city() {
        let g = Game::new(4242);
        assert!(g.npcs.len() > 80, "only {} npcs", g.npcs.len());
        assert!(g.cars.len() > 20, "only {} cars", g.cars.len());
        assert!(g.world.nodes.len() > 100);
        assert!(g.player.health > 0.0);
    }

    #[test]
    fn stepping_the_simulation_is_stable() {
        let mut g = Game::new(99);
        let input = InputState::default();
        for _ in 0..240 {
            g.update(1.0 / 60.0, &input);
        }
        // Nothing should have exploded numerically.
        assert!(g.player.pos.x.is_finite() && g.player.pos.z.is_finite());
        assert!(g.player.health.is_finite());
        for n in &g.npcs {
            assert!(n.pos.x.is_finite() && n.pos.z.is_finite(), "npc NaN");
        }
        for c in &g.cars {
            assert!(c.pos.x.is_finite() && c.pos.z.is_finite(), "car NaN");
        }
    }

    #[test]
    fn the_clock_advances_and_wraps() {
        let mut g = Game::new(7);
        let start = g.clock;
        for _ in 0..600 {
            g.update(1.0 / 60.0, &InputState::default());
        }
        assert_ne!(g.clock, start);
        assert!((0.0..24.0).contains(&g.clock), "clock out of range: {}", g.clock);
    }

    #[test]
    fn firing_uses_ammo_and_raises_heat() {
        let mut g = Game::new(11);
        g.player.weapon = 2;
        let before = g.player.ammo[2];
        let mut input = InputState::default();
        input.fire = true;
        for _ in 0..30 {
            g.update(1.0 / 60.0, &input);
        }
        assert!(g.player.ammo[2] < before, "no ammo spent");
        assert!(g.wanted > 0.0, "firing in public should raise heat");
    }

    #[test]
    fn reloading_restores_the_magazine() {
        let mut g = Game::new(13);
        g.player.weapon = 2;
        g.player.ammo[2] = 0;
        g.player.reserve[2] = 40;
        g.start_reload();
        assert!(g.player.reload_t > 0.0);
        for _ in 0..200 {
            g.update(1.0 / 60.0, &InputState::default());
        }
        assert_eq!(g.player.ammo[2], 12);
        assert_eq!(g.player.reserve[2], 28);
    }

    #[test]
    fn entering_and_leaving_a_car_works() {
        let mut g = Game::new(21);
        // Park the player right next to a car.
        let car_pos = g.cars[0].pos;
        g.player.pos = car_pos + Vec3::new(0.0, 0.0, 0.0);
        g.player.car = None;
        g.try_enter_car();
        assert!(g.player.car.is_some(), "failed to enter the car");
        let mut input = InputState::default();
        input.forward = 1.0;
        for _ in 0..60 {
            g.update(1.0 / 60.0, &input);
        }
        let idx = g.player.car.unwrap();
        assert!(g.cars[idx].speed.abs() > 0.5, "car did not move");
        g.exit_car();
        assert!(g.player.car.is_none());
    }

    #[test]
    fn explosions_hurt_nearby_npcs() {
        let mut g = Game::new(33);
        let target = g.npcs.iter().position(|n| !n.dead).unwrap();
        let pos = g.npcs[target].pos;
        let before = g.npcs[target].health;
        g.explosion(pos, 8.0, 140.0, true);
        assert!(g.npcs[target].dead || g.npcs[target].health < before);
    }

    #[test]
    fn the_hero_faces_the_direction_of_travel() {
        let mut g = Game::new(77);
        // With the camera looking along +Z, screen-right is -X.
        let dirs: [(f32, f32, f32); 4] = [
            (1.0, 0.0, 0.0),
            (-1.0, 0.0, std::f32::consts::PI),
            (0.0, 1.0, -std::f32::consts::FRAC_PI_2),
            (0.0, -1.0, std::f32::consts::FRAC_PI_2),
        ];
        for (fwd, strafe, expected) in dirs {
            g.player.pos = g.world.spawn;
            g.player.vel = Vec3::ZERO;
            g.player.yaw = 0.0;
            g.camera.yaw = 0.0;
            let mut input = InputState::default();
            input.forward = fwd;
            input.strafe = strafe;
            for _ in 0..30 {
                g.update(1.0 / 60.0, &input);
            }
            let err = angle_delta(g.player.yaw, expected).abs();
            assert!(
                err < 0.25,
                "fwd {fwd} strafe {strafe}: yaw {} expected {expected}",
                g.player.yaw
            );
        }
    }

    #[test]
    fn the_settings_menu_rebinds_a_key() {
        let mut g = Game::new(1);
        assert!(matches!(g.map_key("Escape", true), KeyResult::Consumed));
        assert!(g.menu_open, "pause key should open the settings menu");
        // Row 0 is MOVE FORWARD: activate it, then press a new key.
        assert!(matches!(g.map_key("Enter", true), KeyResult::Consumed));
        assert_eq!(g.rebinding, Some(Action::Forward));
        g.map_key("KeyI", true);
        assert_eq!(g.bindings.primary_of(Action::Forward), "KeyI");
        assert!(g.rebinding.is_none());
        assert!(g.bindings_version > 0, "rebinding should be flagged for persistence");
        // The new key drives movement, the old one no longer does.
        assert_eq!(g.bindings.action_for("KeyI"), Some(Action::Forward));
        assert_ne!(g.bindings.action_for("KeyW"), Some(Action::Forward));
        g.map_key("Escape", true);
        assert!(!g.menu_open);
    }

    #[test]
    fn the_reticle_locks_onto_a_nearby_target() {
        let mut g = Game::new(123);
        g.wanted = 2.0;
        g.player.weapon = 2; // 9mm
        let idx = g.npcs.iter().position(|n| n.kind == NpcKind::Gang && !n.dead).unwrap();
        let npc = g.npcs[idx].pos;
        g.player.pos = Vec3::new(npc.x, 0.0, npc.z - 7.0);
        g.camera.yaw = 0.0; // looking along +Z, straight at the thug
        g.update(1.0 / 60.0, &InputState::default());
        assert!(g.aim_target.is_some(), "reticle did not lock onto the target");
    }

    #[test]
    fn an_unarmed_hero_has_no_weapon_reticle() {
        let mut g = Game::new(123);
        g.player.weapon = 0; // fists
        g.update(1.0 / 60.0, &InputState::default());
        assert!(g.aim_target.is_none());
    }

    #[test]
    fn an_armour_pickup_raises_armour() {
        let mut g = Game::new(5);
        g.player.armor = 0.0;
        let at = g.player.pos + Vec3::new(0.4, 0.6, 0.0);
        g.pickups.push(Pickup {
            kind: PickupKind::Armor,
            pos: at,
            taken: false,
            spawn_t: 0.0,
            amount: 50.0,
        });
        g.update(1.0 / 60.0, &InputState::default());
        assert!(g.player.armor >= 45.0, "armour pickup did not count: {}", g.player.armor);
    }

    /// Type a command into the cheat console.
    fn type_cheat(g: &mut Game, cmd: &str) {
        for ch in cmd.chars() {
            let code = format!("Key{}", ch.to_ascii_uppercase());
            g.map_key(&code, true);
        }
        g.map_key("Enter", true);
    }

    #[test]
    fn the_backquote_key_opens_the_cheat_console() {
        let mut g = Game::new(5);
        assert!(!g.cheat_open);
        assert!(matches!(g.map_key("Backquote", true), KeyResult::Consumed));
        assert!(g.cheat_open, "` should open the cheat console");
        // While open, movement keys are swallowed as text.
        g.map_key("KeyW", true);
        assert_eq!(g.cheat_text, "w");
        g.map_key("Escape", true);
        assert!(!g.cheat_open);
        assert!(g.cheat_text.is_empty());
    }

    #[test]
    fn cheat_health_and_armor_fill_the_bars() {
        let mut g = Game::new(5);
        g.player.health = 12.0;
        g.player.armor = 0.0;
        g.map_key("Backquote", true);
        type_cheat(&mut g, "health");
        assert_eq!(g.player.health, 100.0, "health cheat");
        type_cheat(&mut g, "armor");
        assert_eq!(g.player.armor, 100.0, "armor cheat");
    }

    #[test]
    fn cheat_reload_fills_every_weapon() {
        let mut g = Game::new(5);
        for slot in 2..WEAPONS.len() {
            if combat::uses_ammo(slot) {
                g.player.ammo[slot] = 0;
                g.player.reserve[slot] = 0;
            }
        }
        g.map_key("Backquote", true);
        type_cheat(&mut g, "reload");
        for slot in 2..WEAPONS.len() {
            if combat::uses_ammo(slot) {
                let w = *weapon(slot);
                assert_eq!(g.player.ammo[slot], w.mag, "slot {slot} magazine");
                assert_eq!(g.player.reserve[slot], w.reserve, "slot {slot} reserve");
            }
        }
    }

    #[test]
    fn cheat_leavemealone_clears_the_wanted_level() {
        let mut g = Game::new(5);
        g.wanted = 4.0;
        g.map_key("Backquote", true);
        type_cheat(&mut g, "leavemealone");
        assert_eq!(g.wanted, 0.0);
        assert!(g.apply_cheat("armor"));
        assert!(!g.apply_cheat("nope"), "unknown cheats must be rejected");
    }

    #[test]
    fn the_cheat_console_pauses_the_world() {
        let mut g = Game::new(5);
        g.map_key("Backquote", true);
        let before = g.clock;
        for _ in 0..60 {
            g.update(1.0 / 60.0, &InputState::default());
        }
        assert_eq!(g.clock, before, "the world kept running while typing a cheat");
    }

    #[test]
    fn the_hero_can_walk_onto_a_bridge() {
        let mut g = Game::new(9);
        // Staunton bank right beside the z = 0 bridge.
        g.player.pos = Vec3::new(-116.0, 0.0, 0.0);
        g.camera.yaw = 0.0;
        let mut input = InputState::default();
        input.strafe = 1.0; // screen-right is -X: toward the channel
        let mut max_y = 0.0f32;
        for _ in 0..420 {
            g.update(1.0 / 60.0, &input);
            max_y = max_y.max(g.player.pos.y);
        }
        assert!(
            g.player.pos.x < -130.0,
            "never got onto the bridge: x={} y={}",
            g.player.pos.x, g.player.pos.y
        );
        assert!(max_y > 0.5, "never climbed the deck: max y={max_y}");
        assert!(!g.player.in_water, "the bridge was treated as open water");
    }

    #[test]
    fn a_car_can_drive_onto_a_bridge() {
        let mut g = Game::new(12);
        // Put the hero in a car just east of the bridge, pointing west.
        let ci = 0;
        g.player.pos = g.cars[ci].pos;
        g.try_enter_car();
        let ci = g.player.car.expect("failed to enter a car");
        g.cars[ci].pos = Vec3::new(-116.0, 0.0, 0.0);
        // yaw = -PI/2 points along -X.
        g.cars[ci].yaw = -std::f32::consts::FRAC_PI_2;
        g.camera.yaw = g.cars[ci].yaw;
        let mut input = InputState::default();
        input.forward = 1.0;
        for _ in 0..180 {
            g.update(1.0 / 60.0, &input);
        }
        assert!(
            g.cars[ci].pos.x < -130.0,
            "car could not cross onto the bridge: x={}",
            g.cars[ci].pos.x
        );
        assert!(g.cars[ci].pos.y > 0.3, "car stayed at water level: y={}", g.cars[ci].pos.y);
    }

    #[test]
    fn pressing_right_moves_the_hero_screen_right() {
        let mut g = Game::new(5);
        g.camera.yaw = 0.0; // camera looks along +Z
        let start = g.player.pos;
        let mut input = InputState::default();
        input.strafe = 1.0;
        for _ in 0..30 {
            g.update(1.0 / 60.0, &input);
        }
        assert!(
            g.player.pos.x < start.x - 0.4,
            "strafe right should move toward screen-right (-X), ended at x={}",
            g.player.pos.x
        );
    }

    #[test]
    fn pressing_right_steers_the_car_screen_right() {
        let mut g = Game::new(31);
        g.player.pos = g.cars[0].pos;
        g.try_enter_car();
        let ci = g.player.car.expect("failed to enter a car");
        // Point the car along +Z and put the camera behind it.
        g.cars[ci].yaw = 0.0;
        g.camera.yaw = 0.0;
        let mut input = InputState::default();
        input.forward = 1.0;
        input.strafe = 1.0;
        for _ in 0..40 {
            g.update(1.0 / 60.0, &input);
        }
        assert!(
            g.cars[ci].yaw < -0.05,
            "steering right should lower yaw, got {}",
            g.cars[ci].yaw
        );
    }

    #[test]
    fn the_camera_settles_behind_a_driven_car() {
        let mut g = Game::new(41);
        g.player.pos = g.cars[0].pos;
        g.try_enter_car();
        let ci = g.player.car.expect("failed to enter a car");
        g.cars[ci].yaw = 0.0;
        g.camera.yaw = 2.5; // looking the other way
        let mut input = InputState::default();
        input.forward = 1.0;
        for _ in 0..120 {
            g.update(1.0 / 60.0, &input);
        }
        let err = angle_delta(g.camera.yaw, g.cars[ci].yaw).abs();
        assert!(err < 0.3, "camera did not follow the car: err {err}");
    }

    #[test]
    fn pressing_forward_drives_the_car_the_way_it_faces() {
        let mut g = Game::new(17);
        g.player.pos = g.cars[0].pos;
        g.try_enter_car();
        let ci = g.player.car.expect("failed to enter a car");
        g.cars[ci].yaw = 0.0; // facing +Z
        g.camera.yaw = 0.0;
        let before = g.cars[ci].pos;
        let mut input = InputState::default();
        input.forward = 1.0;
        for _ in 0..40 {
            g.update(1.0 / 60.0, &input);
        }
        assert!(
            g.cars[ci].pos.z > before.z + 1.0,
            "forward should drive along +Z, z went {} -> {}",
            before.z,
            g.cars[ci].pos.z
        );
    }

    #[test]
    fn a_shot_at_a_nearby_thug_lands() {
        let mut g = Game::new(2024);
        g.wanted = 0.0;
        g.player.weapon = 2; // 9mm
        let idx = g.npcs.iter().position(|n| n.kind == NpcKind::Gang && !n.dead).unwrap();
        let npc = g.npcs[idx].pos;
        // Stand 8 m south of the thug and look straight at him.
        g.player.pos = Vec3::new(npc.x, 0.0, npc.z - 8.0);
        g.camera.yaw = 0.0;
        g.camera.pitch = 0.08;

        let origin = g.player.eye();
        let dir = (Vec3::new(npc.x, origin.y, npc.z) - origin).norm();
        let hit = g.raycast_shot(origin, dir, 120.0);
        assert!(
            matches!(hit.what, ShotHit::Npc(..)),
            "raycast missed the target it was aimed at"
        );

        let before: Vec<f32> = g.npcs.iter().map(|n| n.health).collect();
        g.try_fire(false);
        let landed = g
            .npcs
            .iter()
            .zip(before.iter())
            .any(|(n, b)| n.dead || n.health < *b);
        assert!(landed, "firing at a thug in the crosshairs did no damage");
    }

    #[test]
    fn the_camera_steps_aside_when_armed() {
        let mut g = Game::new(7);
        g.player.weapon = 0; // fists
        for _ in 0..40 {
            g.update(1.0 / 60.0, &InputState::default());
        }
        assert!(g.camera.shoulder < 0.1, "unarmed shoulder {}", g.camera.shoulder);
        g.player.weapon = 2; // 9mm
        for _ in 0..40 {
            g.update(1.0 / 60.0, &InputState::default());
        }
        assert!(g.camera.shoulder > 0.5, "armed shoulder {}", g.camera.shoulder);
    }

    #[test]
    fn the_hero_carries_the_weapon_in_hand() {
        let mut g = Game::new(3);
        g.player.weapon = 2;
        assert_eq!(g.player.pose().weapon, 2, "weapon slot not passed to the model");
        let look = crate::prefab::claude_look();
        let mut armed = crate::mesh::MeshBuilder::new();
        crate::prefab::emit_ped(&mut armed, &look, Vec3::ZERO, 0.0, &g.player.pose(), 1.0);
        g.player.weapon = 0;
        let mut bare = crate::mesh::MeshBuilder::new();
        crate::prefab::emit_ped(&mut bare, &look, Vec3::ZERO, 0.0, &g.player.pose(), 1.0);
        assert!(
            armed.tri_count() > bare.tri_count(),
            "no weapon geometry in the hand: {} vs {}",
            armed.tri_count(),
            bare.tri_count()
        );
    }

    #[test]
    fn dynamic_geometry_is_produced() {
        let g = Game::new(55);
        let mut dm = DynMesh::new();
        // Wide cull radius: this checks geometry is emitted, not luck of the draw.
        g.build_dynamic(&mut dm, g.player.pos, 2000.0);
        assert!(dm.solid.vertex_count() > 500, "no dynamic geometry: {}", dm.solid.vertex_count());
        assert!(!dm.glow.is_empty(), "no glow geometry");
    }

    #[test]
    fn every_ai_car_has_a_visible_driver() {
        let g = Game::new(55);
        let with_driver = g.cars.iter().filter(|c| c.driver_look.is_some()).count();
        assert!(with_driver >= 20, "only {with_driver} cars have a driver");
        // And the driver actually reaches the vertex buffer.
        let mut dm = DynMesh::new();
        g.build_dynamic(&mut dm, g.player.pos, 2000.0);
        let npcs = g.npcs.iter().filter(|n| !n.dead).count();
        let peds_in_mesh = dm.solid.vertex_count() / 180;
        assert!(peds_in_mesh > npcs, "drivers missing from the mesh: {peds_in_mesh} vs {npcs}");
    }

    #[test]
    fn gang_crews_go_hostile_on_their_own_block() {
        let mut g = Game::new(909);
        g.wanted = 0.0;
        // Drop the hero right in front of the nearest gang member.
        let idx = g.npcs.iter().position(|n| n.kind == NpcKind::Gang).expect("no gang members");
        let at = g.npcs[idx].pos;
        g.player.pos = Vec3::new(at.x + 6.0, 0.0, at.z);
        for _ in 0..120 {
            g.update(1.0 / 60.0, &InputState::default());
        }
        let idx = g.npcs.iter().position(|n| n.kind == NpcKind::Gang && !n.dead).unwrap();
        assert!(
            matches!(g.npcs[idx].state, NpcState::Chase | NpcState::Shoot | NpcState::Brawl),
            "gang member ignored the hero: {:?}",
            g.npcs[idx].state
        );
        assert_eq!(g.wanted, 0.0, "this must not depend on the wanted level");
    }

    #[test]
    fn gangs_and_cops_trade_shots() {
        let mut g = Game::new(4242);
        g.wanted = 0.0;
        // Put one gang member and one officer face to face.
        let gi = g.npcs.iter().position(|n| n.kind == NpcKind::Gang).unwrap();
        let ci = g.npcs.iter().rposition(|n| n.kind == NpcKind::Cop).unwrap();
        let spot = g.npcs[gi].pos;
        g.npcs[ci].pos = Vec3::new(spot.x + 5.0, 0.0, spot.z);
        g.player.pos = Vec3::new(spot.x - 300.0, 0.0, spot.z);
        let cop_hp0 = g.npcs[ci].health;
        let gang_hp0 = g.npcs[gi].health;
        let mut fired = false;
        for _ in 0..600 {
            g.update(1.0 / 60.0, &InputState::default());
            if !g.projectiles.is_empty() {
                fired = true;
            }
            if g.npcs[ci].dead || g.npcs[gi].dead || g.npcs[ci].health < cop_hp0 || g.npcs[gi].health < gang_hp0 {
                break;
            }
        }
        assert!(fired, "nobody fired a shot");
        assert!(
            g.npcs[ci].health < cop_hp0 || g.npcs[gi].health < gang_hp0 || g.npcs[ci].dead || g.npcs[gi].dead,
            "the fight never landed a hit"
        );
    }

    #[test]
    fn a_wanted_hero_gets_shot_at() {
        let mut g = Game::new(777);
        g.wanted = 3.0;
        // Stand the hero next to a patrol officer.
        let ci = g.npcs.iter().position(|n| n.kind == NpcKind::Cop).unwrap();
        let at = g.npcs[ci].pos;
        g.player.pos = Vec3::new(at.x + 4.0, 0.0, at.z);
        g.player.health = 100.0;
        let mut saw_bullet = false;
        for _ in 0..420 {
            g.update(1.0 / 60.0, &InputState::default());
            if g.projectiles.iter().any(|p| !p.from_player) {
                saw_bullet = true;
                break;
            }
        }
        assert!(saw_bullet, "the officer never opened fire");
    }

    #[test]
    fn stealing_a_car_ejects_its_driver() {
        let mut g = Game::new(31337);
        // Find a car that still has a driver and park the hero beside it.
        let ci = g
            .cars
            .iter()
            .position(|c| c.driver_look.is_some() && c.role != CarRole::Player)
            .expect("no car with a driver");
        let cpos = g.cars[ci].pos;
        g.player.pos = cpos;
        let before = g.npcs.len();
        g.try_enter_car();
        assert_eq!(g.player.car, Some(ci), "failed to take the car");
        assert!(g.cars[ci].driver_look.is_none(), "driver still in the seat");
        assert!(g.npcs.len() > before, "the driver was not ejected onto the street");
    }
}
