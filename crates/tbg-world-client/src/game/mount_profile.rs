//! Declarative mount-family profiles, weapon presentation profiles, and stable catalog (MOTION01, ADR-0030).
//!
//! Eliminates scattered magic offsets across `riders.rs`, `ik.rs`, `effects.rs`,
//! and UI drawers by centralizing per-family saddle, torso exclusion capsule,
//! knee pole hints, weapon VFX parameters, and 3D Blender portrait icon paths.

use bevy::prelude::*;

/// Playable dinosaur mount families supported by the mounted controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MountFamily {
    Raptor,
    Carnotaurus,
    Ankylosaurus,
    /// ADR-0049 starter lines: one model, saddle and seat per Evolution form.
    Parasaurolophus,
    Triceratops,
    /// Playable colossal boss mount lines: Tyrannosaurus Rex & Brontosaurus.
    Tyrannosaurus,
    Brontosaurus,
}

pub(super) const RAPTOR_ADULT_SADDLE: &str = "raptor_adult_saddle";
pub(super) const RAPTOR_ALPHA_SADDLE: &str = "raptor_alpha_saddle";

/// Declarative per-family physical/visual mount profile (MOTION01-04).
#[derive(Clone, Copy, Debug)]
pub(super) struct MountProfile {
    pub family: MountFamily,
    /// Published saddle asset ID fitted to this mount family.
    pub saddle_asset: &'static str,
    /// Rest height of `socket_rider` above ground at scale 1.0 (m).
    pub base_seat_m: f32,
    /// Per-mount vertical/longitudinal rider seat offset preserving zero carapace clipping.
    pub seat_offset: Vec3,
    /// Simplified torso exclusion capsule `(p0, p1, radius_m)` in saddle-local glTF space
    /// (+Y up, +Z forward, +X left) used by Two-Bone Leg IK to prevent knee/leg clipping.
    pub torso_capsule_a: Vec3,
    pub torso_capsule_b: Vec3,
    pub torso_capsule_radius: f32,
    /// The neck's capsule `(p0, p1, radius_m)` in the same saddle frame, measured on the family's
    /// bind pose (`neck_*` skin, radius between its 80th and 96th percentile): the rider's arms
    /// and weapon clear it as they clear the torso.
    pub neck_capsule_a: Vec3,
    pub neck_capsule_b: Vec3,
    pub neck_capsule_radius: f32,
    /// Outward/forward knee pole hint in mount-local space (X is mirrored by side sign).
    pub knee_pole_hint: Vec3,
    /// Stride-driven rider torso bob & lean scaling.
    pub bob_gain: f32,
    pub turn_lean_gain: f32,
}

impl MountProfile {
    pub const RAPTOR: Self = Self {
        family: MountFamily::Raptor,
        saddle_asset: "raptor_saddle",
        base_seat_m: 1.48,
        seat_offset: Vec3::new(0.0, 0.015, 0.0),
        torso_capsule_a: Vec3::new(0.0, -0.34, -0.22),
        torso_capsule_b: Vec3::new(0.0, -0.30, 0.24),
        torso_capsule_radius: 0.345,
        neck_capsule_a: Vec3::new(0.0, -0.19, 0.645),
        neck_capsule_b: Vec3::new(0.0, 0.32, 0.918),
        neck_capsule_radius: 0.15,
        knee_pole_hint: Vec3::new(0.84, 0.06, 0.56),
        bob_gain: 1.0,
        turn_lean_gain: 1.0,
    };

    pub const CARNOTAURUS: Self = Self {
        family: MountFamily::Carnotaurus,
        saddle_asset: "carnotaurus_saddle",
        base_seat_m: 1.78,
        seat_offset: Vec3::new(0.0, 0.035, 0.0),
        torso_capsule_a: Vec3::new(0.0, -0.38, -0.26),
        torso_capsule_b: Vec3::new(0.0, -0.34, 0.28),
        torso_capsule_radius: 0.405,
        neck_capsule_a: Vec3::new(0.0, -0.255, 0.753),
        neck_capsule_b: Vec3::new(0.0, 0.455, 0.991),
        neck_capsule_radius: 0.25,
        knee_pole_hint: Vec3::new(0.90, 0.06, 0.48),
        bob_gain: 1.15,
        turn_lean_gain: 0.88,
    };

    pub const ANKYLOSAURUS: Self = Self {
        family: MountFamily::Ankylosaurus,
        saddle_asset: "ankylosaurus_saddle",
        base_seat_m: 1.28,
        seat_offset: Vec3::new(0.0, 0.060, 0.0),
        torso_capsule_a: Vec3::new(0.0, -0.26, -0.24),
        torso_capsule_b: Vec3::new(0.0, -0.24, 0.24),
        torso_capsule_radius: 0.475,
        neck_capsule_a: Vec3::new(-0.2, -0.2, 0.8),
        neck_capsule_b: Vec3::new(0.2, -0.2, 0.8),
        neck_capsule_radius: 0.16,
        knee_pole_hint: Vec3::new(0.94, 0.10, 0.42),
        bob_gain: 0.72,
        turn_lean_gain: 0.62,
    };

    /// One profile per published form of an ADR-0049 line: each form is its own model, so its
    /// seat, saddle lift and capsules are measured on that model (`socket_rider` height, the
    /// barrel's widest point plus 6 cm, the neck skin's 88th-percentile radius), never scaled
    /// from another. Knee poles and gains are tuned by eye.
    const fn form(
        family: MountFamily,
        saddle_asset: &'static str,
        seat: (f32, f32),
        torso: (Vec3, Vec3, f32),
        neck: (Vec3, Vec3, f32),
        knee_pole_hint: Vec3,
        gains: (f32, f32),
    ) -> Self {
        Self {
            family,
            saddle_asset,
            base_seat_m: seat.0,
            seat_offset: Vec3::new(0.0, seat.1, 0.0),
            torso_capsule_a: torso.0,
            torso_capsule_b: torso.1,
            torso_capsule_radius: torso.2,
            neck_capsule_a: neck.0,
            neck_capsule_b: neck.1,
            neck_capsule_radius: neck.2,
            knee_pole_hint,
            bob_gain: gains.0,
            turn_lean_gain: gains.1,
        }
    }

    pub const PARASAUROLOPHUS_YOUNG: Self = Self::form(
        MountFamily::Parasaurolophus,
        "parasaurolophus_saddle",
        (1.352, 0.025),
        (
            Vec3::new(0.0, -0.312, -0.24),
            Vec3::new(0.0, -0.357, 0.26),
            0.367,
        ),
        (
            Vec3::new(0.0, -0.355, 0.585),
            Vec3::new(0.0, -0.152, 1.059),
            0.171,
        ),
        Vec3::new(0.86, 0.06, 0.52),
        (0.95, 0.9),
    );
    pub const PARASAUROLOPHUS_ADULT: Self = Self::form(
        MountFamily::Parasaurolophus,
        "parasaurolophus_adult_saddle",
        (1.508, 0.03),
        (
            Vec3::new(0.0, -0.371, -0.24),
            Vec3::new(0.0, -0.415, 0.26),
            0.428,
        ),
        (
            Vec3::new(0.0, -0.377, 0.669),
            Vec3::new(0.0, -0.155, 1.207),
            0.213,
        ),
        Vec3::new(0.88, 0.06, 0.5),
        (0.92, 0.86),
    );
    pub const PARASAUROLOPHUS_ALPHA: Self = Self::form(
        MountFamily::Parasaurolophus,
        "parasaurolophus_alpha_saddle",
        (1.696, 0.035),
        (
            Vec3::new(0.0, -0.416, -0.24),
            Vec3::new(0.0, -0.461, 0.26),
            0.48,
        ),
        (
            Vec3::new(0.0, -0.405, 0.75),
            Vec3::new(0.0, -0.156, 1.379),
            0.254,
        ),
        Vec3::new(0.9, 0.07, 0.46),
        (0.88, 0.8),
    );
    pub const TRICERATOPS_YOUNG: Self = Self::form(
        MountFamily::Triceratops,
        "triceratops_saddle",
        (1.438, 0.04),
        (
            Vec3::new(0.0, -0.38, -0.24),
            Vec3::new(0.0, -0.416, 0.26),
            0.456,
        ),
        (
            Vec3::new(0.0, -0.196, 0.598),
            Vec3::new(0.0, -0.097, 0.997),
            0.305,
        ),
        Vec3::new(0.92, 0.08, 0.45),
        (0.8, 0.7),
    );
    pub const TRICERATOPS_ADULT: Self = Self::form(
        MountFamily::Triceratops,
        "triceratops_adult_saddle",
        (1.587, 0.045),
        (
            Vec3::new(0.0, -0.474, -0.24),
            Vec3::new(0.0, -0.5, 0.26),
            0.538,
        ),
        (
            Vec3::new(0.0, -0.224, 0.69),
            Vec3::new(0.0, -0.118, 1.142),
            0.362,
        ),
        Vec3::new(0.94, 0.1, 0.42),
        (0.76, 0.66),
    );
    pub const TRICERATOPS_ALPHA: Self = Self::form(
        MountFamily::Triceratops,
        "triceratops_alpha_saddle",
        (1.751, 0.05),
        (
            Vec3::new(0.0, -0.552, -0.24),
            Vec3::new(0.0, -0.571, 0.26),
            0.616,
        ),
        (
            Vec3::new(0.0, -0.247, 0.768),
            Vec3::new(0.0, -0.14, 1.272),
            0.445,
        ),
        Vec3::new(0.95, 0.11, 0.38),
        (0.72, 0.62),
    );

    pub const TYRANNOSAURUS: Self = Self::form(
        MountFamily::Tyrannosaurus,
        "tyrannosaurus_saddle",
        (2.401, 0.040),
        (
            Vec3::new(0.0, -0.48, -0.32),
            Vec3::new(0.0, -0.46, 0.34),
            0.475,
        ),
        (
            Vec3::new(0.0, -0.24, 0.92),
            Vec3::new(0.0, 0.22, 1.56),
            0.31,
        ),
        Vec3::new(0.92, 0.08, 0.45),
        (1.05, 0.80),
    );

    pub const BRONTOSAURUS: Self = Self::form(
        MountFamily::Brontosaurus,
        "brontosaurus_saddle",
        (2.321, 0.055),
        (
            Vec3::new(0.0, -0.66, -0.42),
            Vec3::new(0.0, -0.66, 0.42),
            0.655,
        ),
        (
            Vec3::new(0.0, -0.18, 0.90),
            Vec3::new(0.0, 1.15, 2.55),
            0.29,
        ),
        Vec3::new(0.95, 0.12, 0.38),
        (0.68, 0.56),
    );

    /// Every family and published form, for saddle preloading and audits.
    pub const ALL: [Self; 11] = [
        Self::RAPTOR,
        Self::CARNOTAURUS,
        Self::ANKYLOSAURUS,
        Self::PARASAUROLOPHUS_YOUNG,
        Self::PARASAUROLOPHUS_ADULT,
        Self::PARASAUROLOPHUS_ALPHA,
        Self::TRICERATOPS_YOUNG,
        Self::TRICERATOPS_ADULT,
        Self::TRICERATOPS_ALPHA,
        Self::TYRANNOSAURUS,
        Self::BRONTOSAURUS,
    ];

    pub fn for_asset_id(asset_id: &str) -> Self {
        // Each ADR-0049 form is its own asset (`<line>_young|_adult|_alpha`).
        let form = |young, adult, alpha| {
            if asset_id.ends_with("_alpha") {
                alpha
            } else if asset_id.ends_with("_adult") {
                adult
            } else {
                young
            }
        };
        if asset_id.starts_with("carnotaurus") {
            Self::CARNOTAURUS
        } else if asset_id.starts_with("ankylosaurus") {
            Self::ANKYLOSAURUS
        } else if asset_id.starts_with("parasaurolophus") {
            form(
                Self::PARASAUROLOPHUS_YOUNG,
                Self::PARASAUROLOPHUS_ADULT,
                Self::PARASAUROLOPHUS_ALPHA,
            )
        } else if asset_id.starts_with("triceratops") {
            form(
                Self::TRICERATOPS_YOUNG,
                Self::TRICERATOPS_ADULT,
                Self::TRICERATOPS_ALPHA,
            )
        } else if asset_id.starts_with("tyrannosaurus") {
            Self::TYRANNOSAURUS
        } else if asset_id.starts_with("brontosaurus")
            || asset_id.starts_with("ancestral_brontosaurus")
        {
            Self::BRONTOSAURUS
        } else {
            Self::RAPTOR
        }
    }

    pub fn fitted_saddle(self, scale: f32) -> &'static str {
        // Evolution scales the 40 cm body to 46 cm or 52 cm. The human remains
        // full-size, so the larger animals use progressively shorter leathers.
        match self.family {
            MountFamily::Raptor if scale >= 1.225 => RAPTOR_ALPHA_SADDLE,
            MountFamily::Raptor if scale >= 1.075 => RAPTOR_ADULT_SADDLE,
            _ => self.saddle_asset,
        }
    }

    /// Carapace/torso exclusion capsule for upper-body arms and held weapons in saddle space.
    /// Ankylosaurus has a wide, flat carapace (top at +0.035 m) whose wide leg-IK cylinder
    /// would otherwise protrude 20 cm above the back into the saddle seat and horn.
    pub fn upper_torso_capsule(self) -> (Vec3, Vec3, f32) {
        match self.family {
            MountFamily::Ankylosaurus => (
                Vec3::new(0.0, -0.38, -0.24),
                Vec3::new(0.0, -0.36, 0.24),
                0.405,
            ),
            _ => (
                self.torso_capsule_a,
                self.torso_capsule_b,
                self.torso_capsule_radius,
            ),
        }
    }
}

/// Visual & feel profile for each ranged weapon in the Hunter's Bag (ADR-0030, MOTION07).
#[derive(Clone, Copy, Debug)]
pub(super) struct WeaponVisualProfile {
    pub id: u8,
    pub key: &'static str,
    pub asset_id: &'static str,
    #[allow(dead_code)]
    pub display_name: &'static str,
    pub icon_path: &'static str,
    pub profile_path: &'static str,
    pub pellets: u8,
    pub spread_rad: f32,
    pub projectile_speed_mps: f32,
    pub muzzle_flash: bool,
    pub smoke_puff: bool,
    pub recoil_kick: f32,
    pub projectile_color: Color,
    pub projectile_emissive: LinearRgba,
    pub projectile_size: Vec3,
}

const BESTA_TUPI: WeaponVisualProfile = WeaponVisualProfile {
    id: 0,
    key: "besta-tupi",
    asset_id: "besta_tupi",
    display_name: "Besta Tupi",
    icon_path: "ui/icons/besta_tupi.png",
    profile_path: "ui/weapon_profiles/besta_tupi.png",
    pellets: 1,
    spread_rad: 0.0,
    projectile_speed_mps: 28.0,
    muzzle_flash: false,
    smoke_puff: false,
    recoil_kick: 0.72,
    projectile_color: Color::srgb(0.92, 0.78, 0.48),
    projectile_emissive: LinearRgba::rgb(0.85, 0.58, 0.22),
    projectile_size: Vec3::new(0.026, 0.026, 0.50),
};

const BACAMARTE_SILEX: WeaponVisualProfile = WeaponVisualProfile {
    id: 1,
    key: "bacamarte-silex",
    asset_id: "bacamarte_silex",
    display_name: "Bacamarte de Silex",
    icon_path: "ui/icons/bacamarte_silex.png",
    profile_path: "ui/weapon_profiles/bacamarte_silex.png",
    pellets: 4,
    spread_rad: 0.085,
    projectile_speed_mps: 34.0,
    muzzle_flash: true,
    smoke_puff: true,
    recoil_kick: 1.35,
    projectile_color: Color::srgb(1.0, 0.84, 0.44),
    projectile_emissive: LinearRgba::rgb(2.2, 1.1, 0.25),
    projectile_size: Vec3::new(0.030, 0.030, 0.22),
};

pub(super) const WEAPONS: &[WeaponVisualProfile; 9] = &[
    BESTA_TUPI,
    BACAMARTE_SILEX,
    WeaponVisualProfile {
        id: 2,
        key: "carabina-explorador",
        asset_id: "carabina_explorador",
        display_name: "Carabina de Explorador",
        icon_path: "ui/icons/carabina_explorador.png",
        profile_path: "ui/weapon_profiles/carabina_explorador.png",
        pellets: 1,
        spread_rad: 0.0,
        projectile_speed_mps: 44.0,
        muzzle_flash: true,
        smoke_puff: true,
        recoil_kick: 1.0,
        projectile_color: Color::srgb(1.0, 0.94, 0.68),
        projectile_emissive: LinearRgba::rgb(2.6, 1.8, 0.45),
        projectile_size: Vec3::new(0.020, 0.020, 0.62),
    },
    WeaponVisualProfile {
        id: 3,
        key: "pistola-silex-dupla",
        asset_id: "pistola_silex_dupla",
        display_name: "Twin-Barrel Flintlock",
        icon_path: "ui/icons/pistola_silex_dupla.png",
        profile_path: "ui/weapon_profiles/pistola_silex_dupla.png",
        pellets: 2,
        spread_rad: 0.011,
        projectile_speed_mps: 48.0,
        muzzle_flash: true,
        smoke_puff: true,
        recoil_kick: 0.59,
        projectile_color: Color::srgb(1.0, 0.71, 0.38),
        projectile_emissive: LinearRgba::rgb(2.2, 0.9, 0.22),
        projectile_size: Vec3::new(0.012, 0.012, 0.24),
    },
    WeaponVisualProfile {
        id: 4,
        key: "arco-longo-ipe",
        asset_id: "arco_longo_ipe",
        display_name: "Ipê Warbow",
        icon_path: "ui/icons/arco_longo_ipe.png",
        profile_path: "ui/weapon_profiles/arco_longo_ipe.png",
        pellets: 1,
        spread_rad: 0.0,
        projectile_speed_mps: 35.0,
        muzzle_flash: false,
        smoke_puff: false,
        recoil_kick: 0.28,
        projectile_color: Color::srgb(0.58, 0.82, 0.75),
        projectile_emissive: LinearRgba::rgb(0.16, 0.3, 0.21),
        projectile_size: Vec3::new(0.013, 0.013, 0.47),
    },
    WeaponVisualProfile {
        id: 5,
        key: "mosquete-cacador-alfa",
        asset_id: "mosquete_cacador_alfa",
        display_name: "Alpha Hunter Musket",
        icon_path: "ui/icons/mosquete_cacador_alfa.png",
        profile_path: "ui/weapon_profiles/mosquete_cacador_alfa.png",
        pellets: 1,
        spread_rad: 0.0,
        projectile_speed_mps: 91.0,
        muzzle_flash: true,
        smoke_puff: true,
        recoil_kick: 1.72,
        projectile_color: Color::srgb(1.0, 0.86, 0.54),
        projectile_emissive: LinearRgba::rgb(4.0, 2.8, 1.1),
        projectile_size: Vec3::new(0.018, 0.018, 0.92),
    },
    // ADR-0035 starter bow, with its own articulated model since ART-015.
    WeaponVisualProfile {
        id: 6,
        key: "arco-explorador",
        asset_id: "arco_explorador",
        display_name: "Explorer's Bow",
        icon_path: "ui/icons/arco_explorador.png",
        profile_path: "ui/weapon_profiles/arco_explorador.png",
        pellets: 1,
        spread_rad: 0.0,
        projectile_speed_mps: 30.0,
        muzzle_flash: false,
        smoke_puff: false,
        recoil_kick: 0.22,
        projectile_color: Color::srgb(0.62, 0.78, 0.6),
        projectile_emissive: LinearRgba::rgb(0.14, 0.24, 0.16),
        projectile_size: Vec3::new(0.012, 0.012, 0.42),
    },
    // ADR-0049 apprentice weapons: recoloured models, the originals' projectiles.
    WeaponVisualProfile {
        id: 7,
        key: "besta-aprendiz",
        asset_id: "besta_aprendiz",
        display_name: "Apprentice Crossbow",
        icon_path: "ui/icons/besta_aprendiz.png",
        profile_path: "ui/weapon_profiles/besta_aprendiz.png",
        ..BESTA_TUPI
    },
    WeaponVisualProfile {
        id: 8,
        key: "bacamarte-aprendiz",
        asset_id: "bacamarte_aprendiz",
        display_name: "Apprentice Blunderbuss",
        icon_path: "ui/icons/bacamarte_aprendiz.png",
        profile_path: "ui/weapon_profiles/bacamarte_aprendiz.png",
        ..BACAMARTE_SILEX
    },
];

/// Resolve the launcher's young mount through the same registry binding as the world.
pub(crate) fn starter_steed<'a>(
    registry: &'a crate::assets::Registry,
    mount_key: &str,
) -> Option<(&'a crate::assets::AssetId, &'static str, Vec3)> {
    let model = registry.presenting("mount", mount_key)?;
    let profile = MountProfile::for_asset_id(model.as_str());
    // The starter models spawn at 1.0 in the world. Later forms are granted in play.
    Some((model, profile.fitted_saddle(1.0), profile.seat_offset))
}

/// A weapon's model and the hand socket that carries it, by catalog key.
pub(crate) fn held_weapon(weapon_key: &str) -> Option<(&'static str, &'static str)> {
    let weapon = WEAPONS.iter().find(|weapon| weapon.key == weapon_key)?;
    let carry = super::presentation::profile::for_weapon(weapon.id);
    Some((weapon.asset_id, carry.primary_socket()))
}

pub(super) fn weapon_profile(weapon_id: u8) -> &'static WeaponVisualProfile {
    WEAPONS
        .iter()
        .find(|w| w.id == weapon_id)
        .unwrap_or(&WEAPONS[0])
}

/// Hunter's Bag tier definitions rendered in the bottom-left HUD & drawer.
#[derive(Clone, Copy, Debug)]
pub(super) struct HunterBagDef {
    pub id: u8,
    #[allow(dead_code)]
    pub display_name: &'static str,
    pub capacity: usize,
    pub icon_path: &'static str,
    #[allow(dead_code)]
    pub description: &'static str,
}

pub(super) const HUNTER_BAGS: &[HunterBagDef] = &[
    HunterBagDef {
        id: 0,
        display_name: "Bolsa de Cacador",
        capacity: 6,
        icon_path: "ui/icons/bag_hunter_satchel.png",
        description: "Alforge de couro rustico com fivelas de latao (6 espacos)",
    },
    HunterBagDef {
        id: 1,
        display_name: "Mochila de Explorador",
        capacity: 12,
        icon_path: "ui/icons/bag_explorer_pack.png",
        description: "Mochila reforcada de lona e couro com manta Tupi (12 espacos)",
    },
];

/// Unlocked playable mounts available at Casa da Montaria (ADR-0030).
#[derive(Clone, Copy, Debug)]
pub(super) struct StableMountCard {
    pub catalog_key: &'static str,
    #[allow(dead_code)]
    pub display_name: &'static str,
    #[allow(dead_code)]
    pub role: &'static str,
    pub icon_path: &'static str,
    #[allow(dead_code)]
    pub hp_label: &'static str,
}

pub(super) const STABLE_MOUNTS: &[StableMountCard] = &[
    StableMountCard {
        catalog_key: "starter-mount",
        display_name: "Raptor da Floresta",
        role: "Agil | Evolucao",
        icon_path: "ui/icons/raptor_forest.png",
        hp_label: "100-160 HP",
    },
    StableMountCard {
        catalog_key: "carnotaurus-forest",
        display_name: "Carnotauro Verde",
        role: "Lutador Pesado",
        icon_path: "ui/icons/carnotaurus_forest.png",
        hp_label: "145 HP",
    },
    StableMountCard {
        catalog_key: "carnotaurus-crimson",
        display_name: "Carnotauro Carmesim",
        role: "Lutador Pesado",
        icon_path: "ui/icons/carnotaurus_crimson.png",
        hp_label: "145 HP",
    },
    StableMountCard {
        catalog_key: "carnotaurus-obsidian",
        display_name: "Carnotauro Obsidiana",
        role: "Lutador Pesado",
        icon_path: "ui/icons/carnotaurus_obsidian.png",
        hp_label: "145 HP",
    },
    StableMountCard {
        catalog_key: "ankylosaurus-moss",
        display_name: "Anquilossauro Musgo",
        role: "Tanque Blindado",
        icon_path: "ui/icons/ankylosaurus_moss.png",
        hp_label: "185 HP",
    },
    StableMountCard {
        catalog_key: "ankylosaurus-iron",
        display_name: "Anquilossauro Ferro",
        role: "Tanque Blindado",
        icon_path: "ui/icons/ankylosaurus_iron.png",
        hp_label: "185 HP",
    },
    StableMountCard {
        catalog_key: "ankylosaurus-ember",
        display_name: "Anquilossauro Brasa",
        role: "Tanque Blindado",
        icon_path: "ui/icons/ankylosaurus_ember.png",
        hp_label: "185 HP",
    },
    StableMountCard {
        catalog_key: "parasaurolophus",
        display_name: "Parasaurolophus",
        role: "Explorador | Evolucao",
        icon_path: "ui/icons/parasaurolophus_young.png",
        hp_label: "108-173 HP",
    },
    StableMountCard {
        catalog_key: "triceratops",
        display_name: "Triceratops",
        role: "Guardiao | Evolucao",
        icon_path: "ui/icons/triceratops_young.png",
        hp_label: "115-184 HP",
    },
    StableMountCard {
        catalog_key: "tyrannosaurus-mount",
        display_name: "Tiranossauro Rex",
        role: "Predador Apice",
        icon_path: "ui/icons/tyrannosaurus_mount.png",
        hp_label: "220 HP",
    },
    StableMountCard {
        catalog_key: "brontosaurus-mount",
        display_name: "Brontossauro",
        role: "Colosso Titanico",
        icon_path: "ui/icons/brontosaurus_mount.png",
        hp_label: "280 HP",
    },
    StableMountCard {
        catalog_key: "tyrannosaurus-forest",
        display_name: "T. Rex da Floresta",
        role: "Predador Apice",
        icon_path: "ui/icons/tyrannosaurus_forest.png",
        hp_label: "220 HP",
    },
    StableMountCard {
        catalog_key: "tyrannosaurus-russet",
        display_name: "T. Rex Ruivo",
        role: "Predador Apice",
        icon_path: "ui/icons/tyrannosaurus_russet.png",
        hp_label: "220 HP",
    },
    StableMountCard {
        catalog_key: "tyrannosaurus-obsidian",
        display_name: "T. Rex Obsidiana",
        role: "Predador Apice",
        icon_path: "ui/icons/tyrannosaurus_obsidian.png",
        hp_label: "220 HP",
    },
    StableMountCard {
        catalog_key: "brontosaurus-fern",
        display_name: "Brontossauro Samambaia",
        role: "Colosso Titanico",
        icon_path: "ui/icons/brontosaurus_fern.png",
        hp_label: "280 HP",
    },
    StableMountCard {
        catalog_key: "brontosaurus-clay",
        display_name: "Brontossauro Argila",
        role: "Colosso Titanico",
        icon_path: "ui/icons/brontosaurus_clay.png",
        hp_label: "280 HP",
    },
    StableMountCard {
        catalog_key: "brontosaurus-stoneback",
        display_name: "Brontossauro Dorso de Pedra",
        role: "Colosso Titanico",
        icon_path: "ui/icons/brontosaurus_stoneback.png",
        hp_label: "280 HP",
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn mount_profiles_cover_the_playable_families_and_icons_exist() {
        assert_eq!(
            MountProfile::for_asset_id("raptor_juvenile").family,
            MountFamily::Raptor
        );
        assert_eq!(
            MountProfile::for_asset_id("carnotaurus_crimson").family,
            MountFamily::Carnotaurus
        );
        assert_eq!(
            MountProfile::for_asset_id("ankylosaurus_ember").family,
            MountFamily::Ankylosaurus
        );
        // ADR-0049: each form of a starter line has its own fitted saddle.
        for (asset, family, saddle) in [
            (
                "parasaurolophus_young",
                MountFamily::Parasaurolophus,
                "parasaurolophus_saddle",
            ),
            (
                "parasaurolophus_alpha",
                MountFamily::Parasaurolophus,
                "parasaurolophus_alpha_saddle",
            ),
            (
                "triceratops_adult",
                MountFamily::Triceratops,
                "triceratops_adult_saddle",
            ),
        ] {
            let profile = MountProfile::for_asset_id(asset);
            assert_eq!(
                (profile.family, profile.fitted_saddle(1.0)),
                (family, saddle)
            );
        }
        assert_eq!(HUNTER_BAGS.len(), 2);
        assert_eq!(
            WEAPONS.len(),
            9,
            "six arsenal weapons and three starter weapons"
        );
        assert_eq!(
            MountProfile::for_asset_id("tyrannosaurus_mount").family,
            MountFamily::Tyrannosaurus
        );
        assert_eq!(
            MountProfile::for_asset_id("brontosaurus_mount").family,
            MountFamily::Brontosaurus
        );
        for coat in tbg_world_core::content::RANCH_TITAN_COATS {
            assert!(STABLE_MOUNTS.iter().any(|card| card.catalog_key == coat));
        }

        let assets_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        for bag in HUNTER_BAGS {
            assert!(!bag.description.is_empty());
            assert!(
                assets_root.join(bag.icon_path).is_file(),
                "missing bag icon {}",
                bag.icon_path
            );
        }
        for w in WEAPONS {
            assert!(
                assets_root.join(w.icon_path).is_file(),
                "missing weapon icon {}",
                w.icon_path
            );
            assert!(!w.key.is_empty());
        }
        for m in STABLE_MOUNTS {
            assert!(
                assets_root.join(m.icon_path).is_file(),
                "missing mount icon {}",
                m.icon_path
            );
        }
    }
}
