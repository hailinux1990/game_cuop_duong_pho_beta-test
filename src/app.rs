//! Ties the simulation to the renderer. Shared by the browser and native builds.

use crate::game::entities::InputState;
use crate::game::Game;
use crate::gfx::gl::Gl;
use crate::gfx::{palette_for, FrameParams, Palette, Renderer};
use crate::hud::{self, HudContext};
use crate::math::{Mat4, Vec3};
use crate::mesh::MeshBuilder;
use crate::prefab::DynMesh;
use crate::texture;

/// Owns the game, the renderer and the per-frame vertex buffers.
pub struct App {
    pub game: Game,
    pub renderer: Renderer,
    pub dm: DynMesh,
    pub hud_mesh: MeshBuilder,
    pub radar_mesh: MeshBuilder,
    pub width: i32,
    pub height: i32,
    pub time: f32,
    pub show_hud: bool,
    /// Diagnostics reported after construction.
    pub stats: AppStats,
}

#[derive(Clone, Debug, Default)]
pub struct AppStats {
    pub world_batches: usize,
    pub world_glow_batches: usize,
    pub lcg_batches: usize,
    pub colliders: usize,
    pub road_nodes: usize,
    pub npcs: usize,
    pub cars: usize,
}

impl App {
    pub fn new(gl: Gl, width: i32, height: i32, seed: u32) -> Result<App, String> {
        let game = Game::new(seed);
        let textures = texture::build_all();

        // The world geometry is generated inside `Game::new` for the collision
        // data; regenerate only once more is wasteful, so build the batches here
        // from a fresh generation with the same seed — deterministic by design.
        let build = crate::world::gen::generate(seed);

        let renderer = Renderer::new(
            gl,
            width,
            height,
            &build.opaque,
            &build.emissive,
            &textures,
            &build.world.radar,
        )?;

        let (wb, wgb) = renderer.stats();
        let lcg_lights = build.opaque.iter().map(|b| b.verts.len()).sum::<usize>();
        let stats = AppStats {
            world_batches: wb,
            world_glow_batches: wgb,
            lcg_batches: lcg_lights,
            colliders: build.world.colliders.len(),
            road_nodes: build.world.nodes.len(),
            npcs: game.npcs.len(),
            cars: game.cars.len(),
        };

        Ok(App {
            game,
            renderer,
            dm: DynMesh::new(),
            hud_mesh: MeshBuilder::with_capacity(4096, 2048),
            radar_mesh: MeshBuilder::with_capacity(64, 8),
            width,
            height,
            time: 0.0,
            show_hud: true,
            stats,
        })
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        self.width = w;
        self.height = h;
        self.renderer.resize(w, h);
    }

    /// Advance the simulation one frame.
    pub fn step(&mut self, dt: f32, input: &InputState) {
        self.time += dt;
        self.game.update(dt, input);
    }

    pub fn palette(&self) -> Palette {
        palette_for(self.game.clock, self.game.weather.gloom(), self.game.weather.rain_amount())
    }

    /// Build the camera matrices for the current frame.
    pub fn camera_matrices(&self) -> (Mat4, Mat4, Vec3) {
        let cam = &self.game.camera;
        let scope = cam.scope;
        let fwd = cam.forward();
        let eye = cam.pos;
        // While scoped the camera looks straight down the barrel.
        let target = cam.target + fwd * (scope * 90.0);
        let view = Mat4::look_at(eye, target, Vec3::UP);
        let aspect = self.width as f32 / self.height.max(1) as f32;
        let proj = Mat4::perspective(cam.fov, aspect, 0.12, 900.0);
        let vp = proj.mul(view);
        (vp, vp.inverse(), eye)
    }

    /// Render one frame.
    pub fn render(&mut self) {
        let (vp, inv_vp, cam_pos) = self.camera_matrices();
        let pal = self.palette();

        // Dynamic entities, culled around the camera.
        self.game.build_dynamic(&mut self.dm, cam_pos, 165.0);
        let near_cars = self.game.cars.iter().filter(|c| c.pos.dist_xz(cam_pos) < 165.0).count();
        let near_drivers = self
            .game
            .cars
            .iter()
            .filter(|c| c.pos.dist_xz(cam_pos) < 165.0 && c.driver_look.is_some() && c.role != crate::game::entities::CarRole::Player)
            .count();

        // HUD.
        self.hud_mesh.verts.clear();
        self.hud_mesh.indices.clear();
        self.radar_mesh.verts.clear();
        self.radar_mesh.indices.clear();
        // The settings overlay is drawn even when the HUD is hidden.
        let menu_open = self.game.menu_open;
        if menu_open
            || self.game.cheat_open
            || (self.show_hud && self.game.hud_visible && !self.game.player.dead)
        {
            let w = self.width as f32;
            let h = self.height as f32;
            let weapon = crate::game::combat::weapon(self.game.player.weapon);
            let armed = matches!(
                weapon.kind,
                crate::game::combat::WeaponKind::Gun | crate::game::combat::WeaponKind::Bomb
            );
            let aim_target = self
                .game
                .aim_target
                .and_then(|p| hud::project(&vp, p, w, h));
            let ctx = HudContext {
                width: w,
                height: h,
                player_pos: self.game.player.pos,
                radar_yaw: self.game.camera.yaw,
                radar_world: self.game.world.radar_world,
                vp,
                hurt_flash: self.game.hurt_flash,
                scope: self.game.camera.scope,
                crosshair: self.game.player.aim_blend > 0.5 || self.game.camera.scope > 0.2,
                elapsed: self.game.elapsed,
                paused: menu_open,
                armed,
                aim_target,
                menu_rows: if menu_open { self.game.menu_rows() } else { Vec::new() },
                rebinding: self.game.rebinding_label(),
                cheat_open: self.game.cheat_open,
                cheat_text: self.game.cheat_text.clone(),
                cheat_message: if self.game.cheat_message_t > 0.0 {
                    self.game.cheat_message.clone()
                } else {
                    String::new()
                },
                cheat_rows: &crate::game::Game::CHEATS,
            };
            hud::draw(&self.game.hud, &ctx, &mut self.hud_mesh, &mut self.radar_mesh);

            // Floating world labels.
            let floats: Vec<(Vec3, String, [f32; 3])> = self
                .game
                .floats
                .iter()
                .map(|f| (f.pos, f.text.clone(), f.color))
                .collect();
            let s = (h / 720.0).max(0.75);
            hud::draw_floats(&mut self.hud_mesh, &vp, &floats, w, h, s);
        }

        if std::env::var("LIBERTY_DEBUG").is_ok() {
            eprintln!(
                "hud verts={} tris={} | radar verts={} tris={} | dyn solid={} glow={}",
                self.hud_mesh.verts.len(),
                self.hud_mesh.tri_count(),
                self.radar_mesh.verts.len(),
                self.radar_mesh.tri_count(),
                self.dm.solid.vertex_count(),
                self.dm.glow.vertex_count()
            );
            eprintln!(
                "near cars {} (with visible driver {}) | aim_target {:?}",
                near_cars,
                near_drivers,
                self.game.aim_target
            );
            if let Some(v) = self.hud_mesh.verts.last() {
                eprintln!("last hud vertex color = {:?} pos = {:?}", v.color, v.pos);
            }
        }
        let params = FrameParams {
            vp,
            inv_vp,
            cam_pos,
            pal,
            time: self.time,
            aspect: self.width as f32 / self.height.max(1) as f32,
        };
        self.renderer.frame(&params, &self.dm, &self.hud_mesh, &self.radar_mesh);
    }
}
