//! Stages static scenery from the authored placements when the graphics profile changes.

use bevy::prelude::*;

use crate::{
    game::settings::quality::{self, Detail},
    scenery::statics::{Placement, StaticProps},
};

const MAX_RETIRED_PER_FRAME: usize = 384;

#[derive(Clone, Copy)]
struct PropRoot {
    entity: Entity,
    detail: Detail,
}

#[derive(Default)]
pub(super) struct PropProfile {
    visible: Option<PropRoot>,
    building: Option<PropRoot>,
    retired: Option<Entity>,
}

impl PropProfile {
    pub(super) fn start(
        &mut self,
        commands: &mut Commands,
        world: Entity,
        pristine: &[Placement],
        props: &mut StaticProps,
        detail: Detail,
    ) {
        self.visible = Some(build(
            commands,
            world,
            pristine,
            props,
            detail,
            Visibility::Inherited,
        ));
    }

    pub(super) fn update(
        &mut self,
        commands: &mut Commands,
        world: Entity,
        pristine: &[Placement],
        props: &mut StaticProps,
        detail: Detail,
        children: &Query<&Children>,
    ) {
        // Never keep more than the visible profile and one replacement. Repeated changes
        // coalesce to the latest profile while the inactive tree is drained.
        if let Some(retired) = self.retired {
            if let Ok(children) = children.get(retired)
                && !children.is_empty()
            {
                for child in children.iter().take(MAX_RETIRED_PER_FRAME) {
                    commands.entity(child).despawn();
                }
                return;
            }
            commands.entity(retired).despawn();
            self.retired = None;
        }
        if let Some(building) = self.building {
            if building.detail != detail {
                props.replace(Vec::new(), None);
                self.retired = Some(building.entity);
            } else if props.settled() {
                commands
                    .entity(building.entity)
                    .insert(Visibility::Inherited);
                if let Some(previous) = self.visible.replace(building) {
                    commands.entity(previous.entity).insert(Visibility::Hidden);
                    self.retired = Some(previous.entity);
                }
            } else {
                return;
            }
            self.building = None;
            return;
        }
        if props.settled() && self.visible.is_some_and(|visible| visible.detail != detail) {
            self.building = Some(build(
                commands,
                world,
                pristine,
                props,
                detail,
                Visibility::Hidden,
            ));
        }
    }
}

fn build(
    commands: &mut Commands,
    world: Entity,
    pristine: &[Placement],
    props: &mut StaticProps,
    detail: Detail,
    visibility: Visibility,
) -> PropRoot {
    props.wind = matches!(detail, Detail::High | Detail::Ultra);
    let entity = commands
        .spawn((
            Name::new("Static props"),
            Transform::default(),
            visibility,
            ChildOf(world),
        ))
        .id();
    let mut placements = pristine.to_vec();
    quality::dress(detail, &mut placements);
    props.replace(placements, Some(entity));
    PropRoot { entity, detail }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assets::AssetId, scenery::statics::PropPresentation};
    use bevy::ecs::system::SystemState;

    #[test]
    fn live_profile_swaps_props_only_after_staging_and_retires_in_batches() {
        let mut world = World::new();
        let parent = world.spawn_empty().id();
        let terrain = world.spawn(ChildOf(parent)).id();
        let mut systems = SystemState::<(Commands, Query<&Children>)>::new(&mut world);
        let pristine: Vec<_> = (0..240)
            .map(|index| Placement {
                id: AssetId::parse("forest_grass_a").unwrap(),
                transform: Transform::from_xyz(index as f32 * 1.37, 0.0, (index % 13) as f32),
                presentation: PropPresentation {
                    shadows: false,
                    visible_until: Some(40.0),
                },
            })
            .collect();
        let mut profile = PropProfile::default();
        let mut props = StaticProps::default();
        {
            let (mut commands, _) = systems.get(&world).unwrap();
            profile.start(&mut commands, parent, &pristine, &mut props, Detail::Ultra);
        }
        systems.apply(&mut world);
        let ultra = props.parent().unwrap();
        for _ in 0..=MAX_RETIRED_PER_FRAME {
            world.spawn(ChildOf(ultra));
        }
        props.replace(Vec::new(), Some(ultra));

        let step = |world: &mut World,
                    systems: &mut SystemState<(Commands, Query<&Children>)>,
                    profile: &mut PropProfile,
                    props: &mut StaticProps,
                    detail: Detail| {
            let (mut commands, children) = systems.get(world).unwrap();
            profile.update(&mut commands, parent, &pristine, props, detail, &children);
            systems.apply(world);
        };
        step(
            &mut world,
            &mut systems,
            &mut profile,
            &mut props,
            Detail::Low,
        );
        let low = props.parent().unwrap();
        assert_eq!(world.get::<Visibility>(ultra), Some(&Visibility::Inherited));
        assert_eq!(world.get::<Visibility>(low), Some(&Visibility::Hidden));
        assert!(!props.wind);
        assert!(!props.pending().is_empty() && props.pending().len() < pristine.len());
        assert!(props.pending().iter().all(|p| {
            p.presentation
                .visible_until
                .is_some_and(|range| (range - 22.).abs() < 1e-3)
        }));

        props.replace(Vec::new(), Some(low));
        step(
            &mut world,
            &mut systems,
            &mut profile,
            &mut props,
            Detail::Low,
        );
        assert_eq!(world.get::<Visibility>(low), Some(&Visibility::Inherited));
        assert_eq!(world.get::<Visibility>(ultra), Some(&Visibility::Hidden));
        step(
            &mut world,
            &mut systems,
            &mut profile,
            &mut props,
            Detail::Ultra,
        );
        assert_eq!(
            world.get::<Children>(ultra).map(|children| children.len()),
            Some(1)
        );
        step(
            &mut world,
            &mut systems,
            &mut profile,
            &mut props,
            Detail::Ultra,
        );
        step(
            &mut world,
            &mut systems,
            &mut profile,
            &mut props,
            Detail::Ultra,
        );
        assert!(world.get_entity(ultra).is_err());
        assert_eq!(
            world.get::<ChildOf>(terrain).map(ChildOf::parent),
            Some(parent)
        );
        assert!(props.wind);
        assert_eq!(props.pending().len(), pristine.len());
        assert!(props.pending().iter().all(|p| {
            p.presentation
                .visible_until
                .is_some_and(|range| (range - 51.2).abs() < 1e-3)
        }));
    }
}
