//! Resolve exact-form style choices and swap socket gear after its assets are ready.

use bevy::prelude::*;
use tbg_world_core::content::{
    DefinitionKind, MountAttachmentMode, MountCustomizationCatalog, MountSkinTarget, MountSlot,
};
use tbg_world_protocol::MountStyle;

use crate::assets::{
    AssetCatalog, AssetId, AssetInstance, AssetType, AttachedTo, InstanceState, InstanceSurfaces,
    Registry, ResolvedSockets, StagedAttachment, SurfaceStyle, spawn_asset,
};
use crate::game::{GameCatalog, mount_profile::MountProfile};

const SADDLE_SOCKETS: [&str; 4] = ["seat", "saddle_horn", "stirrup_left", "stirrup_right"];

/// The same presentation input drives authoritative avatars and local-only stable previews.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::game) struct MountStyleTarget {
    pub content_ref: u16,
    pub style: MountStyle,
}

#[derive(Clone, PartialEq, Eq)]
struct Look {
    asset: AssetId,
    socket: String,
    finish: Option<SurfaceStyle>,
    seat_adjustment_mm: [i16; 3],
}

struct Worn {
    entity: Entity,
    look: Look,
}

#[derive(Default)]
struct Slot {
    wanted: Option<Look>,
    fallback: Option<Look>,
    failed: bool,
    worn: Option<Worn>,
    staged: Option<Worn>,
}

#[derive(Component, Default)]
pub(in crate::game) struct MountTack {
    resolved: Option<MountStyleTarget>,
    slots: [Slot; 6],
}

impl MountTack {
    pub(super) fn saddle(&self) -> Option<Entity> {
        self.slots[0].worn.as_ref().map(|worn| worn.entity)
    }

    pub(super) fn seat_adjustment(&self) -> Vec3 {
        self.slots[0].worn.as_ref().map_or(Vec3::ZERO, |worn| {
            let [x, y, z] = worn.look.seat_adjustment_mm.map(f32::from);
            Vec3::new(x, y, z) * 0.001
        })
    }
}

type Readiness<'w, 's> = Query<
    'w,
    's,
    (
        &'static AssetInstance,
        Option<&'static ResolvedSockets>,
        Option<&'static InstanceSurfaces>,
        Option<&'static ChildOf>,
    ),
>;

pub(in crate::game) fn customize(
    mut commands: Commands,
    assets: Res<AssetCatalog>,
    game: Res<GameCatalog>,
    mut mounts: Query<(
        Entity,
        &AssetInstance,
        &MountStyleTarget,
        Option<&ResolvedSockets>,
        Option<&mut MountTack>,
    )>,
    readiness: Readiness,
) {
    let Some(registry) = assets.registry() else {
        return;
    };
    for (entity, base, target, sockets, tack) in &mut mounts {
        let Some(form) = game
            .0
            .definition_id(target.content_ref)
            .filter(|id| id.kind == DefinitionKind::Mount)
        else {
            continue;
        };
        let custom = game.0.mount().customization();
        let mut initial = MountTack::default();
        let mut existing = tack;
        let tack = existing.as_deref_mut().unwrap_or(&mut initial);
        if tack.resolved != Some(*target) {
            let fit = Fit {
                registry,
                custom,
                owner: &base.id,
                form: form.key,
            };
            let default_asset =
                MountProfile::for_asset_id(base.id.as_str()).fitted_saddle(form.key);
            configure(&mut commands, entity, tack, fit, *target, default_asset);
        }
        for (index, slot) in tack.slots.iter_mut().enumerate() {
            slot.advance(&mut commands, entity, sockets, &readiness, index == 0);
        }
        if existing.is_none() {
            commands.entity(entity).insert(initial);
        }
    }
}

struct Fit<'a> {
    registry: &'a Registry,
    custom: &'a MountCustomizationCatalog,
    owner: &'a AssetId,
    form: &'a str,
}

fn configure(
    commands: &mut Commands,
    avatar: Entity,
    tack: &mut MountTack,
    fit: Fit<'_>,
    target: MountStyleTarget,
    default_asset: &str,
) {
    let style = target.style;
    set_finish(
        commands,
        avatar,
        fit.skin(style.skin, MountSkinTarget::Body),
    );
    let builtin = fit.look(default_asset, "saddle", None, [0; 3], true);
    let mut saddle = fit
        .equipment(style.saddle, MountSlot::Saddle)
        .or_else(|| builtin.clone());
    if let (Some(saddle), Some(skin)) = (
        &mut saddle,
        fit.skin(style.saddle_skin, MountSkinTarget::Saddle),
    ) {
        saddle.finish = Some(skin);
    }
    tack.slots[0].select(saddle, builtin);
    for (index, ordinal) in style.gear.into_iter().enumerate() {
        tack.slots[index + 1].select(fit.equipment(ordinal, MountSlot::ALL[index + 1]), None);
    }
    tack.resolved = Some(target);
}

impl Fit<'_> {
    fn skin(&self, ordinal: u16, target: MountSkinTarget) -> Option<SurfaceStyle> {
        let skin = self.custom.skin(ordinal)?;
        if skin.target != target || !self.custom.skin_fits(skin, self.form) {
            return None;
        }
        let donor = skin
            .material_sources
            .get(self.form)
            .and_then(|id| AssetId::parse(id))
            .filter(|donor| match target {
                MountSkinTarget::Body => self
                    .registry
                    .get(self.owner)
                    .zip(self.registry.get(donor))
                    .is_some_and(|(owner, source)| {
                        source.asset_type == AssetType::Creature
                            && owner.rig.is_some()
                            && owner.rig == source.rig
                    }),
                MountSkinTarget::Saddle => self
                    .registry
                    .check_attachment(self.owner, "saddle", donor)
                    .is_ok(),
            });
        (skin.tint_rgb.is_some() || donor.is_some()).then_some(SurfaceStyle {
            tint_rgb: skin.tint_rgb,
            donor,
        })
    }

    fn equipment(&self, ordinal: u16, slot: MountSlot) -> Option<Look> {
        let item = self.custom.equipment(ordinal)?;
        if item.slot != slot
            || !self.custom.fits(item, self.form)
            || !matches!(
                item.attachment.mode,
                MountAttachmentMode::RigidSocket | MountAttachmentMode::Cosmetic
            )
        {
            return None;
        }
        self.look(
            item.visuals.get(self.form)?,
            item.attachment.socket.as_deref()?,
            item.tint_rgb.map(|tint_rgb| SurfaceStyle {
                tint_rgb: Some(tint_rgb),
                donor: None,
            }),
            item.seat_adjustments_mm
                .get(self.form)
                .copied()
                .unwrap_or_default(),
            slot == MountSlot::Saddle,
        )
    }

    fn look(
        &self,
        asset: &str,
        socket: &str,
        finish: Option<SurfaceStyle>,
        seat_adjustment_mm: [i16; 3],
        saddle: bool,
    ) -> Option<Look> {
        let asset = AssetId::parse(asset)?;
        self.registry
            .check_attachment(self.owner, socket, &asset)
            .ok()?;
        let entry = self.registry.get(&asset)?;
        if saddle
            && !SADDLE_SOCKETS
                .iter()
                .all(|key| entry.sockets.contains_key(*key))
        {
            return None;
        }
        Some(Look {
            asset,
            socket: socket.to_owned(),
            finish,
            seat_adjustment_mm,
        })
    }
}

impl Slot {
    fn select(&mut self, wanted: Option<Look>, fallback: Option<Look>) {
        if self.wanted != wanted || self.fallback != fallback {
            self.wanted = wanted;
            self.fallback = fallback;
            self.failed = false;
        }
    }

    fn advance(
        &mut self,
        commands: &mut Commands,
        owner: Entity,
        owner_sockets: Option<&ResolvedSockets>,
        assets: &Readiness,
        saddle: bool,
    ) {
        let desired = if self.failed {
            self.fallback.as_ref()
        } else {
            self.wanted.as_ref()
        };
        if self
            .staged
            .as_ref()
            .is_some_and(|pending| Some(&pending.look) != desired)
            && let Some(pending) = self.staged.take()
        {
            commands.entity(pending.entity).despawn();
        }
        let Some(desired) = desired else {
            if !self.failed {
                self.remove_worn(commands);
            }
            return;
        };
        if let Some(current) = &mut self.worn
            && current.look.asset == desired.asset
            && current.look.socket == desired.socket
        {
            if &current.look != desired {
                set_finish(commands, current.entity, desired.finish.clone());
                current.look = desired.clone();
            }
            return;
        }
        let Some(pending) = self.staged.as_ref() else {
            self.staged = Some(stage(commands, owner, desired.clone()));
            return;
        };
        match ready(pending, owner_sockets, assets, saddle) {
            Prepare::Pending => {}
            Prepare::Unavailable => {
                commands.entity(pending.entity).despawn();
                self.staged = None;
                if self.failed || self.fallback.as_ref() == self.wanted.as_ref() {
                    self.fallback = None;
                }
                self.failed = true;
            }
            Prepare::Ready => self.promote(commands),
        }
    }

    fn promote(&mut self, commands: &mut Commands) {
        let Some(pending) = self.staged.take() else {
            return;
        };
        self.remove_worn(commands);
        commands
            .entity(pending.entity)
            .remove::<StagedAttachment>()
            .insert(Visibility::Inherited);
        self.worn = Some(pending);
    }

    fn remove_worn(&mut self, commands: &mut Commands) {
        if let Some(worn) = self.worn.take() {
            commands.entity(worn.entity).despawn();
        }
    }
}

fn stage(commands: &mut Commands, owner: Entity, look: Look) -> Worn {
    let entity = spawn_asset(commands, look.asset.clone(), Transform::IDENTITY);
    commands.entity(entity).insert((
        AttachedTo {
            owner,
            socket: look.socket.clone(),
        },
        ChildOf(owner),
        StagedAttachment,
        Visibility::Hidden,
    ));
    set_finish(commands, entity, look.finish.clone());
    Worn { entity, look }
}

fn set_finish(commands: &mut Commands, entity: Entity, finish: Option<SurfaceStyle>) {
    let mut commands = commands.entity(entity);
    if let Some(finish) = finish {
        commands.insert(finish);
    } else {
        commands.remove::<SurfaceStyle>();
    }
}

enum Prepare {
    Pending,
    Ready,
    Unavailable,
}

fn ready(
    item: &Worn,
    owner: Option<&ResolvedSockets>,
    assets: &Readiness,
    saddle: bool,
) -> Prepare {
    let Ok((instance, sockets, surfaces, parent)) = assets.get(item.entity) else {
        return Prepare::Pending;
    };
    match instance.state {
        InstanceState::Fallback(_) => Prepare::Unavailable,
        InstanceState::Loading | InstanceState::Spawning => Prepare::Pending,
        InstanceState::Ready => {
            if saddle
                && !sockets.is_some_and(|sockets| {
                    SADDLE_SOCKETS
                        .iter()
                        .all(|key| sockets.entities.contains_key(*key))
                })
            {
                return Prepare::Unavailable;
            }
            let bound = owner.and_then(|sockets| sockets.entities.get(&item.look.socket).copied());
            if bound.is_none()
                || bound != parent.map(ChildOf::parent)
                || (item.look.finish.is_some()
                    && !surfaces.is_some_and(|s| s.displays(item.look.finish.as_ref())))
            {
                return Prepare::Pending;
            }
            Prepare::Ready
        }
    }
}
