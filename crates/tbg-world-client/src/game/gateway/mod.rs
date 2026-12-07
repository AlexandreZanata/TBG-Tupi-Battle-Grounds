//! Data-selected gateway scenery and client feedback tied to the existing authoritative passage.

mod energy;
mod lettering;
pub(in crate::game) mod preference;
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
use serde::Deserialize;
use std::sync::LazyLock;
use tbg_world_core::{
    RegionId,
    content::{Catalog, PassageDefinition, RegionDefinition},
};
use tbg_world_protocol::TransferPhase;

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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Style {
    region: String,
    passage: String,
    asset: String,
    road_entry_yaw_degrees: f32,
    front_yaw_degrees: f32,
    before_trigger_m: f32,
    scale: [f32; 3],
}

static STYLES: LazyLock<Vec<Style>> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../../assets/presentation/gateways.json"
    ))
    .expect("bundled gateway presentation catalog")
});

pub(in crate::game) fn style(
    region: &RegionDefinition,
    passage: &PassageDefinition,
) -> Option<&'static Style> {
    STYLES
        .iter()
        .find(|s| s.region == region.key() && s.passage == passage.key())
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
    destination: RegionId,
    area: Rect,
    sign_world: Vec3,
    notice: u64,
    rejected: bool,
    state: State,
}

impl Style {
    fn placement(&self, area: Rect, layout: &Layout) -> Transform {
        let rotation = Quat::from_rotation_y(self.front_yaw_degrees.to_radians());
        let normal =
            (Quat::from_rotation_y(self.road_entry_yaw_degrees.to_radians()) * Vec3::Z).xz();
        let half = area.half_size();
        let edge = (half.x / normal.x.abs().max(1e-6)).min(half.y / normal.y.abs().max(1e-6));
        let at = area.center() + normal * (edge + self.before_trigger_m);
        Transform::from_xyz(at.x, layout.height(at), at.y)
            .with_rotation(rotation)
            .with_scale(Vec3::from_array(self.scale))
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn dress(
    commands: &mut Commands,
    layout: &mut Layout,
    root: Entity,
    preset: &Style,
    passage: &PassageDefinition,
    catalog: &Catalog,
) {
    let Some(id) = AssetId::parse(&preset.asset) else {
        return;
    };
    let Some(destination) = catalog.region_id(passage.destination_region()) else {
        return;
    };
    let area = world_layout::rect(passage.trigger());
    let transform = preset.placement(area, layout);
    layout.placements.push(Placement {
        id,
        transform,
        presentation: PropPresentation {
            shadows: true,
            visible_until: None,
        },
    });
    commands.spawn((
        Name::new("Ancestral Transit Gateway"),
        Gateway {
            destination,
            area,
            sign_world: transform.transform_point(lettering::PLAQUE + Vec3::Y * 0.39),
            notice: 0,
            rejected: false,
            state: State::Inactive,
        },
        transform,
        Visibility::Inherited,
        ChildOf(root),
    ));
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
        energy::spawn(&mut commands, entity, &surfaces);
        lettering::spawn(&mut commands, entity, gateway.destination);
    }
}

fn update(
    frame: Res<GameFrame>,
    settings: Res<SettingsState>,
    surfaces: Res<energy::Surfaces>,
    mut gates: Query<(&mut Gateway, &Children)>,
    mut layers: Query<(
        &energy::Layer,
        &mut MeshMaterial3d<energy::Energy>,
        &mut Visibility,
    )>,
) {
    let player = frame
        .entities
        .iter()
        .find(|e| e.local)
        .map(|e| Vec2::new(e.x_cm, e.z_cm) * 0.01);
    for (mut gate, children) in &mut gates {
        gate.observe(&frame, player);
        let on =
            settings.passage_energy && matches!(gate.state, State::Active | State::Approaching);
        for child in children.iter() {
            if let Ok((kind, mut material, mut visible)) = layers.get_mut(child) {
                let visibility = if on {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                };
                if *visible != visibility {
                    *visible = visibility;
                }
                let desired = surfaces.handle(kind, gate.state == State::Approaching);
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
    #[test]
    fn the_pilot_faces_the_outpost_road_before_the_existing_trigger() {
        let catalog = crate::game::catalog::load().unwrap();
        let mut portal_count = 0usize;
        let mut road_count = 0usize;
        for region in catalog.regions() {
            for passage in region.passages() {
                let config = style(region, passage);
                match passage.kind() {
                    tbg_world_core::content::PassageKind::Portal => {
                        let config = config.unwrap_or_else(|| {
                            panic!("missing gateway for {}:{}", region.key(), passage.key())
                        });
                        portal_count += 1;
                        if region.key() == "capital" && passage.key() == "forest-gate" {
                            let layout = world_layout::build(region, &catalog);
                            let area = world_layout::rect(passage.trigger());
                            let tf = config.placement(area, &layout);
                            let facade = tf.rotation * Vec3::Z;
                            let expected = Quat::from_rotation_y((-72_f32).to_radians()) * Vec3::Z;
                            assert!(facade.dot(expected) > 0.9999);
                            assert_eq!(tf.scale, Vec3::new(1.15, 1., 1.));
                            assert!((area.min.x - tf.translation.x - 1.45).abs() < 1e-4);
                            assert!(tf.translation.z.abs() < 1e-4);
                        }
                    }
                    tbg_world_core::content::PassageKind::Road => {
                        assert!(
                            config.is_none(),
                            "direct road {}:{} must not have a portal gateway",
                            region.key(),
                            passage.key()
                        );
                        road_count += 1;
                    }
                }
            }
        }
        assert_eq!(portal_count, 26);
        assert_eq!(road_count, 2);
    }
    #[test]
    fn activity_follows_the_view_and_rejection_rearms_only_after_leaving() {
        use tbg_world_protocol::TransferNotice;
        let dest = RegionId::new(2).unwrap();
        let mut gateway = Gateway {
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
