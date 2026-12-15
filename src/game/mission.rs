//! The mission chain: wipe out a gang crew, then drive a car to the drop,
//! then reach a contact. Completing one pays out and starts the next.

use crate::math::Vec3;

use super::{Game, NpcKind};

#[derive(Clone, Debug)]
pub enum MissionState {
    /// Picking the next job.
    Starting,
    /// Kill `need` gang members; `done` counts the ones the player got.
    Kill { need: u32, done: u32 },
    /// Reach a point, optionally while driving.
    Reach { point: Vec3, require_car: bool },
    /// Just finished, showing the payout for a moment.
    Done { timer: f32, reward: f32 },
}

pub struct Mission {
    pub idx: u32,
    pub state: MissionState,
    /// Running total of gang members killed by the player.
    last_kills: u32,
}

impl Default for Mission {
    fn default() -> Mission {
        Mission::new(0)
    }
}

impl Mission {
    pub fn new(_seed: u32) -> Mission {
        Mission { idx: 0, state: MissionState::Starting, last_kills: 0 }
    }

    pub fn title(&self) -> String {
        match &self.state {
            MissionState::Starting => "NEW JOB".to_string(),
            MissionState::Kill { .. } => "CLEAN UP".to_string(),
            MissionState::Reach { require_car: true, .. } => "STREET RUN".to_string(),
            MissionState::Reach { .. } => "MEET THE CONTACT".to_string(),
            MissionState::Done { .. } => "JOB DONE".to_string(),
        }
    }

    pub fn detail(&self) -> String {
        match &self.state {
            MissionState::Starting => "Looking for work...".to_string(),
            MissionState::Kill { need, done } => format!("{done}/{need} gang members down"),
            MissionState::Reach { require_car: true, .. } => "Drive to the drop-off".to_string(),
            MissionState::Reach { require_car: false, .. } => "Reach the marker".to_string(),
            MissionState::Done { reward, .. } => format!("+${} paid", *reward as i32),
        }
    }

    /// Where the on-screen marker should sit, if anywhere.
    pub fn marker(&self) -> Option<Vec3> {
        match &self.state {
            MissionState::Reach { point, .. } => Some(*point),
            _ => None,
        }
    }

    fn next_job(&mut self, game: &mut Game) {
        // Cycle through the three job types.
        match self.idx % 3 {
            0 => {
                let need = 3 + (self.idx / 3) * 2;
                self.state = MissionState::Kill { need: need.min(10), done: 0 };
                // Make sure there are targets to hunt.
                game.ensure_gang_supply(self.state_need());
            }
            1 => {
                let point = game.world.random_road_point(&mut game.rng, game.player.pos, 60.0);
                self.state = MissionState::Reach { point, require_car: true };
            }
            _ => {
                let point = game.world.random_land_point(&mut game.rng, game.player.pos, 50.0);
                self.state = MissionState::Reach { point, require_car: false };
            }
        }
        self.idx += 1;
    }

    fn state_need(&self) -> u32 {
        match &self.state {
            MissionState::Kill { need, .. } => *need,
            _ => 0,
        }
    }

    fn complete(&mut self, game: &mut Game) {
        game.sounds.push(super::Sound::Success);
        let reward = 500.0 + (self.idx as f32) * 250.0;
        game.player.money += reward;
        // Payout in ammo and armour too.
        game.player.armor = (game.player.armor + 25.0).min(100.0);
        game.player.reserve[2] += 24;
        game.player.reserve[3] += 60;
        self.state = MissionState::Done { timer: 3.0, reward };
    }

    pub fn update(&mut self, game: &mut Game, dt: f32) {
        // Track player kills of gang members.
        let kills = game.gang_kills;
        let gained = kills.saturating_sub(self.last_kills);
        self.last_kills = kills;

        match &mut self.state {
            MissionState::Starting => {
                self.next_job(game);
            }
            MissionState::Kill { need, done } => {
                *done = (*done + gained).min(*need);
                // Keep the streets stocked with targets.
                if game.gang_alive() < 6 {
                    game.ensure_gang_supply(6);
                }
                if *done >= *need {
                    self.complete(game);
                }
            }
            MissionState::Reach { point, require_car } => {
                let p = *point;
                let near = game.player.pos.dist_xz(p) < 4.5;
                let ok = near && (!*require_car || game.player.car.is_some());
                if ok {
                    self.complete(game);
                }
            }
            MissionState::Done { timer, .. } => {
                *timer -= dt;
                if *timer <= 0.0 {
                    self.state = MissionState::Starting;
                }
            }
        }
    }

    /// Distance from the player to the current objective, if it has one.
    pub fn distance(&self, from: Vec3) -> Option<f32> {
        self.marker().map(|m| from.dist_xz(m))
    }
}

/// Where the "clean up" marker should point: the nearest live gang member.
pub fn nearest_gang_pos(game: &Game) -> Option<Vec3> {
    let mut best: Option<Vec3> = None;
    let mut best_d = f32::INFINITY;
    for n in &game.npcs {
        if n.dead || n.kind != NpcKind::Gang {
            continue;
        }
        let d = n.pos.dist_xz(game.player.pos);
        if d < best_d {
            best_d = d;
            best = Some(n.pos);
        }
    }
    best
}
