//! Weapon definitions — GTA III style arsenal: fists, knife, 9mm, AK-47, grenades, sniper.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WeaponKind {
    Melee,
    Gun,
    Bomb,
}

#[derive(Clone, Copy, Debug)]
pub struct Weapon {
    pub name: &'static str,
    pub kind: WeaponKind,
    pub damage: f32,
    pub head_damage: f32,
    pub cooldown: f32,
    /// Rounds per magazine.
    pub mag: u32,
    /// Spare rounds carried at the start.
    pub reserve: u32,
    pub range: f32,
    /// Cone half-angle in radians for hip fire.
    pub spread: f32,
    pub auto: bool,
    pub reload: f32,
    /// Camera kick per shot.
    pub recoil: f32,
    pub tracer: [f32; 3],
    /// Damage dealt to a vehicle per hit.
    pub car_damage: f32,
    pub noise: f32,
}

pub const WEAPONS: [Weapon; 6] = [
    Weapon {
        name: "FISTS",
        kind: WeaponKind::Melee,
        damage: 14.0,
        head_damage: 14.0,
        cooldown: 0.42,
        mag: 0,
        reserve: 0,
        range: 1.9,
        spread: 0.0,
        auto: false,
        reload: 0.0,
        recoil: 0.0,
        tracer: [1.0, 1.0, 1.0],
        car_damage: 0.0,
        noise: 0.0,
    },
    Weapon {
        name: "KNIFE",
        kind: WeaponKind::Melee,
        damage: 38.0,
        head_damage: 38.0,
        cooldown: 0.46,
        mag: 0,
        reserve: 0,
        range: 2.1,
        spread: 0.0,
        auto: false,
        reload: 0.0,
        recoil: 0.0,
        tracer: [1.0, 1.0, 1.0],
        car_damage: 0.0,
        noise: 0.0,
    },
    Weapon {
        name: "9MM",
        kind: WeaponKind::Gun,
        damage: 26.0,
        head_damage: 62.0,
        cooldown: 0.27,
        mag: 12,
        reserve: 60,
        range: 130.0,
        spread: 0.028,
        auto: false,
        reload: 1.05,
        recoil: 0.011,
        tracer: [1.0, 0.88, 0.55],
        car_damage: 1.0,
        noise: 26.0,
    },
    Weapon {
        name: "AK-47",
        kind: WeaponKind::Gun,
        damage: 31.0,
        head_damage: 78.0,
        cooldown: 0.105,
        mag: 30,
        reserve: 150,
        range: 200.0,
        spread: 0.04,
        auto: true,
        reload: 1.6,
        recoil: 0.005,
        tracer: [1.0, 0.78, 0.4],
        car_damage: 2.0,
        noise: 40.0,
    },
    Weapon {
        name: "GRENADE",
        kind: WeaponKind::Bomb,
        damage: 0.0,
        head_damage: 0.0,
        cooldown: 0.85,
        mag: 1,
        reserve: 6,
        range: 0.0,
        spread: 0.0,
        auto: false,
        reload: 0.9,
        recoil: 0.0,
        tracer: [1.0, 0.6, 0.2],
        car_damage: 3.0,
        noise: 0.0,
    },
    Weapon {
        name: "SNIPER",
        kind: WeaponKind::Gun,
        damage: 130.0,
        head_damage: 260.0,
        cooldown: 0.95,
        mag: 5,
        reserve: 20,
        range: 300.0,
        spread: 0.0035,
        auto: false,
        reload: 1.7,
        recoil: 0.026,
        tracer: [1.0, 0.92, 0.6],
        car_damage: 3.0,
        noise: 95.0,
    },
];

pub const SNIPER_SLOT: usize = 5;
/// GTA-style hip-fire auto-aim cone (radians).
pub const ASSIST_CONE: f32 = 0.22;
pub const ASSIST_CONE_AIM: f32 = 0.13;

#[inline]
pub fn weapon(slot: usize) -> &'static Weapon {
    &WEAPONS[slot.min(WEAPONS.len() - 1)]
}

#[inline]
pub fn is_melee(slot: usize) -> bool {
    weapon(slot).kind == WeaponKind::Melee
}

#[inline]
pub fn is_bomb(slot: usize) -> bool {
    weapon(slot).kind == WeaponKind::Bomb
}

#[inline]
pub fn uses_ammo(slot: usize) -> bool {
    matches!(weapon(slot).kind, WeaponKind::Gun | WeaponKind::Bomb)
}

/// Grenade blast radius and damage falloff.
pub const BLAST_RADIUS: f32 = 8.5;
pub const BLAST_DAMAGE: f32 = 140.0;

pub fn blast_damage_at(dist: f32) -> f32 {
    if dist >= BLAST_RADIUS {
        0.0
    } else {
        BLAST_DAMAGE * (1.0 - dist / BLAST_RADIUS).powf(0.8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_weapon_is_sane() {
        assert_eq!(WEAPONS.len(), 6);
        for (i, w) in WEAPONS.iter().enumerate() {
            assert!(w.cooldown > 0.0, "slot {i} zero cooldown");
            if w.kind == WeaponKind::Gun {
                assert!(w.mag > 0, "slot {i} gun without a magazine");
                assert!(w.range > 20.0, "slot {i} gun with no range");
                assert!(w.reload > 0.0, "slot {i} gun with no reload time");
            }
            if w.kind == WeaponKind::Melee {
                assert!(w.range > 1.0 && w.range < 4.0, "slot {i} melee range");
                assert_eq!(w.mag, 0);
            }
        }
    }

    #[test]
    fn sniper_is_the_heaviest_hitter() {
        assert!(weapon(SNIPER_SLOT).damage > weapon(3).damage);
        assert!(weapon(SNIPER_SLOT).range > weapon(2).range);
    }

    #[test]
    fn blast_falls_off_with_distance() {
        assert!(blast_damage_at(0.0) > blast_damage_at(4.0));
        assert_eq!(blast_damage_at(BLAST_RADIUS + 1.0), 0.0);
        assert!(blast_damage_at(1.0) <= BLAST_DAMAGE);
    }

    #[test]
    fn weapon_helpers_agree() {
        assert!(is_melee(0) && is_melee(1));
        assert!(!is_melee(2));
        assert!(is_bomb(4));
        assert!(uses_ammo(2) && uses_ammo(4));
        assert!(!uses_ammo(0));
    }
}
