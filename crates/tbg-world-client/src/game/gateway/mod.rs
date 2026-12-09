//! Data-selected gateway scenery and client feedback tied to the existing authoritative passage.

mod catalog;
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
use tbg_world_core::{
    RegionId,
    content::{Catalog, PassageDefinition},
};
use tbg_world_protocol::TransferPhase;

pub(in crate::game) use catalog::{Chosen, biome, style};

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

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn dress(
    commands: &mut Commands,
    layout: &mut Layout,
    root: Entity,
    chosen: Chosen,
    passage: &PassageDefinition,
    catalog: &Catalog,
) {
    let Some(id) = AssetId::parse(&chosen.look.asset) else {
        return;
    };
    let Some(destination) = catalog.region_id(passage.destination_region()) else {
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
    /// Biome look of each region's portal passages (ADR-0061, ADR-0065, ADR-0066).
    const BIOME: [(&str, &str); 13] = [
        ("capital", "city"),
        ("outer-forest", "forest"),
        ("river-basin", "basin"),
        ("ancient-highlands", "highlands"),
        ("trail-forest-1", "forest"),
        ("trail-forest-2", "forest"),
        ("trail-forest-3", "forest"),
        ("trail-forest-4", "forest"),
        ("trail-forest-5", "forest"),
        ("scorched-lands", "scorched"),
        ("sand-desert", "sand"),
        ("frozen-desert", "frozen"),
        ("bandit-city", "scorched"),
    ];

    #[test]
    fn every_passage_has_a_biome_gateway_that_faces_its_road_before_the_trigger() {
        let catalog = crate::game::catalog::load().unwrap();
        let mut portal_count = 0usize;
        let mut road_count = 0usize;
        for region in catalog.regions() {
            let layout = world_layout::build(region, &catalog);
            for passage in region.passages() {
                let tag = format!("{}/{}", region.key(), passage.key());
                if passage.kind() == tbg_world_core::content::PassageKind::Road {
                    assert!(
                        style(region, passage).is_none(),
                        "direct road {tag} must not have a portal gateway"
                    );
                    road_count += 1;
                    continue;
                }
                let biome = BIOME
                    .iter()
                    .find(|(key, _)| *key == region.key())
                    .unwrap_or_else(|| panic!("no biome look mapping for {}", region.key()))
                    .1;
                let chosen = style(region, passage).unwrap_or_else(|| panic!("{tag}: no gateway"));
                assert_eq!(chosen.name, biome, "{tag}");
                assert!(AssetId::parse(&chosen.look.asset).is_some(), "{tag}");
                let area = world_layout::rect(passage.trigger());
                let tf = chosen.style.placement(area, &layout);
                // The facade looks back along the road the players walk in on.
                let facade = (tf.rotation * Vec3::Z).xz();
                let goal = area.center();
                let route = layout
                    .paths
                    .iter()
                    .find(|path| path.last().is_some_and(|end| end.distance(goal) < 3.0))
                    .unwrap_or_else(|| panic!("{tag}: no road reaches the passage"));
                let end = *route.last().unwrap();
                let walked = route
                    .iter()
                    .rev()
                    .find(|p| p.distance(end) >= 6.0)
                    .copied()
                    .unwrap_or(route[0]);
                let heading = (end - walked).normalize_or_zero();
                assert!(
                    facade.dot(-heading) > 0.5,
                    "{tag}: facade {facade:?} against the road heading {heading:?}"
                );
                // The gate stands on the road side, `before_trigger_m` short of the trigger.
                let ahead = (area.center() - tf.translation.xz()).dot(heading);
                assert!(
                    ahead > 0.5 && ahead < 7.0,
                    "{tag}: trigger {ahead:.2} m past the gate"
                );
                // The plaque and both jewels sit on the pylons the model draws.
                assert_eq!(chosen.look.jewels.len(), chosen.look.pylons.len(), "{tag}");
                for (jewel, pylon) in chosen.look.jewels.iter().zip(&chosen.look.pylons) {
                    assert!(
                        (jewel.at[0] - pylon.x).abs() < 0.3,
                        "{tag}: jewel off its pylon"
                    );
                }
                portal_count += 1;
            }
        }
        assert_eq!(portal_count, 26);
        // ADR-0070 adds the River Basin <-> Ancestral Arena road pair.
        assert_eq!(road_count, 4);
        assert_eq!(catalog::placements().len(), portal_count);
        // The capital forest pilot keeps its authored pose relative to its trigger edge.
        let capital = catalog.region("capital").unwrap();
        let passage = capital
            .passages()
            .iter()
            .find(|p| p.key() == "forest-gate")
            .unwrap();
        let area = world_layout::rect(passage.trigger());
        let layout = world_layout::build(capital, &catalog);
        let tf = style(capital, passage)
            .unwrap()
            .style
            .placement(area, &layout);
        let expected = Quat::from_rotation_y((-72_f32).to_radians()) * Vec3::Z;
        assert!((tf.rotation * Vec3::Z).dot(expected) > 0.9999);
        assert_eq!(tf.scale, Vec3::new(1.15, 1., 1.));
        assert!(
            (area.min.x - 1.45 - tf.translation.x).abs() < 1e-4 && tf.translation.z.abs() < 1e-4
        );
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
