//! Procedural low-poly characters and vehicles, rebuilt each frame into the
//! dynamic vertex buffers (so animation and damage can be baked straight in).

use crate::math::{clamp, Mat4, Vec3};
use crate::mesh::{rgb8, MeshBuilder};

/// Dynamic geometry buckets rebuilt every frame.
#[derive(Default)]
pub struct DynMesh {
    /// Opaque solids — people, car bodies, debris (drawn with `Mat::Plain`).
    pub solid: MeshBuilder,
    /// Car glazing (drawn with `Mat::Glass`).
    pub glass: MeshBuilder,
    /// Additive glow — lamps, muzzle flashes, tracers, explosions.
    pub glow: MeshBuilder,
}

impl DynMesh {
    pub fn new() -> DynMesh {
        DynMesh {
            solid: MeshBuilder::with_capacity(4096, 8192),
            glass: MeshBuilder::with_capacity(512, 1024),
            glow: MeshBuilder::with_capacity(512, 1024),
        }
    }

    pub fn clear(&mut self) {
        self.solid.verts.clear();
        self.solid.indices.clear();
        self.glass.verts.clear();
        self.glass.indices.clear();
        self.glow.verts.clear();
        self.glow.indices.clear();
    }

    pub fn solid_tris(&self) -> usize {
        self.solid.tri_count() + self.glass.tri_count()
    }
}

// ---------------------------------------------------------------------------
// People
// ---------------------------------------------------------------------------

pub const SKIN_TONES: [[f32; 4]; 6] = [
    rgb8(0xE0, 0xB2, 0x94),
    rgb8(0xC8, 0x96, 0x74),
    rgb8(0xA8, 0x78, 0x56),
    rgb8(0x8A, 0x5E, 0x40),
    rgb8(0x6E, 0x48, 0x30),
    rgb8(0xD4, 0xA8, 0x8A),
];

pub const HAIR_TONES: [[f32; 4]; 5] = [
    rgb8(0x1A, 0x16, 0x14),
    rgb8(0x2E, 0x20, 0x18),
    rgb8(0x4A, 0x32, 0x1E),
    rgb8(0x6A, 0x52, 0x30),
    rgb8(0x8A, 0x82, 0x78),
];

pub const SHIRT_TONES: [[f32; 4]; 10] = [
    rgb8(0x3A, 0x4E, 0x6A),
    rgb8(0x6A, 0x3A, 0x34),
    rgb8(0x2E, 0x3A, 0x2E),
    rgb8(0x8A, 0x86, 0x7A),
    rgb8(0x4A, 0x2E, 0x50),
    rgb8(0xA8, 0x9A, 0x3A),
    rgb8(0x2A, 0x2C, 0x32),
    rgb8(0x74, 0x2E, 0x2A),
    rgb8(0x30, 0x5A, 0x58),
    rgb8(0x9A, 0x94, 0x88),
];

pub const PANTS_TONES: [[f32; 4]; 6] = [
    rgb8(0x2A, 0x2E, 0x3A),
    rgb8(0x3A, 0x36, 0x30),
    rgb8(0x1E, 0x20, 0x24),
    rgb8(0x44, 0x3E, 0x34),
    rgb8(0x2E, 0x34, 0x2E),
    rgb8(0x50, 0x4A, 0x42),
];

#[derive(Clone, Copy)]
pub struct PedLook {
    pub skin: [f32; 4],
    pub hair: [f32; 4],
    pub shirt: [f32; 4],
    pub pants: [f32; 4],
    pub shoes: [f32; 4],
    /// Cap / uniform hat colour, `None` for bare headed.
    pub hat: Option<[f32; 4]>,
    /// 0 = short, 1 = long, 2 = bald.
    pub hair_style: u8,
    pub scale: f32,
    pub female: bool,
}

impl Default for PedLook {
    fn default() -> PedLook {
        PedLook {
            skin: SKIN_TONES[1],
            hair: HAIR_TONES[0],
            shirt: SHIRT_TONES[0],
            pants: PANTS_TONES[0],
            shoes: rgb8(0x1E, 0x1E, 0x20),
            hat: None,
            hair_style: 0,
            scale: 1.0,
            female: false,
        }
    }
}

/// Claude: black leather jacket, dark jeans, dark hair.
pub fn claude_look() -> PedLook {
    PedLook {
        skin: SKIN_TONES[0],
        hair: HAIR_TONES[0],
        shirt: rgb8(0x1C, 0x1C, 0x20),
        pants: rgb8(0x2A, 0x2E, 0x3A),
        shoes: rgb8(0x14, 0x14, 0x16),
        hat: None,
        hair_style: 0,
        scale: 1.0,
        female: false,
    }
}

/// LCPD patrol officer.
pub fn cop_look() -> PedLook {
    PedLook {
        skin: SKIN_TONES[2],
        hair: HAIR_TONES[1],
        shirt: rgb8(0x1E, 0x2A, 0x44),
        pants: rgb8(0x18, 0x20, 0x34),
        shoes: rgb8(0x10, 0x10, 0x12),
        hat: Some(rgb8(0x16, 0x1E, 0x30)),
        hair_style: 0,
        scale: 1.02,
        female: false,
    }
}

/// Mafia soldier: dark suit and hat.
pub fn mobster_look() -> PedLook {
    PedLook {
        skin: SKIN_TONES[3],
        hair: HAIR_TONES[0],
        shirt: rgb8(0x22, 0x22, 0x26),
        pants: rgb8(0x22, 0x22, 0x26),
        shoes: rgb8(0x10, 0x10, 0x12),
        hat: Some(rgb8(0x1A, 0x1A, 0x1C)),
        hair_style: 0,
        scale: 1.03,
        female: false,
    }
}

/// Street hood: hooded jacket and a cap.
pub fn thug_look(rng: &mut crate::rng::Rng) -> PedLook {
    PedLook {
        skin: *rng.pick(&SKIN_TONES),
        hair: *rng.pick(&HAIR_TONES),
        shirt: *rng.pick(&[rgb8(0x2E, 0x3A, 0x5A), rgb8(0x5A, 0x2A, 0x2A), rgb8(0x2A, 0x2A, 0x2E)]),
        pants: *rng.pick(&[rgb8(0x24, 0x26, 0x2C), rgb8(0x30, 0x2E, 0x28)]),
        shoes: rgb8(0x18, 0x18, 0x1A),
        hat: Some(*rng.pick(&[rgb8(0x2A, 0x2A, 0x2E), rgb8(0x34, 0x2A, 0x22)])),
        hair_style: 0,
        scale: rng.range(0.98, 1.05),
        female: false,
    }
}

pub fn random_look(rng: &mut crate::rng::Rng) -> PedLook {
    let female = rng.chance(0.46);
    let hats = [rgb8(0x2A, 0x2A, 0x30), rgb8(0x6A, 0x2E, 0x2A), rgb8(0x2E, 0x4A, 0x3A)];
    let shoes = [rgb8(0x1E, 0x1E, 0x20), rgb8(0x3A, 0x2E, 0x24), rgb8(0x2E, 0x2E, 0x34)];
    PedLook {
        skin: *rng.pick(&SKIN_TONES),
        hair: *rng.pick(&HAIR_TONES),
        shirt: *rng.pick(&SHIRT_TONES),
        pants: *rng.pick(&PANTS_TONES),
        shoes: *rng.pick(&shoes),
        hat: if rng.chance(0.22) { Some(*rng.pick(&hats)) } else { None },
        hair_style: if female {
            if rng.chance(0.6) {
                1
            } else {
                0
            }
        } else if rng.chance(0.15) {
            2
        } else {
            0
        },
        scale: if female {
            rng.range(0.88, 0.96)
        } else {
            rng.range(0.96, 1.06)
        },
        female,
    }
}

/// Animation state for a person.
#[derive(Clone, Copy, Default)]
pub struct PedPose {
    pub walk_phase: f32,
    /// 0 = standing still, 1 = full stride.
    pub walk_amt: f32,
    /// 0..1 lowering the body (crouch / crawl).
    pub crouch: f32,
    /// 0..1 raising both arms forward to hold a weapon.
    pub aim: f32,
    /// Sitting in a car.
    pub seated: bool,
    /// Weapon held in the right hand: 0 none, 1 knife, 2 pistol, 3 AK, 4 bomb, 5 sniper.
    pub weapon: u8,
}

/// A weapon held in the hand. `m` sits at the hand with +Z forward.
fn emit_weapon(mb: &mut MeshBuilder, slot: u8, m: Mat4, s: f32, tint: f32) {
    let steel = [0.26 * tint, 0.27 * tint, 0.30 * tint, 0.0];
    let dark = [0.11 * tint, 0.11 * tint, 0.12 * tint, 0.0];
    let wood = [0.38 * tint, 0.27 * tint, 0.16 * tint, 0.0];
    match slot {
        1 => {
            // Knife: short handle, long blade.
            mb.box_m(Vec3::new(-0.015 * s, -0.02 * s, -0.06 * s), Vec3::new(0.015 * s, 0.02 * s, 0.06 * s), dark, 1.0, m);
            mb.box_m(Vec3::new(-0.012 * s, -0.025 * s, 0.06 * s), Vec3::new(0.012 * s, 0.03 * s, 0.30 * s), steel, 1.0, m);
        }
        2 => {
            // 9mm pistol: slide, short barrel, grip.
            mb.box_m(Vec3::new(-0.022 * s, -0.02 * s, 0.00), Vec3::new(0.022 * s, 0.055 * s, 0.18 * s), dark, 1.0, m);
            mb.box_m(Vec3::new(-0.014 * s, -0.012 * s, 0.18 * s), Vec3::new(0.014 * s, 0.03 * s, 0.28 * s), steel, 1.0, m);
            mb.box_m(Vec3::new(-0.02 * s, -0.13 * s, 0.02 * s), Vec3::new(0.02 * s, -0.02 * s, 0.09 * s), dark, 1.0, m);
        }
        3 => {
            // AK-47: receiver, magazine, wooden stock and handguard.
            mb.box_m(Vec3::new(-0.03 * s, -0.035 * s, -0.16 * s), Vec3::new(0.03 * s, 0.045 * s, 0.55 * s), dark, 1.0, m);
            mb.box_m(Vec3::new(-0.028 * s, -0.17 * s, 0.14 * s), Vec3::new(0.028 * s, -0.035 * s, 0.24 * s), steel, 1.0, m);
            mb.box_m(Vec3::new(-0.03 * s, -0.045 * s, -0.42 * s), Vec3::new(0.03 * s, 0.04 * s, -0.16 * s), wood, 1.0, m);
            mb.box_m(Vec3::new(-0.028 * s, -0.03 * s, 0.28 * s), Vec3::new(0.028 * s, 0.04 * s, 0.44 * s), wood, 1.0, m);
        }
        4 => {
            // Grenade: chunky body with a cap.
            mb.box_m(Vec3::new(-0.05 * s, -0.05 * s, 0.02 * s), Vec3::new(0.05 * s, 0.06 * s, 0.12 * s), [0.28 * tint, 0.34 * tint, 0.22 * tint, 0.0], 1.0, m);
            mb.box_m(Vec3::new(-0.018 * s, 0.06 * s, 0.05 * s), Vec3::new(0.018 * s, 0.10 * s, 0.09 * s), steel, 1.0, m);
        }
        5 => {
            // Sniper: long rifle with a scope.
            mb.box_m(Vec3::new(-0.03 * s, -0.04 * s, -0.50 * s), Vec3::new(0.03 * s, 0.04 * s, 0.30 * s), wood, 1.0, m);
            mb.box_m(Vec3::new(-0.013 * s, -0.018 * s, 0.30 * s), Vec3::new(0.013 * s, 0.018 * s, 1.00 * s), steel, 1.0, m);
            mb.box_m(Vec3::new(-0.032 * s, 0.06 * s, -0.06 * s), Vec3::new(0.032 * s, 0.115 * s, 0.22 * s), dark, 1.0, m);
        }
        _ => {}
    }
}

/// Emit a roughly 180 cm tall low-poly person.
///
/// Local space: +Z is forward, +Y up, feet at y = 0.
pub fn emit_ped(mb: &mut MeshBuilder, look: &PedLook, pos: Vec3, yaw: f32, pose: &PedPose, tint: f32) {
    let s = look.scale;
    let crouch_drop = pose.crouch * 0.45 * s;
    let base = Mat4::translate(Vec3::new(pos.x, pos.y - crouch_drop, pos.z)).mul(Mat4::rotate_y(yaw));

    let shade = |c: [f32; 4]| -> [f32; 4] { [c[0] * tint, c[1] * tint, c[2] * tint, 0.0] };

    let hip_y = 0.88 * s;
    let shoulder_y = 1.36 * s;
    let head_y = 1.46 * s;

    let swing = (pose.walk_phase.sin()) * 0.62 * pose.walk_amt;
    let swing2 = -swing;
    let bob = (pose.walk_phase * 2.0).sin().abs() * 0.035 * pose.walk_amt;

    let hip = base.mul(Mat4::translate(Vec3::new(0.0, hip_y + bob, 0.0)));

    // --- legs -------------------------------------------------------------
    let leg_len = if pose.seated { 0.30 * s } else { hip_y - 0.06 * s };
    for (side, sw) in [(-1.0f32, swing), (1.0, swing2)] {
        let hip_x = side * 0.115 * s;
        let leg_rot = hip
            .mul(Mat4::translate(Vec3::new(hip_x, 0.0, 0.0)))
            .mul(Mat4::rotate_x(if pose.seated { -1.45 } else { sw }));
        let leg_m = leg_rot.mul(Mat4::scale(Vec3::new(0.155 * s, leg_len, 0.175 * s)));
        mb.box_m(
            Vec3::new(-0.5, -1.0, -0.5),
            Vec3::new(0.5, 0.0, 0.5),
            shade(look.pants),
            1.0,
            leg_m,
        );
        let shoe_m = leg_rot
            .mul(Mat4::translate(Vec3::new(0.0, -leg_len, 0.0)))
            .mul(Mat4::scale(Vec3::new(0.17 * s, 0.10 * s, 0.30 * s)));
        mb.box_m(
            Vec3::new(-0.5, -1.0, -0.35),
            Vec3::new(0.5, 0.0, 0.65),
            shade(look.shoes),
            1.0,
            shoe_m,
        );
    }

    // --- torso ------------------------------------------------------------
    let torso_len = shoulder_y - hip_y;
    let torso_m = hip.mul(Mat4::scale(Vec3::new(0.40 * s, torso_len, 0.23 * s)));
    mb.box_m(Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5), shade(look.shirt), 1.0, torso_m);
    let belt_m = hip
        .mul(Mat4::translate(Vec3::new(0.0, -0.02, 0.0)))
        .mul(Mat4::scale(Vec3::new(0.38 * s, 0.10 * s, 0.22 * s)));
    mb.box_m(Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5), shade(look.pants), 1.0, belt_m);

    // --- arms -------------------------------------------------------------
    let arm_len = 0.62 * s;
    let mut right_hand = Vec3::ZERO;
    for (side, sw) in [(-1.0f32, swing2), (1.0, swing)] {
        let sh_x = side * 0.245 * s;
        // Negative aim pitch swings the arms forward (+Z) instead of back.
        let arm_rot = hip
            .mul(Mat4::translate(Vec3::new(sh_x, torso_len, 0.0)))
            .mul(Mat4::rotate_x(sw * 0.7 - pose.aim * 1.45));
        let arm_m = arm_rot.mul(Mat4::scale(Vec3::new(0.135 * s, arm_len, 0.145 * s)));
        mb.box_m(Vec3::new(-0.5, -1.0, -0.5), Vec3::new(0.5, 0.0, 0.5), shade(look.shirt), 1.0, arm_m);
        let hand_base = arm_rot.mul(Mat4::translate(Vec3::new(0.0, -arm_len, 0.0)));
        if side > 0.0 {
            right_hand = hand_base.transform_point(Vec3::ZERO);
        }
        let hand_m = hand_base.mul(Mat4::scale(Vec3::new(0.12 * s, 0.11 * s, 0.12 * s)));
        mb.box_m(Vec3::new(-0.5, -1.0, -0.5), Vec3::new(0.5, 0.0, 0.5), shade(look.skin), 1.0, hand_m);
    }

    // --- held weapon ------------------------------------------------------
    if pose.weapon != 0 {
        // Point the muzzle along the character's facing; tilt it down a little
        // while the arms are not raised.
        let wm = Mat4::translate(right_hand)
            .mul(Mat4::rotate_y(yaw))
            .mul(Mat4::rotate_x(0.55 * (1.0 - pose.aim)));
        emit_weapon(mb, pose.weapon, wm, s, tint);
    }

    // --- head -------------------------------------------------------------
    let head_m = base.mul(Mat4::translate(Vec3::new(0.0, head_y, 0.0)));
    let head_box = head_m.mul(Mat4::scale(Vec3::new(0.24 * s, 0.26 * s, 0.24 * s)));
    mb.box_m(Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5), shade(look.skin), 1.0, head_box);

    // Hair.
    match look.hair_style {
        2 => {}
        1 => {
            let hair_m = head_m.mul(Mat4::scale(Vec3::new(0.28 * s, 0.46 * s, 0.27 * s)));
            mb.box_m(Vec3::new(-0.5, 0.34, -0.55), Vec3::new(0.5, 1.0, 0.32), shade(look.hair), 1.0, hair_m);
        }
        _ => {
            let hair_m = head_m
                .mul(Mat4::translate(Vec3::new(0.0, 0.20 * s, -0.01 * s)))
                .mul(Mat4::scale(Vec3::new(0.26 * s, 0.10 * s, 0.26 * s)));
            mb.box_m(Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5), shade(look.hair), 1.0, hair_m);
        }
    }

    // Hat.
    if let Some(hc) = look.hat {
        let hat_m = head_m
            .mul(Mat4::translate(Vec3::new(0.0, 0.235 * s, 0.0)))
            .mul(Mat4::scale(Vec3::new(0.29 * s, 0.11 * s, 0.29 * s)));
        mb.box_m(Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5), shade(hc), 1.0, hat_m);
        let peak_m = head_m
            .mul(Mat4::translate(Vec3::new(0.0, 0.235 * s, 0.19 * s)))
            .mul(Mat4::scale(Vec3::new(0.26 * s, 0.035 * s, 0.16 * s)));
        mb.box_m(Vec3::new(-0.5, 0.0, -0.5), Vec3::new(0.5, 1.0, 0.5), shade(hc), 1.0, peak_m);
    }

    // Eyes: two dark slits on the face.
    for side in [-1.0f32, 1.0] {
        let eye_m = head_m
            .mul(Mat4::translate(Vec3::new(side * 0.062 * s, 0.16 * s, 0.125 * s)))
            .mul(Mat4::scale(Vec3::new(0.045 * s, 0.035 * s, 0.02 * s)));
        mb.box_m(
            Vec3::new(-0.5, 0.0, -0.5),
            Vec3::new(0.5, 1.0, 0.5),
            rgb8(0x18, 0x14, 0x14),
            1.0,
            eye_m,
        );
    }
}

/// The AI driver sitting inside a car, visible through the glass.
///
/// Mirrors the legacy `makeDriver`: a small figure in the driver seat that the
/// player can see when stealing the car.
pub fn emit_driver(dm: &mut DynMesh, look: &PedLook, car_pos: Vec3, car_yaw: f32, car_height: f32) {
    let f = Vec3::from_yaw(car_yaw);
    // Screen-right when facing +Z is -X, so the car's LEFT side is +X.
    let right = Vec3::new(f.z, 0.0, -f.x);
    // Driver seat: left-hand side (US cars), just ahead of the cabin centre.
    let seat = car_pos
        + right * 0.38
        + f * 0.18
        + Vec3::new(0.0, 0.94 * car_height - 1.72, 0.0);
    let pose = PedPose {
        walk_phase: 0.0,
        walk_amt: 0.0,
        crouch: 0.0,
        aim: 0.0,
        seated: true,
        weapon: 0,
    };
    emit_ped(&mut dm.solid, look, seat, car_yaw, &pose, 0.92);
}

// ---------------------------------------------------------------------------
// Vehicles
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CarKind {
    Sedan,
    Taxi,
    Muscle,
    Van,
    Truck,
    Police,
    Fbi,
    Ambulance,
    Sports,
    Pickup,
}

impl CarKind {
    pub fn length(self) -> f32 {
        match self {
            CarKind::Sedan => 4.40,
            CarKind::Taxi => 4.50,
            CarKind::Muscle => 4.70,
            CarKind::Sports => 4.30,
            CarKind::Van => 5.10,
            CarKind::Truck => 6.60,
            CarKind::Pickup => 5.00,
            CarKind::Police => 4.60,
            CarKind::Fbi => 4.70,
            CarKind::Ambulance => 5.40,
        }
    }

    pub fn width(self) -> f32 {
        match self {
            CarKind::Sedan | CarKind::Taxi | CarKind::Police => 1.86,
            CarKind::Muscle | CarKind::Sports | CarKind::Fbi => 1.92,
            CarKind::Van => 2.00,
            CarKind::Truck => 2.34,
            CarKind::Pickup => 1.98,
            CarKind::Ambulance => 2.10,
        }
    }

    pub fn height(self) -> f32 {
        match self {
            CarKind::Sedan | CarKind::Taxi | CarKind::Police => 1.42,
            CarKind::Muscle | CarKind::Sports | CarKind::Fbi => 1.28,
            CarKind::Van => 2.06,
            CarKind::Truck => 2.95,
            CarKind::Pickup => 1.72,
            CarKind::Ambulance => 2.45,
        }
    }

    pub fn wheel_radius(self) -> f32 {
        match self {
            CarKind::Truck => 0.48,
            CarKind::Van | CarKind::Ambulance => 0.40,
            _ => 0.34,
        }
    }

    pub fn mass(self) -> f32 {
        match self {
            CarKind::Truck => 4200.0,
            CarKind::Van | CarKind::Ambulance => 2200.0,
            CarKind::Police | CarKind::Fbi => 1750.0,
            _ => 1400.0,
        }
    }

    pub fn is_emergency(self) -> bool {
        matches!(self, CarKind::Police | CarKind::Fbi | CarKind::Ambulance)
    }

    pub fn label(self) -> &'static str {
        match self {
            CarKind::Sedan => "SEDAN",
            CarKind::Taxi => "TAXI",
            CarKind::Muscle => "MUSCLE",
            CarKind::Van => "VAN",
            CarKind::Truck => "TRUCK",
            CarKind::Police => "LCPD CRUISER",
            CarKind::Fbi => "FBI CRUISER",
            CarKind::Ambulance => "AMBULANCE",
            CarKind::Sports => "SPORTS",
            CarKind::Pickup => "PICKUP",
        }
    }
}

#[derive(Clone, Copy)]
pub struct CarSpec {
    pub kind: CarKind,
    pub body: [f32; 4],
    /// Second colour for the skirt and bumpers.
    pub trim: [f32; 4],
    pub handling: f32,
}

impl CarSpec {
    pub fn new(kind: CarKind, body: [f32; 4]) -> CarSpec {
        let trim = [body[0] * 0.72, body[1] * 0.72, body[2] * 0.72, 0.0];
        let handling = match kind {
            CarKind::Sports => 1.35,
            CarKind::Muscle => 1.2,
            CarKind::Sedan | CarKind::Taxi | CarKind::Police | CarKind::Fbi => 1.0,
            CarKind::Van | CarKind::Ambulance => 0.82,
            CarKind::Truck => 0.62,
            CarKind::Pickup => 0.9,
        };
        CarSpec { kind, body, trim, handling }
    }

    pub fn police() -> CarSpec {
        CarSpec::new(CarKind::Police, rgb8(0xE4, 0xE2, 0xDA))
    }

    pub fn fbi() -> CarSpec {
        CarSpec::new(CarKind::Fbi, rgb8(0x1A, 0x1C, 0x22))
    }
}

pub const CAR_PAINTS: [[f32; 4]; 12] = [
    rgb8(0x8A, 0x8E, 0x94),
    rgb8(0x2E, 0x30, 0x36),
    rgb8(0x6A, 0x2E, 0x2A),
    rgb8(0x2E, 0x44, 0x5E),
    rgb8(0x3A, 0x4A, 0x38),
    rgb8(0x8A, 0x76, 0x36),
    rgb8(0x9A, 0x94, 0x86),
    rgb8(0x50, 0x2E, 0x4A),
    rgb8(0x2A, 0x5A, 0x56),
    rgb8(0x6E, 0x6E, 0x72),
    rgb8(0xB0, 0xAE, 0xA6),
    rgb8(0x40, 0x3A, 0x30),
];

pub fn random_car_spec(rng: &mut crate::rng::Rng) -> CarSpec {
    let kind = match rng.range_i(0, 99) {
        0..=34 => CarKind::Sedan,
        35..=49 => CarKind::Taxi,
        50..=61 => CarKind::Muscle,
        62..=70 => CarKind::Sports,
        71..=80 => CarKind::Van,
        81..=86 => CarKind::Pickup,
        87..=92 => CarKind::Truck,
        _ => CarKind::Sedan,
    };
    let body = if kind == CarKind::Taxi {
        rgb8(0xD8, 0xA8, 0x22)
    } else {
        *rng.pick(&CAR_PAINTS)
    };
    CarSpec::new(kind, body)
}

/// Per-frame vehicle placement.
#[derive(Clone, Copy, Default)]
pub struct CarPose {
    pub pos: Vec3,
    pub yaw: f32,
    /// Body roll while cornering (radians).
    pub roll: f32,
    /// Nose pitch under braking / acceleration.
    pub pitch: f32,
    pub wheel_spin: f32,
    pub steer: f32,
    /// 0 = pristine, 1 = wrecked.
    pub damage: f32,
    /// Emergency light phase for police cars.
    pub light_phase: f32,
}

/// Emit a car. Local space: +Z forward, +Y up, wheels resting on y = 0.
pub fn emit_car(dm: &mut DynMesh, spec: &CarSpec, pose: &CarPose) {
    let l = spec.kind.length();
    let w = spec.kind.width();
    let h = spec.kind.height();
    let wr = spec.kind.wheel_radius();

    let dmg = clamp(pose.damage, 0.0, 1.0);
    let soot = 1.0 - dmg * 0.55;
    let tint = |c: [f32; 4]| -> [f32; 4] { [c[0] * soot * 0.94, c[1] * soot * 0.92, c[2] * soot * 0.9, 0.0] };

    let base = Mat4::translate(pose.pos)
        .mul(Mat4::rotate_y(pose.yaw))
        .mul(Mat4::rotate_x(pose.pitch))
        .mul(Mat4::rotate_z(pose.roll));

    // --- chassis ----------------------------------------------------------
    let body_y0 = wr * 0.62;
    let body_y1 = h * 0.62;
    let body_m = base;
    {
        let body = &mut dm.solid;
        body.box_m(
            Vec3::new(-w * 0.5, body_y0, -l * 0.5),
            Vec3::new(w * 0.5, body_y1, l * 0.5),
            tint(spec.body),
            1.0,
            body_m,
        );
        body.box_m(
            Vec3::new(-w * 0.52, body_y0 - 0.06, -l * 0.5 - 0.05),
            Vec3::new(w * 0.52, body_y0 + 0.18, l * 0.5 + 0.05),
            tint(spec.trim),
            1.0,
            body_m,
        );
    }

    // --- cabin ------------------------------------------------------------
    let cabin_w = w * 0.86;
    let roof_y = h;
    let (cab_z0, cab_z1) = match spec.kind {
        CarKind::Van | CarKind::Truck | CarKind::Ambulance => (-l * 0.46, l * 0.30),
        CarKind::Pickup => (-l * 0.20, l * 0.24),
        _ => (-l * 0.26, l * 0.22),
    };
    // The cabin is a shell — roof slab plus four pillars — so the seated
    // driver is visible through the glass instead of buried in a solid box.
    let roof_thick = 0.09;
    dm.solid.box_m(
        Vec3::new(-cabin_w * 0.5, roof_y - roof_thick, cab_z0),
        Vec3::new(cabin_w * 0.5, roof_y, cab_z1),
        tint(spec.body),
        1.0,
        body_m,
    );
    for (px, pz) in [
        (-cabin_w * 0.5, cab_z0),
        (cabin_w * 0.5, cab_z0),
        (-cabin_w * 0.5, cab_z1),
        (cabin_w * 0.5, cab_z1),
    ] {
        dm.solid.box_m(
            Vec3::new(px - 0.06, body_y1, pz - 0.05),
            Vec3::new(px + 0.06, roof_y - roof_thick, pz + 0.05),
            tint(spec.body),
            1.0,
            body_m,
        );
    }

    // --- glazing ----------------------------------------------------------
    let glass_c = rgb8(0x9A, 0xB2, 0xC4);
    let gy0 = body_y1 + 0.06;
    let gy1 = roof_y - 0.07;
    {
        let g = &mut dm.glass;
        g.quad_m(
            Vec3::new(-cabin_w * 0.46, gy0, cab_z1 + 0.04),
            Vec3::new(cabin_w * 0.46, gy0, cab_z1 + 0.04),
            Vec3::new(cabin_w * 0.46, gy1, cab_z1 - 0.16),
            Vec3::new(-cabin_w * 0.46, gy1, cab_z1 - 0.16),
            [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            glass_c,
            body_m,
        );
        g.quad_m(
            Vec3::new(cabin_w * 0.46, gy0, cab_z0 - 0.04),
            Vec3::new(-cabin_w * 0.46, gy0, cab_z0 - 0.04),
            Vec3::new(-cabin_w * 0.46, gy1, cab_z0 + 0.14),
            Vec3::new(cabin_w * 0.46, gy1, cab_z0 + 0.14),
            [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            glass_c,
            body_m,
        );
        for side in [-1.0f32, 1.0] {
            let x = side * (cabin_w * 0.5 + 0.005);
            let (a, b) = if side > 0.0 {
                (Vec3::new(x, gy0, cab_z1 - 0.02), Vec3::new(x, gy0, cab_z0 + 0.02))
            } else {
                (Vec3::new(x, gy0, cab_z0 + 0.02), Vec3::new(x, gy0, cab_z1 - 0.02))
            };
            let (c, d) = (Vec3::new(x, gy1, b.z + 0.10), Vec3::new(x, gy1, a.z - 0.10));
            g.quad_m(a, b, c, d, [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]], glass_c, body_m);
        }
    }

    // --- wheels -----------------------------------------------------------
    let front_z = l * 0.5 - wr * 1.25;
    let rear_z = -l * 0.5 + wr * 1.25;
    let half_track = w * 0.5 - 0.06;
    for (side, z, steer) in [
        (-1.0f32, rear_z, 0.0f32),
        (1.0, rear_z, 0.0),
        (-1.0, front_z, pose.steer),
        (1.0, front_z, pose.steer),
    ] {
        let wm = base
            .mul(Mat4::translate(Vec3::new(side * half_track, wr, z)))
            .mul(Mat4::rotate_y(steer));
        wheel(&mut dm.solid, wm, wr, 0.22, pose.wheel_spin);
    }

    // --- body details -----------------------------------------------------
    if spec.kind == CarKind::Taxi {
        dm.solid.box_m(
            Vec3::new(-0.26, roof_y, -0.16),
            Vec3::new(0.26, roof_y + 0.16, 0.16),
            rgb8(0xF0, 0xC8, 0x40),
            1.0,
            body_m,
        );
    }
    if spec.kind == CarKind::Truck {
        dm.solid.box_m(
            Vec3::new(-w * 0.5, body_y1, -l * 0.5),
            Vec3::new(w * 0.5, h, -l * 0.14),
            rgb8(0x8E, 0x8A, 0x80),
            1.0,
            body_m,
        );
    }

    // --- lights -----------------------------------------------------------
    let lamp_y = body_y1 - 0.12;
    for side in [-1.0f32, 1.0] {
        let hp = base.transform_point(Vec3::new(side * w * 0.33, lamp_y, l * 0.5 + 0.04));
        dm.glow.box3(
            Vec3::new(hp.x - 0.16, hp.y - 0.08, hp.z - 0.05),
            Vec3::new(hp.x + 0.16, hp.y + 0.08, hp.z + 0.05),
            [0.85, 0.8, 0.62, 0.0],
            1.0,
        );
        let tp = base.transform_point(Vec3::new(side * w * 0.33, lamp_y, -l * 0.5 - 0.04));
        dm.glow.box3(
            Vec3::new(tp.x - 0.15, tp.y - 0.06, tp.z - 0.05),
            Vec3::new(tp.x + 0.15, tp.y + 0.06, tp.z + 0.05),
            [0.7, 0.11, 0.08, 0.0],
            1.0,
        );
    }

    // Police / FBI light bar flashing red-blue.
    if matches!(spec.kind, CarKind::Police | CarKind::Fbi) {
        let phase = pose.light_phase;
        let red = 0.5 + 0.5 * (phase * 9.0).sin();
        let blue = 0.5 + 0.5 * (phase * 9.0 + core::f32::consts::PI).sin();
        for (side, intensity, col) in [(-1.0f32, red, [1.0, 0.15, 0.12]), (1.0, blue, [0.2, 0.35, 1.0])] {
            let m = body_m.mul(Mat4::translate(Vec3::new(side * 0.42, roof_y + 0.02, -0.05)));
            dm.solid.box_m(
                Vec3::new(-0.24, 0.0, -0.13),
                Vec3::new(0.24, 0.13, 0.13),
                [col[0] * 0.5, col[1] * 0.5, col[2] * 0.5, 0.0],
                1.0,
                m,
            );
            let p = m.transform_point(Vec3::new(0.0, 0.13, 0.0));
            let b = 0.12 + intensity * 1.3;
            dm.glow.box3(
                Vec3::new(p.x - 0.3, p.y, p.z - 0.18),
                Vec3::new(p.x + 0.3, p.y + 0.3, p.z + 0.18),
                [col[0] * b, col[1] * b, col[2] * b, 0.0],
                1.0,
            );
        }
    }
}

/// Low-poly wheel, axis along local X.
fn wheel(mb: &mut MeshBuilder, wm: Mat4, r: f32, width: f32, spin: f32) {
    let seg = 8;
    let tyre = rgb8(0x16, 0x16, 0x18);
    let hub = rgb8(0x8A, 0x8C, 0x90);
    let rot = wm.mul(Mat4::rotate_x(spin));
    let hx = width * 0.5;
    for i in 0..seg {
        let a0 = i as f32 / seg as f32 * core::f32::consts::TAU;
        let a1 = (i + 1) as f32 / seg as f32 * core::f32::consts::TAU;
        let (s0, c0) = a0.sin_cos();
        let (s1, c1) = a1.sin_cos();
        let (y0, z0) = (c0 * r, s0 * r);
        let (y1, z1) = (c1 * r, s1 * r);
        mb.quad_m(
            Vec3::new(-hx, y0, z0),
            Vec3::new(hx, y0, z0),
            Vec3::new(hx, y1, z1),
            Vec3::new(-hx, y1, z1),
            [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]],
            tyre,
            rot,
        );
        mb.triangle(
            rot.transform_point(Vec3::new(hx + 0.005, 0.0, 0.0)),
            rot.transform_point(Vec3::new(hx + 0.005, y0 * 0.55, z0 * 0.55)),
            rot.transform_point(Vec3::new(hx + 0.005, y1 * 0.55, z1 * 0.55)),
            [[0.5, 0.5], [0.5, 1.0], [0.5, 0.0]],
            hub,
        );
    }
}

// ---------------------------------------------------------------------------
// Effects
// ---------------------------------------------------------------------------

/// A glowing bullet tracer from `a` to `b`.
pub fn emit_tracer(glow: &mut MeshBuilder, a: Vec3, b: Vec3, color: [f32; 3]) {
    let c = [color[0], color[1], color[2], 0.0];
    glow.beam(a, b, 0.05, c);
}

/// A glowing ball — muzzle flashes, explosions, pickups.
pub fn emit_glow_ball(glow: &mut MeshBuilder, pos: Vec3, r: f32, color: [f32; 3]) {
    let c = [color[0], color[1], color[2], 0.0];
    glow.sphere(pos.x, pos.y, pos.z, r, 4, 6, c);
}

pub fn emit_glow_box(glow: &mut MeshBuilder, min: Vec3, max: Vec3, color: [f32; 3]) {
    let c = [color[0], color[1], color[2], 0.0];
    glow.box3(min, max, c, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ped_mesh_has_plausible_bounds() {
        let mut mb = MeshBuilder::new();
        let look = claude_look();
        emit_ped(&mut mb, &look, Vec3::new(0.0, 0.0, 0.0), 0.0, &PedPose::default(), 1.0);
        let (lo, hi) = mb.bounds();
        assert!(lo.y > -0.06, "feet below ground: {}", lo.y);
        assert!(hi.y > 1.5 && hi.y < 2.1, "height {}", hi.y);
        assert!(mb.tri_count() > 40, "too few triangles: {}", mb.tri_count());
        assert!(hi.x - lo.x < 0.9, "too wide: {}", hi.x - lo.x);
        assert!(hi.z - lo.z < 0.9, "too deep: {}", hi.z - lo.z);
    }

    #[test]
    fn walking_changes_the_silhouette() {
        let mut a = MeshBuilder::new();
        let mut b = MeshBuilder::new();
        let look = random_look(&mut crate::rng::Rng::new(1));
        emit_ped(&mut a, &look, Vec3::ZERO, 0.0, &PedPose::default(), 1.0);
        let pose = PedPose { walk_phase: 1.2, walk_amt: 1.0, ..Default::default() };
        emit_ped(&mut b, &look, Vec3::ZERO, 0.0, &pose, 1.0);
        let (alo, ahi) = a.bounds();
        let (blo, bhi) = b.bounds();
        assert!((alo.y - blo.y).abs() < 0.2);
        assert!(ahi.y - alo.y - (bhi.y - blo.y) > 0.0, "stride should lower the head");
    }

    #[test]
    fn car_fits_its_advertised_footprint() {
        for kind in [CarKind::Sedan, CarKind::Van, CarKind::Truck, CarKind::Taxi, CarKind::Police] {
            let mut dm = DynMesh::new();
            let spec = CarSpec::new(kind, rgb8(0x80, 0x80, 0x90));
            emit_car(&mut dm, &spec, &CarPose::default());
            let (lo, hi) = dm.solid.bounds();
            let l = kind.length();
            let w = kind.width();
            assert!((hi.z - lo.z - l).abs() < 0.8, "{kind:?} length {} vs {}", hi.z - lo.z, l);
            assert!((hi.x - lo.x - w).abs() < 0.6, "{kind:?} width {} vs {}", hi.x - lo.x, w);
            assert!(lo.y > -0.1, "{kind:?} sinks below ground: {}", lo.y);
            assert!(hi.y > 1.0 && hi.y < 3.2, "{kind:?} height {}", hi.y);
            assert!(dm.solid.tri_count() > 50, "{kind:?} too few triangles");
        }
    }

    #[test]
    fn geometry_stays_in_a_reasonable_vertex_budget() {
        let mut dm = DynMesh::new();
        let spec = CarSpec::new(CarKind::Sedan, rgb8(0x80, 0x80, 0x90));
        emit_car(&mut dm, &spec, &CarPose::default());
        assert!(dm.solid.vertex_count() < 900, "car too heavy: {}", dm.solid.vertex_count());

        let mut mb = MeshBuilder::new();
        let look = random_look(&mut crate::rng::Rng::new(3));
        emit_ped(&mut mb, &look, Vec3::ZERO, 0.0, &PedPose::default(), 1.0);
        assert!(mb.vertex_count() < 500, "ped too heavy: {}", mb.vertex_count());
    }

    #[test]
    fn police_light_bar_emits_glow() {
        let mut dm = DynMesh::new();
        let spec = CarSpec::police();
        emit_car(&mut dm, &spec, &CarPose { light_phase: 0.3, ..Default::default() });
        assert!(!dm.glow.is_empty(), "police car should glow");
    }
}
