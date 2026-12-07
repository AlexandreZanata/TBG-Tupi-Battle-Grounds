//! Top-left Dino Storm frontier crest components and SystemParam bundle (`ADR-0030`).

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use super::target_plate::{
    TargetHpFill, TargetHpText, TargetNameLabel, TargetPlate, TargetSubLabel,
};

pub(super) use super::crest_layout::{spawn_controls_drawer, spawn_crest};
pub(in crate::game) use super::crest_update::toggle_help;
pub(super) use super::crest_update::update_crest;

#[derive(Component)]
pub(super) struct UnitLabel;

#[derive(Component)]
pub(super) struct CompassLabel;

#[derive(Component)]
pub(super) struct HpFill;

#[derive(Component)]
pub(super) struct HpText;

#[derive(Component)]
pub(super) struct WeaponIcon;

#[derive(Component)]
pub(super) struct WeaponNameLabel;

#[derive(Component)]
pub(super) struct CooldownFill;

#[derive(Component)]
pub(super) struct TokensLabel;

#[derive(Component)]
pub(super) struct AlertBanner;

/// ECO06: the crest's place for the explorer's and the dinosaur's vitals, filled by `life`.
#[derive(Component)]
pub(in crate::game) struct VitalsSlot;

/// ADR-0062: the vitals column of the top-left unit card, where the dynamic stamina gauge mounts.
#[derive(Component)]
pub(in crate::game) struct CrestVitals;

#[derive(Component)]
pub(in crate::game) struct HelpToggleButton;

#[derive(Component)]
pub(in crate::game) struct ControlsDrawer;

#[derive(Component)]
pub(super) struct ControlsHelpText;

#[derive(SystemParam)]
#[allow(clippy::type_complexity)]
pub(in crate::game) struct CrestNodes<'w, 's> {
    pub(super) unit_label: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<UnitLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
            Without<ControlsHelpText>,
            Without<TargetSubLabel>,
        ),
    >,
    pub(super) compass_label: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<CompassLabel>,
            Without<UnitLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
            Without<ControlsHelpText>,
            Without<TargetSubLabel>,
        ),
    >,
    pub(super) hp_fill: Single<
        'w,
        's,
        (&'static mut Node, &'static mut BackgroundColor),
        (
            With<HpFill>,
            Without<CooldownFill>,
            Without<AlertBanner>,
            Without<TargetPlate>,
            Without<TargetHpFill>,
            Without<TargetSubLabel>,
        ),
    >,
    pub(super) hp_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<HpText>,
            Without<UnitLabel>,
            Without<CompassLabel>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
            Without<ControlsHelpText>,
            Without<TargetSubLabel>,
        ),
    >,
    pub(super) weapon_icon: Single<'w, 's, &'static mut ImageNode, With<WeaponIcon>>,
    pub(super) weapon_name: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<WeaponNameLabel>,
            Without<UnitLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
            Without<ControlsHelpText>,
            Without<TargetSubLabel>,
        ),
    >,
    pub(super) cd_fill: Single<
        'w,
        's,
        (&'static mut Node, &'static mut BackgroundColor),
        (
            With<CooldownFill>,
            Without<HpFill>,
            Without<AlertBanner>,
            Without<TargetPlate>,
            Without<TargetHpFill>,
            Without<TargetSubLabel>,
        ),
    >,
    pub(super) tokens_label: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<TokensLabel>,
            Without<UnitLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
            Without<ControlsHelpText>,
            Without<TargetSubLabel>,
        ),
    >,
    pub(super) help_text: Single<
        'w,
        's,
        &'static mut Text,
        (
            With<ControlsHelpText>,
            Without<UnitLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<AlertBanner>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
            Without<TargetSubLabel>,
        ),
    >,
    pub(super) alert: Single<
        'w,
        's,
        (&'static mut Text, &'static mut Node),
        (
            With<AlertBanner>,
            Without<UnitLabel>,
            Without<CompassLabel>,
            Without<HpText>,
            Without<WeaponNameLabel>,
            Without<TokensLabel>,
            Without<HpFill>,
            Without<CooldownFill>,
            Without<TargetPlate>,
            Without<TargetHpFill>,
            Without<TargetNameLabel>,
            Without<TargetHpText>,
            Without<ControlsHelpText>,
            Without<TargetSubLabel>,
        ),
    >,
}
