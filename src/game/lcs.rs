//! Mechanics in the style of GTA: Liberty City Stories.

use super::entities::*;
use super::{combat, FloatText, Game, Sound};
use crate::math::{angle_delta, approach_angle, clamp, Vec3};

const LOCK_RANGE: f32 = 40.0;
const BUST_TIME: f32 = 1.2;
pub const SPRAY_PRICE: f32 = 200.0;

impl Game {
    fn sees(&self, to: Vec3) -> bool {
        let from = self.player.pos;
        let steps = from.dist_xz(to) as u32;
        (1..steps).all(|k| {
            let p = from.lerp(to, k as f32 / steps as f32);
            !self.world.blocked(p.x, p.z, 0.1)
        })
    }

    /// Best target in front of the camera. `dir` 0 = best, +1/-1 = next to the right/left.
    fn pick_target(&self, dir: i32) -> Option<(usize, Vec3)> {
        let yaw = self.camera.yaw;
        self.npcs
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                let d = n.pos.dist_xz(self.player.pos);
                if n.dead || d > LOCK_RANGE || self.lock.map(|l| l.0) == Some(i) {
                    return None;
                }
                let err = angle_delta(yaw, bearing_from(self.player.pos, n.pos));
                // Screen-right is a negative yaw offset.
                let wrong_side = (dir > 0 && err > 0.0) || (dir < 0 && err < 0.0);
                if err.abs() > 0.9 || wrong_side || !self.sees(n.pos) {
                    return None;
                }
                let bystander = if n.is_hostile() { 0.0 } else { 100.0 };
                let score = if dir == 0 { d + err.abs() * 30.0 + bystander } else { err.abs() };
                Some((score, i, n.pos))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, i, p)| (i, p))
    }

    /// Hold aim to lock on; Q/E switch targets; the camera follows.
    pub(super) fn update_lock(&mut self, dt: f32, input: &mut InputState) {
        let slot = self.player.weapon;
        let usable = input.aim
            && !self.player.dead
            && self.player.car.is_none()
            && slot != combat::SNIPER_SLOT
            && combat::uses_ammo(slot)
            && !combat::is_melee(slot);
        if !usable {
            self.lock = None;
            return;
        }
        // Indices shift when corpses are cleared, so check the body is the same one.
        self.lock = self.lock.and_then(|(i, last)| {
            let n = self.npcs.get(i)?;
            let keep = !n.dead
                && n.pos.dist_xz(last) < 3.0
                && n.pos.dist_xz(self.player.pos) < LOCK_RANGE + 5.0
                && self.sees(n.pos);
            keep.then_some((i, n.pos))
        });
        if self.lock.is_none() {
            self.lock = self.pick_target(0);
        } else if input.cycle != 0 {
            self.lock = self.pick_target(input.cycle.signum()).or(self.lock);
        }
        if let Some((_, p)) = self.lock {
            input.cycle = 0;
            input.mouse_dx = 0.0;
            let want = bearing_from(self.player.pos, p);
            self.camera.yaw = approach_angle(self.camera.yaw, want, 8.0 * dt);
        }
    }

    pub(super) fn locked_aim(&self) -> Option<Vec3> {
        let n = self.npcs.get(self.lock?.0)?;
        (!n.dead).then(|| n.pos + Vec3::new(0.0, 1.1, 0.0))
    }

    pub(super) fn lock_marker(&self) -> Option<(Vec3, f32)> {
        let n = self.npcs.get(self.lock?.0)?;
        let full = match n.kind {
            NpcKind::Ped => 40.0,
            NpcKind::Cop => 70.0,
            NpcKind::Gang => 60.0,
        };
        (!n.dead).then(|| (n.pos + Vec3::new(0.0, 2.15, 0.0), clamp(n.health / full, 0.0, 1.0)))
    }

    /// An officer who stays within reach for a moment makes the arrest.
    pub(super) fn update_arrest(&mut self, dt: f32) {
        let p = self.player.pos;
        let grabbed = !self.player.dead
            && self.player.car.is_none()
            && self.wanted > 0.0
            && self.npcs.iter().any(|n| !n.dead && n.kind == NpcKind::Cop && n.pos.dist_xz(p) < 1.6);
        self.bust_t = if grabbed { self.bust_t + dt } else { 0.0 };
        if self.bust_t >= BUST_TIME {
            self.bust_t = 0.0;
            self.busted = true;
            self.player.dead = true;
            self.player.respawn_t = 2.6;
            self.wanted = 0.0;
        }
    }

    pub(super) fn confiscate(&mut self) {
        self.player.ammo = [0; 6];
        self.player.reserve = [0; 6];
        self.player.weapon = 0;
    }

    pub(super) fn run_over(&mut self, idx: usize) {
        let car = self.cars[idx].clone();
        let speed = car.speed.abs();
        if speed < 4.0 {
            return;
        }
        let f = car.forward();
        let hits: Vec<usize> = (0..self.npcs.len())
            .filter(|&i| {
                let d = self.npcs[i].pos - car.pos;
                let along = d.x * f.x + d.z * f.z;
                let side = d.x * f.z - d.z * f.x;
                !self.npcs[i].dead
                    && along.abs() < car.half_length() + 0.3
                    && side.abs() < car.half_width() + 0.3
            })
            .collect();
        for i in hits {
            self.damage_npc(i, speed * 7.0, true, car.pos);
            self.sounds.push(Sound::BodyHit);
            self.add_wanted(0.1);
        }
    }

    /// A road junction roughly a block or two from the start point.
    pub(super) fn find_spray(&self) -> Vec3 {
        let s = self.world.spawn;
        self.world
            .nodes
            .iter()
            .map(|n| Vec3::new(n.x, n.y, n.z))
            .min_by(|a, b| (a.dist_xz(s) - 70.0).abs().total_cmp(&(b.dist_xz(s) - 70.0).abs()))
            .unwrap_or(s)
    }

    /// Drive in to repair the car and lose the police, once per visit.
    pub(super) fn update_spray(&mut self) {
        let inside = self.player.car.is_some() && self.player.pos.dist_xz(self.spray) < 4.5;
        let entered = inside && !self.in_spray;
        self.in_spray = inside;
        let Some(ci) = self.player.car else { return };
        let needed = self.wanted > 0.0 || self.cars[ci].health < self.cars[ci].max_health;
        if !entered || !needed {
            return;
        }
        let text = if self.player.money >= SPRAY_PRICE {
            self.player.money -= SPRAY_PRICE;
            self.cars[ci].health = self.cars[ci].max_health;
            self.wanted = 0.0;
            self.sounds.push(Sound::Success);
            "RESPRAYED -$200"
        } else {
            "NEED $200"
        };
        self.floats.push(FloatText {
            pos: self.player.pos + Vec3::new(0.0, 2.2, 0.0),
            text: text.to_string(),
            color: [1.0, 0.5, 0.9],
            life: 2.0,
        });
    }

    pub(super) fn banner(&self) -> &'static str {
        if self.player.dead {
            if self.busted { "BUSTED" } else { "WASTED" }
        } else if matches!(self.mission.state, super::mission::MissionState::Done { .. }) {
            "MISSION PASSED!"
        } else {
            ""
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn aiming_locks_a_target_and_releasing_drops_it() {
        let mut g = Game::new(11);
        let p = g.player.pos;
        g.npcs[0].pos = p + Vec3::from_yaw(g.camera.yaw) * 3.0;
        g.update(DT, &InputState { aim: true, ..Default::default() });
        assert!(g.lock.is_some() && g.hud.lock.is_some());
        g.update(DT, &InputState::default());
        assert!(g.lock.is_none());
    }

    #[test]
    fn a_nearby_officer_busts_you_and_takes_the_guns() {
        let mut g = Game::new(12);
        g.wanted = 1.0;
        let c = g.npcs.iter().position(|n| n.kind == NpcKind::Cop).unwrap();
        for _ in 0..90 {
            g.npcs[c].pos = g.player.pos + Vec3::new(1.0, 0.0, 0.0);
            g.wanted = 1.0;
            g.update(DT, &InputState::default());
        }
        assert_eq!(g.hud.banner, "BUSTED");
        for _ in 0..200 {
            g.update(DT, &InputState::default());
        }
        assert!(!g.player.dead);
        assert_eq!(g.player.reserve, [0; 6]);
    }

    #[test]
    fn the_spray_shop_clears_the_heat() {
        let mut g = Game::new(13);
        g.player.car = Some(0);
        g.player.pos = g.spray;
        g.player.money = 500.0;
        g.wanted = 3.0;
        g.cars[0].health = 20.0;
        g.update_spray();
        assert_eq!((g.wanted, g.player.money, g.cars[0].health), (0.0, 300.0, g.cars[0].max_health));
    }
}
