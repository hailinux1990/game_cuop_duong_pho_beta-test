//! The GTA III style HUD: an embedded 5x7 pixel font, a rotating radar, money,
//! wanted stars, health/armour bars and mission text. Everything draws into
//! 2D vertex buffers — no browser DOM involved.

use crate::game::{BlipKind, HudState};
use crate::math::{clamp, Mat4, Vec3};
use crate::mesh::MeshBuilder;

pub const FONT_W: usize = 5;
pub const FONT_H: usize = 7;

/// 5x7 glyphs for ASCII 32..=126, one byte per row, MSB = leftmost pixel.
const GLYPHS: [[u8; FONT_H]; 95] = [
    [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000], // ' '
    [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100], // !
    [0b01010, 0b01010, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000], // "
    [0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010], // #
    [0b00100, 0b01111, 0b10100, 0b01110, 0b00101, 0b11110, 0b00100], // $
    [0b11000, 0b11001, 0b00010, 0b00100, 0b01000, 0b10011, 0b00011], // %
    [0b01100, 0b10010, 0b10100, 0b01000, 0b10101, 0b10010, 0b01101], // &
    [0b00100, 0b00100, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000], // '
    [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010], // (
    [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000], // )
    [0b00000, 0b00100, 0b10101, 0b01110, 0b10101, 0b00100, 0b00000], // *
    [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000], // +
    [0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00100, 0b01000], // ,
    [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000], // -
    [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100], // .
    [0b00001, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b10000], // /
    [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110], // 0
    [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110], // 1
    [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111], // 2
    [0b11111, 0b00010, 0b00100, 0b00010, 0b00001, 0b10001, 0b01110], // 3
    [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010], // 4
    [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110], // 5
    [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110], // 6
    [0b11111, 0b10001, 0b00001, 0b00010, 0b00100, 0b00100, 0b00100], // 7
    [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110], // 8
    [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100], // 9
    [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000], // :
    [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b00100, 0b01000], // ;
    [0b00010, 0b00100, 0b01000, 0b10000, 0b01000, 0b00100, 0b00010], // <
    [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000], // =
    [0b01000, 0b00100, 0b00010, 0b00001, 0b00010, 0b00100, 0b01000], // >
    [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b00000, 0b00100], // ?
    [0b01110, 0b10001, 0b10111, 0b10101, 0b10111, 0b10000, 0b01110], // @
    [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001], // A
    [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110], // B
    [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110], // C
    [0b11110, 0b01001, 0b01001, 0b01001, 0b01001, 0b01001, 0b11110], // D
    [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111], // E
    [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000], // F
    [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110], // G
    [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001], // H
    [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110], // I
    [0b00001, 0b00001, 0b00001, 0b00001, 0b10001, 0b10001, 0b01110], // J
    [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001], // K
    [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111], // L
    [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001], // M
    [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001], // N
    [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110], // O
    [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000], // P
    [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101], // Q
    [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001], // R
    [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110], // S
    [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100], // T
    [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110], // U
    [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100], // V
    [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001], // W
    [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001], // X
    [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100], // Y
    [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111], // Z
    [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110], // [
    [0b10000, 0b10000, 0b01000, 0b00100, 0b00010, 0b00001, 0b00001], // \
    [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110], // ]
    [0b00100, 0b01010, 0b10001, 0b00000, 0b00000, 0b00000, 0b00000], // ^
    [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111], // _
    [0b01000, 0b00100, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000], // `
    [0b00000, 0b00000, 0b01110, 0b00001, 0b01111, 0b10001, 0b01111], // a
    [0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b11110], // b
    [0b00000, 0b00000, 0b01110, 0b10000, 0b10000, 0b10000, 0b01110], // c
    [0b00001, 0b00001, 0b01111, 0b10001, 0b10001, 0b10001, 0b01111], // d
    [0b00000, 0b00000, 0b01110, 0b10001, 0b11111, 0b10000, 0b01110], // e
    [0b00110, 0b01001, 0b01000, 0b11100, 0b01000, 0b01000, 0b01000], // f
    [0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110], // g
    [0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001], // h
    [0b00100, 0b00000, 0b01100, 0b00100, 0b00100, 0b00100, 0b01110], // i
    [0b00010, 0b00000, 0b00110, 0b00010, 0b00010, 0b10010, 0b01100], // j
    [0b10000, 0b10000, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010], // k
    [0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110], // l
    [0b00000, 0b00000, 0b11010, 0b10101, 0b10101, 0b10101, 0b10101], // m
    [0b00000, 0b00000, 0b11110, 0b10001, 0b10001, 0b10001, 0b10001], // n
    [0b00000, 0b00000, 0b01110, 0b10001, 0b10001, 0b10001, 0b01110], // o
    [0b00000, 0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000], // p
    [0b00000, 0b01111, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001], // q
    [0b00000, 0b00000, 0b10110, 0b11001, 0b10000, 0b10000, 0b10000], // r
    [0b00000, 0b00000, 0b01111, 0b10000, 0b01110, 0b00001, 0b11110], // s
    [0b01000, 0b01000, 0b11100, 0b01000, 0b01000, 0b01001, 0b00110], // t
    [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b10011, 0b01101], // u
    [0b00000, 0b00000, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100], // v
    [0b00000, 0b00000, 0b10001, 0b10001, 0b10101, 0b10101, 0b01010], // w
    [0b00000, 0b00000, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001], // x
    [0b00000, 0b10001, 0b10001, 0b10001, 0b01111, 0b00001, 0b01110], // y
    [0b00000, 0b00000, 0b11111, 0b00010, 0b00100, 0b01000, 0b11111], // z
    [0b00110, 0b01000, 0b01000, 0b11000, 0b01000, 0b01000, 0b00110], // {
    [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100], // |
    [0b01100, 0b00010, 0b00010, 0b00011, 0b00010, 0b00010, 0b01100], // }
    [0b00000, 0b00000, 0b01000, 0b10101, 0b00010, 0b00000, 0b00000], // ~
];

#[inline]
fn glyph(c: char) -> &'static [u8; FONT_H] {
    let i = c as usize;
    if (32..127).contains(&i) {
        &GLYPHS[i - 32]
    } else {
        &GLYPHS['?' as usize - 32]
    }
}

/// Width of a string in pixels at scale 1.
pub fn text_width(s: &str, scale: f32) -> f32 {
    let n = s.chars().count() as f32;
    n * 6.0 * scale
}

// ---------------------------------------------------------------------------
// 2D drawing primitives
// ---------------------------------------------------------------------------

#[inline]
fn rect(mb: &mut MeshBuilder, x0: f32, y0: f32, x1: f32, y1: f32, c: [f32; 4]) {
    let n = [0.0, 0.0, 1.0];
    let i0 = mb.push_vertex(Vec3::new(x0, y0, 0.0), Vec3::new(n[0], n[1], n[2]), [0.0, 0.0], c);
    let i1 = mb.push_vertex(Vec3::new(x1, y0, 0.0), Vec3::new(n[0], n[1], n[2]), [1.0, 0.0], c);
    let i2 = mb.push_vertex(Vec3::new(x1, y1, 0.0), Vec3::new(n[0], n[1], n[2]), [1.0, 1.0], c);
    let i3 = mb.push_vertex(Vec3::new(x0, y1, 0.0), Vec3::new(n[0], n[1], n[2]), [0.0, 1.0], c);
    mb.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
}

#[inline]
pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> [f32; 4] {
    [r, g, b, a]
}

fn quad_uv(mb: &mut MeshBuilder, pts: [[f32; 2]; 4], uv: [[f32; 2]; 4], c: [f32; 4]) {
    let n = Vec3::new(0.0, 0.0, 1.0);
    let i0 = mb.push_vertex(Vec3::new(pts[0][0], pts[0][1], 0.0), n, uv[0], c);
    let i1 = mb.push_vertex(Vec3::new(pts[1][0], pts[1][1], 0.0), n, uv[1], c);
    let i2 = mb.push_vertex(Vec3::new(pts[2][0], pts[2][1], 0.0), n, uv[2], c);
    let i3 = mb.push_vertex(Vec3::new(pts[3][0], pts[3][1], 0.0), n, uv[3], c);
    mb.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
}

/// Draw pixel text. `y` is the top of the text box.
pub fn draw_text(mb: &mut MeshBuilder, s: &str, x: f32, y: f32, scale: f32, color: [f32; 4]) {
    let mut cx = x;
    for ch in s.chars() {
        if ch == '\n' {
            continue;
        }
        let g = glyph(ch);
        for (row, bits) in g.iter().enumerate() {
            if *bits == 0 {
                continue;
            }
            // Merge horizontal runs of lit pixels into one quad.
            let mut col = 0usize;
            while col < FONT_W {
                if bits & (1 << (FONT_W - 1 - col)) == 0 {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < FONT_W && bits & (1 << (FONT_W - 1 - col)) != 0 {
                    col += 1;
                }
                let x0 = cx + start as f32 * scale;
                let x1 = cx + col as f32 * scale;
                let y0 = y + row as f32 * scale;
                let y1 = y0 + scale;
                rect(mb, x0, y0, x1, y1, color);
            }
        }
        cx += 6.0 * scale;
    }
}

/// Draw text with a one-pixel drop shadow so it reads over any background.
pub fn draw_text_shadow(mb: &mut MeshBuilder, s: &str, x: f32, y: f32, scale: f32, color: [f32; 4]) {
    let shadow = rgba(0.0, 0.0, 0.0, color[3] * 0.8);
    let o = scale.max(1.0);
    draw_text(mb, s, x + o, y + o, scale, shadow);
    draw_text(mb, s, x, y, scale, color);
}

/// Right-aligned text.
pub fn draw_text_right(mb: &mut MeshBuilder, s: &str, x_right: f32, y: f32, scale: f32, color: [f32; 4]) {
    draw_text_shadow(mb, s, x_right - text_width(s, scale), y, scale, color);
}

/// A filled 5-point star, used for the wanted level.
fn star(mb: &mut MeshBuilder, cx: f32, cy: f32, r: f32, color: [f32; 4]) {
    let n = Vec3::new(0.0, 0.0, 1.0);
    let mut pts = [(0.0f32, 0.0f32); 10];
    for (i, p) in pts.iter_mut().enumerate() {
        let a = -core::f32::consts::FRAC_PI_2 + i as f32 * core::f32::consts::PI / 5.0;
        let rad = if i % 2 == 0 { r } else { r * 0.42 };
        *p = (cx + a.cos() * rad, cy + a.sin() * rad);
    }
    let c = mb.push_vertex(Vec3::new(cx, cy, 0.0), n, [0.5, 0.5], color);
    let base = mb.verts.len() as u32;
    for (px, py) in pts.iter() {
        mb.push_vertex(Vec3::new(*px, *py, 0.0), n, [0.5, 0.5], color);
    }
    for i in 0..10u32 {
        let next = (i + 1) % 10;
        mb.indices.extend_from_slice(&[c, base + i, base + next]);
    }
}

/// A framed panel with a title strip, GTA-III-ish.
fn panel(mb: &mut MeshBuilder, x0: f32, y0: f32, x1: f32, y1: f32) {
    rect(mb, x0, y0, x1, y1, rgba(0.02, 0.02, 0.03, 0.72));
    let bw = 2.0;
    let edge = rgba(0.78, 0.66, 0.34, 0.9);
    rect(mb, x0, y0, x1, y0 + bw, edge);
    rect(mb, x0, y1 - bw, x1, y1, edge);
    rect(mb, x0, y0, x0 + bw, y1, edge);
    rect(mb, x1 - bw, y0, x1, y1, edge);
}

/// A horizontal meter (health / armour).
fn meter(mb: &mut MeshBuilder, x: f32, y: f32, w: f32, h: f32, frac: f32, fg: [f32; 4], bg: [f32; 4]) {
    rect(mb, x, y, x + w, y + h, rgba(0.0, 0.0, 0.0, 0.62));
    rect(mb, x + 1.5, y + 1.5, x + w - 1.5, y + h - 1.5, bg);
    let f = clamp(frac, 0.0, 1.0);
    if f > 0.0 {
        rect(mb, x + 1.5, y + 1.5, x + 1.5 + (w - 3.0) * f, y + h - 1.5, fg);
    }
}

// ---------------------------------------------------------------------------
// HUD context & drawing
// ---------------------------------------------------------------------------

/// Extra state the HUD needs that is not in `HudState`.
pub struct HudContext {
    pub width: f32,
    pub height: f32,
    pub player_pos: Vec3,
    /// Radar rotation: the direction that should point "up" on the radar.
    pub radar_yaw: f32,
    pub radar_world: f32,
    pub vp: Mat4,
    pub hurt_flash: f32,
    /// 0..1 sniper scope overlay.
    pub scope: f32,
    /// Draw the centre crosshair.
    pub crosshair: bool,
    pub elapsed: f32,
    pub paused: bool,
    /// Holding a gun or a bomb: show the weapon reticle.
    pub armed: bool,
    /// Screen position of the NPC the auto-aim is locked onto.
    pub aim_target: Option<(f32, f32)>,
    /// Settings menu rows: `(label, key, selected)`.
    pub menu_rows: Vec<(String, String, bool)>,
    /// Label of the action waiting for a new key.
    pub rebinding: Option<String>,
    /// Cheat console state.
    pub cheat_open: bool,
    pub cheat_text: String,
    pub cheat_message: String,
    pub cheat_rows: &'static [(&'static str, &'static str)],
}

const HUD_GOLD: [f32; 4] = [0.95, 0.74, 0.28, 1.0];
const HUD_WHITE: [f32; 4] = [0.90, 0.88, 0.84, 1.0];
const HUD_GREEN: [f32; 4] = [0.36, 0.86, 0.34, 1.0];
const HUD_RED: [f32; 4] = [0.85, 0.20, 0.18, 1.0];
const HUD_BLUE: [f32; 4] = [0.30, 0.52, 0.90, 1.0];

/// Draw the whole HUD.
///
/// `mesh` holds untextured quads; `radar_mesh` holds the textured radar map.
pub fn draw(hud: &HudState, ctx: &HudContext, mesh: &mut MeshBuilder, radar_mesh: &mut MeshBuilder) {
    let w = ctx.width;
    let h = ctx.height;
    // UI scale so the HUD is readable at any resolution.
    let s = (h / 720.0).max(0.75);

    // --- damage flash ----------------------------------------------------
    if ctx.hurt_flash > 0.01 {
        let a = clamp(ctx.hurt_flash, 0.0, 0.7) * 0.55;
        rect(mesh, 0.0, 0.0, w, h, rgba(0.62, 0.04, 0.02, a));
    }

    // --- radar -----------------------------------------------------------
    let radar_size = 168.0 * s;
    let rx = 24.0 * s;
    let ry = h - radar_size - 30.0 * s;
    draw_radar(hud, ctx, radar_mesh, mesh, rx, ry, radar_size, s);

    // Clock and district right under the radar.
    draw_text_shadow(mesh, &hud.clock, rx + 2.0 * s, ry + radar_size + 6.0 * s, 2.4 * s, HUD_WHITE);
    draw_text_shadow(
        mesh,
        &format!("{}  {}", hud.district, hud.weather),
        rx + 62.0 * s,
        ry + radar_size + 6.0 * s,
        1.7 * s,
        HUD_GOLD,
    );

    // --- money (top right, GTA III green) --------------------------------
    let money = format!("${:08}", (hud.money.max(0.0)) as u32);
    draw_text_right(mesh, &money, w - 22.0 * s, 20.0 * s, 3.6 * s, HUD_GREEN);

    // --- wanted stars ----------------------------------------------------
    if hud.wanted > 0 {
        for i in 0..hud.wanted.min(5) {
            let cx = w - 30.0 * s - i as f32 * 26.0 * s;
            let cy = 78.0 * s;
            star(mesh, cx, cy, 10.0 * s, rgba(0.1, 0.1, 0.1, 0.65));
            star(mesh, cx, cy, 8.4 * s, if i + 1 <= hud.wanted { rgba(0.98, 0.82, 0.16, 1.0) } else { rgba(0.35, 0.33, 0.3, 0.8) });
        }
    }

    // --- weapon + ammo (top right, under the money) ----------------------
    let wy = 108.0 * s;
    draw_text_right(mesh, &hud.weapon_name, w - 22.0 * s, wy, 2.1 * s, HUD_WHITE);
    if hud.ammo_clip > 0 || hud.ammo_reserve > 0 {
        let ammo = format!("{:>3} / {}", hud.ammo_clip, hud.ammo_reserve);
        let col = if hud.reloading > 0.0 { HUD_GOLD } else { HUD_WHITE };
        draw_text_right(mesh, &ammo, w - 22.0 * s, wy + 22.0 * s, 1.9 * s, col);
    }
    if hud.reloading > 0.0 {
        let label = "RELOADING";
        draw_text_right(mesh, label, w - 22.0 * s, wy + 44.0 * s, 1.5 * s, HUD_GOLD);
    }

    // --- health and armour (bottom right) --------------------------------
    let bar_w = 200.0 * s;
    let bar_h = 16.0 * s;
    let bx = w - bar_w - 24.0 * s;
    let by = h - 62.0 * s;
    meter(mesh, bx, by, bar_w, bar_h, hud.health / 100.0, HUD_RED, rgba(0.35, 0.08, 0.07, 0.75));
    // Armour is always shown, full or empty, so the player can see it at a glance.
    meter(
        mesh,
        bx,
        by + bar_h + 6.0 * s,
        bar_w,
        bar_h,
        hud.armor / 100.0,
        HUD_BLUE,
        rgba(0.08, 0.14, 0.35, 0.75),
    );
    let av = format!("{:>3}", hud.armor as u32);
    draw_text_right(mesh, &av, bx - 8.0 * s, by + bar_h + 2.0 * s, 1.7 * s, HUD_BLUE);
    let hv = format!("{:>3}", hud.health as u32);
    draw_text_right(mesh, &hv, bx - 8.0 * s, by - 2.0 * s, 1.7 * s, HUD_RED);

    // --- speedometer when driving ----------------------------------------
    if hud.in_car {
        let spd = format!("{:>3} KM/H", hud.speed_kmh as u32);
        draw_text_shadow(mesh, &spd, w * 0.5 - text_width(&spd, 2.6 * s) * 0.5, h - 52.0 * s, 2.6 * s, HUD_GOLD);
        let name = &hud.car_name;
        if !name.is_empty() {
            draw_text_shadow(
                mesh,
                name,
                w * 0.5 - text_width(name, 1.6 * s) * 0.5,
                h - 74.0 * s,
                1.6 * s,
                HUD_WHITE,
            );
        }
    }

    // --- mission panel (top left) ----------------------------------------
    let title = &hud.mission_title;
    let detail = &hud.mission_detail;
    if !title.is_empty() {
        let pw = 300.0 * s;
        let ph = 54.0 * s;
        panel(mesh, 20.0 * s, 20.0 * s, 20.0 * s + pw, 20.0 * s + ph);
        draw_text_shadow(mesh, title, 32.0 * s, 28.0 * s, 2.2 * s, HUD_GOLD);
        draw_text_shadow(mesh, detail, 32.0 * s, 54.0 * s, 1.7 * s, HUD_WHITE);
    }

    // --- settings menu ---------------------------------------------------
    if !ctx.menu_rows.is_empty() {
        draw_settings(mesh, ctx, w, h, s);
    }

    // --- cheat console ---------------------------------------------------
    if ctx.cheat_open {
        draw_cheats(mesh, ctx, w, h, s);
    }

    // --- crosshair / weapon reticle ---------------------------------------
    if (ctx.crosshair || ctx.armed) && ctx.scope < 0.3 {
        if let Some((tx, ty)) = ctx.aim_target {
            draw_target_lock(mesh, tx, ty, s, ctx.elapsed);
        }
        let cx = w * 0.5;
        let cy = h * 0.5;
        let g = 4.0 * s;
        let len = 9.0 * s;
        let c = rgba(1.0, 1.0, 1.0, 0.75);
        rect(mesh, cx - g - len, cy - 1.0, cx - g, cy + 1.0, c);
        rect(mesh, cx + g, cy - 1.0, cx + g + len, cy + 1.0, c);
        rect(mesh, cx - 1.0, cy - g - len, cx + 1.0, cy - g, c);
        rect(mesh, cx - 1.0, cy + g, cx + 1.0, cy + g + len, c);
    }

    // --- sniper scope ----------------------------------------------------
    if ctx.scope > 0.05 {
        draw_scope(mesh, w, h, ctx.scope, s);
    }

    // --- lock-on marker: green -> red as the target weakens ---------------
    if let Some((head, hp)) = hud.lock {
        if let Some((px, py)) = project(&ctx.vp, head, w, h) {
            let col = rgba(1.0 - hp, hp * 0.9, 0.1, 1.0);
            let r = 9.0 * s;
            quad_uv(mesh, [[px - r, py - r], [px + r, py - r], [px, py + r * 0.4], [px, py + r * 0.4]], [[0.0; 2]; 4], col);
        }
    }

    // --- WASTED / BUSTED / MISSION PASSED ----------------------------------
    if !hud.banner.is_empty() {
        let col = if hud.banner.starts_with("MISSION") { HUD_GOLD } else { HUD_RED };
        let size = 6.0 * s;
        draw_text_shadow(mesh, hud.banner, w * 0.5 - text_width(hud.banner, size) * 0.5, h * 0.36, size, col);
    }

    // --- paused overlay --------------------------------------------------
    if ctx.paused {
        rect(mesh, 0.0, 0.0, w, h, rgba(0.0, 0.0, 0.0, 0.55));
        let t = "PAUSED";
        draw_text_shadow(mesh, t, w * 0.5 - text_width(t, 5.0 * s) * 0.5, h * 0.42, 5.0 * s, HUD_GOLD);
    }
}

/// Rotating radar with blips and a north marker.
#[allow(clippy::too_many_arguments)]
fn draw_radar(
    hud: &HudState,
    ctx: &HudContext,
    radar_mesh: &mut MeshBuilder,
    mesh: &mut MeshBuilder,
    rx: f32,
    ry: f32,
    size: f32,
    s: f32,
) {
    // Backing plate.
    rect(mesh, rx - 4.0 * s, ry - 4.0 * s, rx + size + 4.0 * s, ry + size + 4.0 * s, rgba(0.05, 0.06, 0.08, 0.82));

    // The map quad, rotated so the player's heading points up.
    let span = 210.0; // metres across the radar
    let half = size * 0.5;
    let cx = rx + half;
    let cy = ry + half;
    let yaw = ctx.radar_yaw;
    let world = ctx.radar_world.max(1.0);
    let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    let mut pts = [[0.0f32; 2]; 4];
    let mut uvs = [[0.0f32; 2]; 4];
    for (i, (nx, ny)) in corners.iter().enumerate() {
        let sx = nx * half;
        let sy = ny * half;
        // Screen offset rotated into world space.
        let wx = sx * (span / size);
        let wy = sy * (span / size);
        let (sr, cr) = yaw.sin_cos();
        let dx = wx * cr - wy * sr;
        let dz = wx * sr + wy * cr;
        let wxp = ctx.player_pos.x + dx;
        let wzp = ctx.player_pos.z + dz;
        pts[i] = [cx + sx, cy + sy];
        uvs[i] = [
            (wxp + world) / (2.0 * world),
            (wzp + world) / (2.0 * world),
        ];
    }
    // Radar texture spans the whole map, so UVs are clamped by CLAMP_TO_EDGE.
    quad_uv(radar_mesh, pts, uvs, rgba(1.0, 1.0, 1.0, 1.0));

    // Blips, rotated with the map.
    let (sr, cr) = yaw.sin_cos();
    for b in &hud.blips {
        let dx = b.pos.x - ctx.player_pos.x;
        let dz = b.pos.z - ctx.player_pos.z;
        // Inverse of the map rotation.
        let rx2 = dx * cr + dz * sr;
        let rz2 = -dx * sr + dz * cr;
        let scale = size / span;
        let px = cx + rx2 * scale;
        let py = cy + rz2 * scale;
        if px < rx || px > rx + size || py < ry || py > ry + size {
            continue;
        }
        let col = rgba(b.color[0], b.color[1], b.color[2], 0.95);
        match b.kind {
            BlipKind::Mission => {
                let r = 5.0 * s;
                rect(mesh, px - r, py - r, px + r, py + r, rgba(0.05, 0.04, 0.0, 0.8));
                rect(mesh, px - r * 0.7, py - r * 0.7, px + r * 0.7, py + r * 0.7, col);
            }
            BlipKind::Square => {
                let r = 3.4 * s;
                rect(mesh, px - r, py - r, px + r, py + r, col);
            }
            BlipKind::Dot => {
                let r = 2.2 * s;
                rect(mesh, px - r, py - r, px + r, py + r, col);
            }
        }
    }

    // Player arrow in the middle (always pointing up).
    let a = 6.5 * s;
    let arrow = rgba(0.98, 0.92, 0.35, 1.0);
    rect(mesh, cx - 1.6 * s, cy - a, cx + 1.6 * s, cy + a * 0.8, rgba(0.05, 0.05, 0.05, 0.85));
    rect(mesh, cx - 1.0 * s, cy - a * 0.85, cx + 1.0 * s, cy + a * 0.6, arrow);

    // North tick, rotating around the rim.
    let nr = half - 7.0 * s;
    let nx = cx + (-yaw.sin()) * nr;
    let ny = cy + (-yaw.cos()) * nr;
    rect(mesh, nx - 2.5 * s, ny - 2.5 * s, nx + 2.5 * s, ny + 2.5 * s, rgba(0.95, 0.92, 0.85, 0.95));

    // Frame.
    let bw = 2.0 * s;
    let edge = rgba(0.82, 0.70, 0.36, 0.95);
    rect(mesh, rx - bw, ry - bw, rx + size + bw, ry, edge);
    rect(mesh, rx - bw, ry + size, rx + size + bw, ry + size + bw, edge);
    rect(mesh, rx - bw, ry - bw, rx, ry + size + bw, edge);
    rect(mesh, rx + size, ry - bw, rx + size + bw, ry + size + bw, edge);
}

/// Reticle locked on a target: four corner brackets, a centre pip and a
/// spinning outer ring, drawn at the target's projected screen position.
fn draw_target_lock(mesh: &mut MeshBuilder, x: f32, y: f32, s: f32, t: f32) {
    let white = rgba(1.0, 0.95, 0.72, 0.95);
    let dark = rgba(0.0, 0.0, 0.0, 0.6);
    let r = 15.0 * s;
    let len = 7.0 * s;
    let th = 2.0 * s;
    // Bracket corners.
    let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
    for (i, (sx, sy)) in corners.iter().enumerate() {
        let cx = x + sx * r;
        let cy = y + sy * r;
        let hx = if *sx < 0.0 { len } else { -len };
        let vy = if *sy < 0.0 { len } else { -len };
        // Horizontal arm.
        let x0 = if hx > 0.0 { cx } else { cx + hx };
        rect(mesh, x0, cy - th * 0.5, x0 + hx.abs(), cy + th * 0.5, dark);
        rect(mesh, x0, cy - th * 0.5 * 0.6, x0 + hx.abs(), cy + th * 0.5 * 0.6, white);
        // Vertical arm.
        let y0 = if vy > 0.0 { cy } else { cy + vy };
        rect(mesh, cx - th * 0.5, y0, cx + th * 0.5, y0 + vy.abs(), dark);
        rect(mesh, cx - th * 0.5 * 0.6, y0, cx + th * 0.5 * 0.6, y0 + vy.abs(), white);
        let _ = i;
    }
    // Centre pip.
    rect(mesh, x - 1.6 * s, y - 1.6 * s, x + 1.6 * s, y + 1.6 * s, white);
    rect(mesh, x - 3.2 * s, y - 0.6 * s, x + 3.2 * s, y + 0.6 * s, white);
    rect(mesh, x - 0.6 * s, y - 3.2 * s, x + 0.6 * s, y + 3.2 * s, white);
    // Pulsing ring so the lock reads at a glance.
    let pulse = 0.5 + 0.5 * (t * 6.0).sin();
    let rr = r + 7.0 * s + pulse * 3.0 * s;
    let seg = 28;
    for i in 0..seg {
        let a = i as f32 / seg as f32 * core::f32::consts::TAU;
        let px = x + a.cos() * rr;
        let py = y + a.sin() * rr;
        let q = 1.4 * s;
        rect(mesh, px - q, py - q, px + q, py + q, rgba(1.0, 0.85, 0.3, 0.5 * (1.0 - pulse * 0.5)));
    }
}

/// The cheat console: the list of commands plus the line being typed.
fn draw_cheats(mesh: &mut MeshBuilder, ctx: &HudContext, w: f32, h: f32, s: f32) {
    rect(mesh, 0.0, 0.0, w, h, rgba(0.02, 0.02, 0.04, 0.74));

    let row_h = 26.0 * s;
    let rows = ctx.cheat_rows.len();
    let panel_w = 620.0 * s;
    let panel_h = (rows as f32 + 3.2) * row_h + 46.0 * s;
    let x0 = (w - panel_w) * 0.5;
    let y0 = ((h - panel_h) * 0.5).max(10.0);
    panel(mesh, x0, y0, x0 + panel_w, y0 + panel_h);

    draw_text_shadow(mesh, "CHEAT CONSOLE", x0 + 22.0 * s, y0 + 14.0 * s, 2.2 * s, HUD_GOLD);

    let mut y = y0 + 46.0 * s;
    for (cmd, effect) in ctx.cheat_rows.iter() {
        draw_text(mesh, cmd, x0 + 26.0 * s, y, 1.7 * s, HUD_WHITE);
        draw_text_right(mesh, effect, x0 + panel_w - 30.0 * s, y, 1.5 * s, HUD_GOLD);
        y += row_h;
    }

    // Input line with a blinking cursor.
    let line_y = y + 8.0 * s;
    rect(
        mesh,
        x0 + 18.0 * s,
        line_y - 5.0 * s,
        x0 + panel_w - 18.0 * s,
        line_y + 20.0 * s,
        rgba(0.0, 0.0, 0.0, 0.55),
    );
    let cursor = if (ctx.elapsed * 2.0).fract() < 0.5 { "_" } else { "" };
    let typed = format!("> {}{}", ctx.cheat_text, cursor);
    draw_text(mesh, &typed, x0 + 28.0 * s, line_y, 2.0 * s, HUD_GREEN);

    let hint = if ctx.cheat_message.is_empty() {
        "TYPE A COMMAND + ENTER      ESC: CLOSE".to_string()
    } else {
        ctx.cheat_message.clone()
    };
    draw_text_shadow(
        mesh,
        &hint,
        x0 + 22.0 * s,
        y0 + panel_h - 30.0 * s,
        1.5 * s,
        if ctx.cheat_message.is_empty() { HUD_GOLD } else { HUD_GREEN },
    );
}

/// The controls / settings panel.
fn draw_settings(mesh: &mut MeshBuilder, ctx: &HudContext, w: f32, h: f32, s: f32) {
    // Dim the world behind the panel.
    rect(mesh, 0.0, 0.0, w, h, rgba(0.02, 0.02, 0.04, 0.72));

    let rows = &ctx.menu_rows;
    let row_h = 25.0 * s;
    let panel_w = 620.0 * s;
    let panel_h = (rows.len() as f32 + 2.6) * row_h + 34.0 * s;
    let x0 = (w - panel_w) * 0.5;
    let y0 = ((h - panel_h) * 0.5).max(10.0);
    panel(mesh, x0, y0, x0 + panel_w, y0 + panel_h);

    draw_text_shadow(mesh, "SETTINGS - CONTROLS", x0 + 22.0 * s, y0 + 14.0 * s, 2.2 * s, HUD_GOLD);

    let mut y = y0 + 44.0 * s;
    for (label, key, selected) in rows.iter() {
        if *selected {
            rect(
                mesh,
                x0 + 12.0 * s,
                y - 4.0 * s,
                x0 + panel_w - 12.0 * s,
                y + row_h - 4.0 * s,
                rgba(0.95, 0.74, 0.28, 0.22),
            );
        }
        let col = if *selected { HUD_GOLD } else { HUD_WHITE };
        draw_text(mesh, label, x0 + 26.0 * s, y, 1.7 * s, col);
        if !key.is_empty() {
            draw_text_right(mesh, key, x0 + panel_w - 30.0 * s, y, 1.7 * s, col);
        }
        y += row_h;
    }

    let footer = match &ctx.rebinding {
        Some(label) => format!("PRESS A KEY FOR {label}   (ESC CANCELS)"),
        None => "UP/DOWN: SELECT    ENTER: REBIND    ESC: BACK".to_string(),
    };
    draw_text_shadow(
        mesh,
        &footer,
        x0 + 22.0 * s,
        y0 + panel_h - 28.0 * s,
        1.5 * s,
        if ctx.rebinding.is_some() { HUD_GREEN } else { HUD_GOLD },
    );
}

/// First-person sniper scope: black surround, reticle, range ladder.
fn draw_scope(mesh: &mut MeshBuilder, w: f32, h: f32, amount: f32, s: f32) {
    let cx = w * 0.5;
    let cy = h * 0.5;
    let r = h.min(w) * 0.40;
    let a = clamp(amount, 0.0, 1.0);
    let black = rgba(0.0, 0.0, 0.0, a);

    // Everything outside the circle's bounding square is solid black.
    rect(mesh, 0.0, 0.0, cx - r, h, black);
    rect(mesh, cx + r, 0.0, w, h, black);
    rect(mesh, cx - r, 0.0, cx + r, cy - r, black);
    rect(mesh, cx - r, cy + r, cx + r, h, black);

    // Fill the annulus between the circle and the square with a fan of quads.
    let seg = 72;
    let n = Vec3::new(0.0, 0.0, 1.0);
    for i in 0..seg {
        let a0 = i as f32 / seg as f32 * core::f32::consts::TAU;
        let a1 = (i + 1) as f32 / seg as f32 * core::f32::consts::TAU;
        let inner0 = (cx + a0.cos() * r, cy + a0.sin() * r);
        let inner1 = (cx + a1.cos() * r, cy + a1.sin() * r);
        let outer0 = (cx + a0.cos() * r * 2.6, cy + a0.sin() * r * 2.6);
        let outer1 = (cx + a1.cos() * r * 2.6, cy + a1.sin() * r * 2.6);
        let i0 = mesh.push_vertex(Vec3::new(inner0.0, inner0.1, 0.0), n, [0.0, 0.0], black);
        let i1 = mesh.push_vertex(Vec3::new(inner1.0, inner1.1, 0.0), n, [0.0, 0.0], black);
        let i2 = mesh.push_vertex(Vec3::new(outer1.0, outer1.1, 0.0), n, [0.0, 0.0], black);
        let i3 = mesh.push_vertex(Vec3::new(outer0.0, outer0.1, 0.0), n, [0.0, 0.0], black);
        mesh.indices.extend_from_slice(&[i0, i1, i2, i0, i2, i3]);
    }

    // Reticle.
    let line = rgba(0.15, 0.95, 0.25, 0.85 * a);
    rect(mesh, cx - r, cy - 1.0 * s, cx - 6.0 * s, cy + 1.0 * s, line);
    rect(mesh, cx + 6.0 * s, cy - 1.0 * s, cx + r, cy + 1.0 * s, line);
    rect(mesh, cx - 1.0 * s, cy - r, cx + 1.0 * s, cy - 6.0 * s, line);
    rect(mesh, cx - 1.0 * s, cy + 6.0 * s, cx + 1.0 * s, cy + r, line);

    // Mil dots down the vertical and across the horizontal.
    for k in 1..=6 {
        let d = k as f32 * r * 0.135;
        let t = 2.0 * s;
        rect(mesh, cx - t, cy + d - t, cx + t, cy + d + t, line);
        rect(mesh, cx - t, cy - d - t, cx + t, cy - d + t, line);
        rect(mesh, cx - d - t, cy - t, cx - d + t, cy + t, line);
        rect(mesh, cx + d - t, cy - t, cx + d + t, cy + t, line);
    }

    // Dead centre dot.
    rect(mesh, cx - 2.4 * s, cy - 2.4 * s, cx + 2.4 * s, cy + 2.4 * s, rgba(0.95, 0.12, 0.1, a));
}

/// Project a world point to HUD pixels. Returns `None` when behind the camera.
pub fn project(vp: &Mat4, p: Vec3, w: f32, h: f32) -> Option<(f32, f32)> {
    let m = &vp.m;
    let x = m[0] * p.x + m[4] * p.y + m[8] * p.z + m[12];
    let y = m[1] * p.x + m[5] * p.y + m[9] * p.z + m[13];
    let wc = m[3] * p.x + m[7] * p.y + m[11] * p.z + m[15];
    if wc <= 0.001 {
        return None;
    }
    let ndc_x = x / wc;
    let ndc_y = y / wc;
    Some(((ndc_x * 0.5 + 0.5) * w, (1.0 - (ndc_y * 0.5 + 0.5)) * h))
}

/// Draw floating world labels such as `+$150`.
pub fn draw_floats(
    mesh: &mut MeshBuilder,
    vp: &Mat4,
    floats: &[(Vec3, String, [f32; 3])],
    w: f32,
    h: f32,
    s: f32,
) {
    for (pos, text, color) in floats {
        if let Some((px, py)) = project(vp, *pos, w, h) {
            let scale = 2.0 * s;
            draw_text_shadow(
                mesh,
                text,
                px - text_width(text, scale) * 0.5,
                py,
                scale,
                rgba(color[0], color[1], color[2], 1.0),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn font_covers_printable_ascii() {
        assert_eq!(GLYPHS.len(), 95);
        for c in 32u8..127 {
            let g = glyph(c as char);
            assert_eq!(g.len(), FONT_H);
            if c != 32 {
                assert!(g.iter().any(|b| *b != 0), "glyph for {:?} is blank", c as char);
            }
        }
        // Unknown characters fall back to '?'.
        assert_eq!(glyph('\u{1F600}'), glyph('?'));
    }

    #[test]
    fn text_width_matches_the_advance() {
        assert!((text_width("AB", 1.0) - 12.0).abs() < 1e-6);
        assert!((text_width("A", 2.0) - 12.0).abs() < 1e-6);
    }

    #[test]
    fn drawing_text_emits_geometry() {
        let mut mb = MeshBuilder::new();
        draw_text(&mut mb, "WASTED", 10.0, 10.0, 2.0, [1.0, 1.0, 1.0, 1.0]);
        assert!(mb.tri_count() > 20, "only {} triangles", mb.tri_count());
        let (lo, hi) = mb.bounds();
        assert!(lo.x >= 10.0 && hi.x <= 10.0 + text_width("WASTED", 2.0));
        assert!(hi.y > lo.y);
    }

    #[test]
    fn stars_and_meters_stay_within_their_box() {
        let mut mb = MeshBuilder::new();
        star(&mut mb, 100.0, 100.0, 10.0, [1.0, 1.0, 0.0, 1.0]);
        let (lo, hi) = mb.bounds();
        assert!(lo.x >= 90.0 - 0.01 && hi.x <= 110.0 + 0.01);
        assert_eq!(mb.tri_count(), 10);

        let mut mb2 = MeshBuilder::new();
        meter(&mut mb2, 0.0, 0.0, 100.0, 10.0, 0.5, [1.0, 0.0, 0.0, 1.0], [0.2, 0.0, 0.0, 1.0]);
        let (lo2, hi2) = mb2.bounds();
        assert!(lo2.x >= 0.0 && hi2.x <= 100.0);
    }

    #[test]
    fn project_maps_the_screen_centre_to_the_middle() {
        let vp = Mat4::perspective(1.0, 1.5, 0.1, 100.0).mul(Mat4::look_at(
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
            Vec3::UP,
        ));
        let p = project(&vp, Vec3::ZERO, 800.0, 600.0).unwrap();
        assert!((p.0 - 400.0).abs() < 1.0, "x {}", p.0);
        assert!((p.1 - 300.0).abs() < 1.0, "y {}", p.1);
        // A point behind the camera projects to nothing.
        assert!(project(&vp, Vec3::new(0.0, 0.0, 10.0), 800.0, 600.0).is_none());
    }

    #[test]
    fn screen_right_when_the_camera_looks_along_plus_z() {
        // Camera sits behind the origin looking down +Z, like the default chase cam.
        let vp = Mat4::perspective(1.0, 1.5, 0.1, 100.0).mul(Mat4::look_at(
            Vec3::new(0.0, 0.0, -10.0),
            Vec3::ZERO,
            Vec3::UP,
        ));
        let plus_x = project(&vp, Vec3::new(1.0, 0.0, 0.0), 800.0, 600.0).unwrap();
        let minus_x = project(&vp, Vec3::new(-1.0, 0.0, 0.0), 800.0, 600.0).unwrap();
        // Whichever lands at the larger pixel x is on the player's right.
        assert!(
            minus_x.0 > plus_x.0,
            "-X should be screen-right when looking along +Z (got +X at {}, -X at {})",
            plus_x.0,
            minus_x.0
        );
    }

    #[test]
    fn radar_only_emits_textured_geometry() {
        let mut mesh = MeshBuilder::new();
        let mut radar = MeshBuilder::new();
        let mut hud = HudState::default();
        hud.money = 1234.0;
        hud.health = 80.0;
        hud.clock = "18:30".to_string();
        hud.weapon_name = "9MM".to_string();
        hud.ammo_clip = 12;
        hud.ammo_reserve = 48;
        hud.district = "STAUNTON ISLAND".to_string();
        hud.weather = "OVERCAST".to_string();
        hud.wanted = 3;
        hud.mission_title = "CLEAN UP".to_string();
        hud.mission_detail = "0/3 gang members down".to_string();
        let vp = Mat4::IDENTITY;
        let ctx = HudContext {
            width: 1280.0,
            height: 720.0,
            player_pos: Vec3::ZERO,
            radar_yaw: 0.4,
            radar_world: 384.0,
            vp,
            hurt_flash: 0.0,
            scope: 0.0,
            crosshair: true,
            elapsed: 1.0,
            paused: false,
            armed: true,
            aim_target: Some((640.0, 300.0)),
            menu_rows: Vec::new(),
            rebinding: None,
            cheat_open: false,
            cheat_text: String::new(),
            cheat_message: String::new(),
            cheat_rows: &crate::game::Game::CHEATS,
        };
        draw(&hud, &ctx, &mut mesh, &mut radar);
        assert_eq!(radar.tri_count(), 2, "radar should be one quad");
        assert!(mesh.tri_count() > 300, "hud too sparse: {}", mesh.tri_count());
        // Everything must stay on screen.
        let (lo, hi) = mesh.bounds();
        assert!(lo.x >= -1.0 && hi.x <= 1281.0, "x {}..{}", lo.x, hi.x);
        assert!(lo.y >= -1.0 && hi.y <= 721.0, "y {}..{}", lo.y, hi.y);
    }
}
