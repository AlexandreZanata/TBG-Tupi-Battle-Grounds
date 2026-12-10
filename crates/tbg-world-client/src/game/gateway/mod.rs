//! Data-selected gateway scenery and client feedback tied to the existing authoritative passage.

mod catalog;
mod energy;
mod lettering;
pub(in crate::game) mod preference;
mod road;
mod sign;

use super::{
    ClientStatus, GameFrame,
    settings::SettingsState,
    world_dressing,
    world_layout::{self, Layout},
};
use crate::{
    assets::AssetId,
    scenery::statics::{Placement, PropPresentation},
};
use bevy::prelude::*;
use tbg_world_core::{
    RegionId,
    content::{Catalog, PassageDefinition},
};
use tbg_world_protocol::TransferPhase;

pub(in crate::game) use catalog::{Chosen, biome, style};
pub(in crate::game) use road::dress_road;

pub(super) struct GatewayPlugin;
impl Plugin for GatewayPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<energy::Energy>::default())
            .add_systems(Startup, (energy::prepare, lettering::prepare, sign::setup))
            .add_systems(
                Update,
                (initialize, update, lettering::localize)
                    .chain()
                    .after(world_dressing::update),
            )
            .add_systems(Update, preference::update)
            .add_systems(
                PostUpdate,
                sign::project.after(bevy::transform::TransformSystems::Propagate),
            );
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum State {
    Active,
    Approaching,
    Inactive,
    InTransit,
}

#[derive(Component)]
struct Gateway {
    look: &'static str,
    /// The energy veil's centre in the gateway's own frame.
    veil_at: Vec3,
    destination: RegionId,
    area: Rect,
    sign_world: Vec3,
    notice: u64,
    rejected: bool,
    state: State,
}

pub(in crate::game) fn dress_portal_model(
    layout: &mut Layout,
    chosen: Chosen,
    passage: &PassageDefinition,
) {
    let Some(id) = AssetId::parse(&chosen.look.asset) else {
        return;
    };
    let area = world_layout::rect(passage.trigger());
    let transform = chosen.style.placement(area, layout);
    layout.placements.push(Placement {
        id,
        transform,
        presentation: PropPresentation {
            shadows: true,
            visible_until: None,
        },
    });
}

pub(in crate::game) fn dress_portal_effect(
    commands: &mut Commands,
    layout: &Layout,
    root: Entity,
    chosen: Chosen,
    passage: &PassageDefinition,
    catalog: &Catalog,
) {
    let Some(destination) = catalog.region_id(passage.destination_region()) else {
        return;
    };
    let area = world_layout::rect(passage.trigger());
    let transform = chosen.style.placement(area, layout);
    commands.spawn((
        Name::new("Ancestral Transit Gateway"),
        Gateway {
            look: chosen.name,
            veil_at: Vec3::from_array(chosen.look.veil.at),
            destination,
            area,
            sign_world: transform
                .transform_point(Vec3::from_array(chosen.look.plaque) + Vec3::Y * 0.39),
            notice: 0,
            rejected: false,
            state: State::Inactive,
        },
        transform,
        Visibility::Inherited,
        ChildOf(root),
    ));
}

/// Where the gateways stand, for effects that must flow into or out of the nearest one.
#[derive(bevy::ecs::system::SystemParam)]
pub(in crate::game) struct Gates<'w, 's> {
    gateways: Query<'w, 's, (&'static GlobalTransform, &'static Gateway)>,
}

impl Gates<'_, '_> {
    /// Whether `at` (world x, z in metres) is within `margin_m` of any gateway's trigger.
    pub(in crate::game) fn near_trigger(&self, at: Vec2, margin_m: f32) -> bool {
        self.gateways
            .iter()
            .any(|(_, gateway)| world_layout::rect_distance(gateway.area, at) <= margin_m)
    }

    /// Where the gateway nearest `at` (world x, z) hums, and in which biome's voice, if one
    /// stands within `within_m`.
    pub(in crate::game) fn nearest_hum(
        &self,
        at: Vec2,
        within_m: f32,
    ) -> Option<(Vec2, &'static str)> {
        self.gateways
            .iter()
            .map(|(global, gateway)| (global.transform_point(gateway.veil_at).xz(), gateway.look))
            .filter(|(veil, _)| veil.distance(at) <= within_m)
            .min_by(|(a, _), (b, _)| a.distance(at).total_cmp(&b.distance(at)))
    }

    /// World position of the veil of the gateway nearest `at`, if one stands within `within_m`.
    pub(in crate::game) fn nearest_veil(&self, at: Vec3, within_m: f32) -> Option<Vec3> {
        self.gateways
            .iter()
            .map(|(global, gateway)| global.transform_point(gateway.veil_at))
            .filter(|veil| veil.distance(at) <= within_m)
            .min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
    }
}

impl Gateway {
    fn observe(&mut self, frame: &GameFrame, player: Option<Vec2>) {
        let notice = frame.passage.filter(|n| {
            n.source_epoch == frame.epoch && n.destination_region_id == self.destination.get()
        });
        let fresh = notice.is_some() && self.notice != frame.passage_notice_seq;
        if fresh {
            self.notice = frame.passage_notice_seq;
            self.rejected = notice.is_some_and(|n| {
                matches!(n.phase, TransferPhase::Rejected | TransferPhase::Aborted)
            });
        } else if player.is_some_and(|p| world_layout::rect_distance(self.area, p) > 0.40) {
            // Exiting the authoritative trigger rearms entry. The last notice persists on the wire.
            self.rejected = false;
        }
        self.state = if frame.status != ClientStatus::Active || player.is_none() || self.rejected {
            State::Inactive
        } else if notice.is_some_and(|n| n.phase == TransferPhase::Pending) {
            State::InTransit
        } else if player.is_some_and(|p| world_layout::rect_distance(self.area, p) < 11.) {
            State::Approaching
        } else {
            State::Active
        };
    }
}

fn initialize(
    mut commands: Commands,
    surfaces: Res<energy::Surfaces>,
    new: Query<(Entity, &Gateway), Added<Gateway>>,
) {
    for (entity, gateway) in &new {
        let Some(look) = catalog::looks().find(|(name, _)| *name == gateway.look) else {
            continue;
        };
        energy::spawn(&mut commands, entity, &surfaces, look.0, look.1);
        lettering::spawn(&mut commands, entity, gateway.destination, look.1.plaque);
    }
}

fn update(
    frame: Res<GameFrame>,
    settings: Res<SettingsState>,
    surfaces: Res<energy::Surfaces>,
    hold: Res<super::transit::Hold>,
    mut gates: Query<(&mut Gateway, &Children)>,
    mut layers: Query<
        (
            &energy::Layer,
            &mut MeshMaterial3d<energy::Energy>,
            &mut Visibility,
        ),
        Without<energy::Glow>,
    >,
    mut glows: Query<(&energy::Glow, &mut PointLight, &mut Visibility)>,
) {
    let player = frame
        .entities
        .iter()
        .find(|e| e.local)
        .map(|e| Vec2::new(e.x_cm, e.z_cm) * 0.01);
    for (mut gate, children) in &mut gates {
        gate.observe(&frame, player);
        let surging = gate.state == State::InTransit
            || (hold.0 && player.is_some_and(|p| world_layout::rect_distance(gate.area, p) < 12.0));
        let on = settings.passage_energy
            && (surging || matches!(gate.state, State::Active | State::Approaching));
        let intensity = if surging {
            energy::Intensity::InTransit
        } else if gate.state == State::Approaching {
            energy::Intensity::Approaching
        } else {
            energy::Intensity::Active
        };
        let light_scale = match intensity {
            energy::Intensity::Active => 1.0,
            energy::Intensity::Approaching => 1.2,
            energy::Intensity::InTransit => 1.85,
        };
        // The glow is the one real light of a portal; the weakest profile keeps only the veil.
        let lit = on && settings.detail != super::settings::quality::Detail::Low;
        for child in children.iter() {
            if let Ok((glow, mut light, mut visible)) = glows.get_mut(child) {
                let visibility = if lit {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *visible != visibility {
                    *visible = visibility;
                }
                let desired_lumens = glow.base_lumens * light_scale;
                if (light.intensity - desired_lumens).abs() > 1.0 {
                    light.intensity = desired_lumens;
                }
            }
            if let Ok((kind, mut material, mut visible)) = layers.get_mut(child) {
                let visibility = if on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *visible != visibility {
                    *visible = visibility;
                }
                let desired = surfaces.handle(gate.look, kind, intensity);
                if &material.0 != desired {
                    material.0 = desired.clone();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// ADR-0061 G1 and C022-I03: energy is reserved for the four portal endpoints.
    #[test]
    fn only_the_two_city_links_have_portal_gateways() {
        use tbg_world_core::content::PassageKind;
        let catalog = crate::game::catalog::load().unwrap();
        let mut endpoints = Vec::new();
        for region in catalog.regions() {
            for passage in region.passages() {
                if passage.kind() != PassageKind::Portal {
                    assert!(style(region, passage).is_none());
                    continue;
                }
                let chosen = style(region, passage).unwrap();
                assert!(AssetId::parse(&chosen.look.asset).is_some());
                endpoints.push((region.key(), passage.key(), chosen.name));
            }
        }
        endpoints.sort_unstable();
        assert_eq!(
            endpoints,
            [
                ("ancestral-arena", "capital-portal", "highlands"),
                ("capital", "arena-portal", "city"),
                ("capital", "frozen-portal", "city"),
                ("frozen-desert", "capital-portal", "frozen"),
            ],
        );
        assert_eq!(catalog::placements().len(), endpoints.len());
    }

    #[test]
    fn activity_follows_the_view_and_rejection_rearms_only_after_leaving() {
        use tbg_world_protocol::TransferNotice;
        let dest = RegionId::new(2).unwrap();
        let mut gateway = Gateway {
            look: "city",
            veil_at: Vec3::new(0., 3., 0.),
            destination: dest,
            area: Rect::from_corners(Vec2::new(30.5, -1.8), Vec2::new(33.5, 1.8)),
            sign_world: Vec3::ZERO,
            notice: 0,
            rejected: false,
            state: State::Inactive,
        };
        let mut view = GameFrame::default();
        let at = |x| Some(Vec2::new(x, 0.));
        gateway.observe(&view, at(24.));
        assert_eq!(gateway.state, State::Inactive);
        view.status = ClientStatus::Active;
        gateway.observe(&view, at(8.));
        assert_eq!(gateway.state, State::Active);
        gateway.observe(&view, at(24.));
        assert_eq!(gateway.state, State::Approaching);
        view.passage = Some(TransferNotice {
            source_epoch: view.epoch,
            destination_region_id: dest.get(),
            phase: TransferPhase::Rejected,
        });
        view.passage_notice_seq = 1;
        gateway.observe(&view, at(31.));
        assert_eq!(gateway.state, State::Inactive);
        gateway.observe(&view, at(31.));
        assert_eq!(gateway.state, State::Inactive);
        gateway.observe(&view, at(26.));
        assert_eq!(gateway.state, State::Approaching);
        gateway.observe(&view, at(31.));
        assert_eq!(gateway.state, State::Approaching);
        view.passage.as_mut().unwrap().phase = TransferPhase::Pending;
        view.passage_notice_seq += 1;
        gateway.observe(&view, at(31.));
        assert_eq!(gateway.state, State::InTransit);
    }
}
