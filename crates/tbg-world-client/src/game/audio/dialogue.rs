//! Native NPC speech routing, proximity captions and interruption across conversations.

#[cfg(test)]
mod tests;

use bevy::{ecs::system::SystemParam, prelude::*};
use tbg_world_core::{Position, RegionId, content::DefinitionKind};

use super::{
    decode::AudioBank,
    dialogue_assets,
    mixer::SharedMixer,
    native_playback::{NativePlayback, Play},
};
use crate::game::{
    ClientStatus, GameCatalog, GameFrame, RenderEntity,
    chronicles::{dialogue::DialogueUi, dialogue_lines, npcs::NpcDirectory},
    city::ServiceContext,
    i18n::{Locale, UiFont, ui_text_font},
    scene::WorldCamera,
    settings::SettingsState,
};

const RANGE_CM: f32 = 600.;
const AMBIENT_INTERVAL_S: f64 = 42.;
const CAPTION_MIN_S: f64 = 3.5;
const PREWARM_LIMIT: usize = 6;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Speaking {
    npc: String,
    cue: Option<String>,
    locale: Locale,
}

#[derive(Default)]
pub(super) struct Memory {
    open: Option<Speaking>,
    ambient: Option<Speaking>,
    caption_until: f64,
    check_ambient_at: f64,
    bark_at: f64,
    bark_index: usize,
    warmed: Option<(RegionId, Locale)>,
}

#[derive(Component)]
pub(super) struct Caption;

pub(super) fn setup(mut commands: Commands, font: Res<UiFont>) {
    // The atlas controls this container. The child owns its own caption lifetime.
    commands
        .spawn((
            crate::game::map::GameplayHud,
            Node {
                position_type: PositionType::Absolute,
                bottom: px(120),
                left: percent(15),
                width: percent(70),
                ..default()
            },
            Visibility::Inherited,
        ))
        .with_children(|parent| {
            parent.spawn((
                Caption,
                Text::new(""),
                ui_text_font(&font, 17.),
                TextLayout::justify(Justify::Center),
                TextColor(Color::WHITE),
                BackgroundColor(Color::srgba(0.07, 0.08, 0.07, 0.9)),
                GlobalZIndex(30),
                Node {
                    width: percent(100),
                    padding: UiRect::axes(px(12), px(6)),
                    ..default()
                },
                Visibility::Hidden,
            ));
        });
}

#[derive(SystemParam)]
pub(super) struct Context<'w, 's> {
    frame: Res<'w, GameFrame>,
    catalog: Res<'w, GameCatalog>,
    directory: Res<'w, NpcDirectory>,
    city: Res<'w, ServiceContext>,
    ui: Res<'w, DialogueUi>,
    camera: Query<'w, 's, &'static Transform, With<WorldCamera>>,
}

impl Context<'_, '_> {
    fn farmers(&self) -> impl Iterator<Item = (&str, Vec2)> {
        self.frame.entities.iter().filter_map(|entity| {
            let id = self.catalog.0.definition_id(entity.content_ref)?;
            (id.kind == DefinitionKind::Farmer)
                .then_some((id.key, Vec2::new(entity.x_cm, entity.z_cm)))
        })
    }

    fn at(&self, region: RegionId, npc: &str) -> Option<Vec2> {
        let position = self
            .directory
            .get(npc)
            .filter(|entry| entry.region == region)
            .map(|entry| Vec2::new(entry.at.x_cm as f32, entry.at.z_cm as f32));
        position.or_else(|| self.farmers().find(|(id, _)| *id == npc).map(|(_, at)| at))
    }

    fn opened(&self, locale: Locale) -> Option<Speaking> {
        if let Some((npc, cue)) = self.ui.speech() {
            return Some(Speaking {
                npc: npc.into(),
                cue: cue.map(str::to_owned),
                locale,
            });
        }
        if !self.city.open {
            return None;
        }
        let npc = self
            .city
            .counter()
            .and_then(|(region, counter)| self.directory.at_counter(region, counter))
            .map(|entry| entry.id.as_str())
            .or_else(|| {
                self.city
                    .farmer()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|n| {
                        tbg_world_core::content::FARMER_IDS
                            .get(usize::from(n))
                            .copied()
                    })
            })?;
        Some(Speaking {
            npc: npc.to_owned(),
            cue: Some("bark-1".to_owned()),
            locale,
        })
    }

    fn closest(&self, region: RegionId, player: Vec2) -> Option<(&str, Vec2)> {
        let ground = self.catalog.0.region_by_id(region)?;
        let pos = |v: Vec2| Position::new(v.x.round() as i32, v.y.round() as i32);
        self.directory
            .in_region(region)
            .map(|npc| {
                (
                    npc.id.as_str(),
                    Vec2::new(npc.at.x_cm as f32, npc.at.z_cm as f32),
                )
            })
            .chain(self.farmers())
            .filter(|(_, at)| {
                at.distance_squared(player) < RANGE_CM * RANGE_CM
                    && ground.clear_attack_line(pos(player), pos(*at))
            })
            .min_by(|(_, a), (_, b)| {
                a.distance_squared(player)
                    .total_cmp(&b.distance_squared(player))
            })
    }
}

#[derive(SystemParam)]
pub(super) struct Playback<'w, 's> {
    bank: ResMut<'w, AudioBank>,
    mixer: Res<'w, SharedMixer>,
    native: Res<'w, NativePlayback>,
    caption: Single<'w, 's, (&'static mut Text, &'static mut Visibility), With<Caption>>,
}

impl Playback<'_, '_> {
    fn stop(&self) -> Option<u64> {
        Some(self.mixer.0.try_lock().ok()?.next_dialogue())
    }

    fn say(&mut self, line: &Speaking, player: Vec2, speaker: Vec2, right: Vec2) -> bool {
        let Some(epoch) = self.stop() else {
            return false;
        };
        let Some(cue) = &line.cue else {
            return true;
        };
        let id = dialogue_assets::id(line.locale.asset_dir(), &line.npc, cue);
        if self.bank.dialogue.contains(&id) {
            let delta = speaker - player;
            let pan = delta.normalize_or_zero().dot(right).clamp(-1., 1.) * 0.65;
            let gain = (1. - delta.length() / (RANGE_CM * 1.65)).clamp(0.25, 1.);
            self.native.play(
                &id,
                Play::Dialogue { epoch, gain, pan },
                &mut self.bank,
                &self.mixer,
            );
        }
        true
    }

    fn caption(&mut self, line: &Speaking, on: bool) {
        let index = line
            .cue
            .as_deref()
            .and_then(|cue| cue.strip_prefix("bark-"))
            .and_then(|n| n.parse::<usize>().ok())
            .and_then(|n| n.checked_sub(1));
        if on
            && let Some((profile, bark)) = dialogue_lines::profile(&line.npc)
                .zip(index.and_then(|i| dialogue_lines::bark(&line.npc, i, line.locale)))
        {
            let (text, visible) = &mut *self.caption;
            text.0 = format!("{}  ·  {bark}", profile.name);
            visible.set_if_neq(Visibility::Inherited);
        } else {
            self.clear_caption();
        }
    }

    fn clear_caption(&mut self) {
        let (text, visible) = &mut *self.caption;
        if !text.0.is_empty() {
            text.0.clear();
        }
        visible.set_if_neq(Visibility::Hidden);
    }

    fn warm(&mut self, context: &Context, region: RegionId, player: Vec2, locale: Locale) {
        let mut residents: Vec<_> = context
            .directory
            .in_region(region)
            .map(|npc| {
                (
                    npc.id.as_str(),
                    Vec2::new(npc.at.x_cm as f32, npc.at.z_cm as f32),
                )
            })
            .chain(context.farmers())
            .collect();
        residents.sort_by(|(_, a), (_, b)| {
            a.distance_squared(player)
                .total_cmp(&b.distance_squared(player))
        });
        for (npc, _) in residents.into_iter().take(PREWARM_LIMIT) {
            let id = dialogue_assets::id(locale.asset_dir(), npc, "bark-1");
            if self.bank.dialogue.contains(&id) {
                self.native
                    .play(&id, Play::WarmDialogue, &mut self.bank, &self.mixer);
            }
        }
    }
}

fn player<'a>(context: &'a Context<'_, '_>) -> Option<(RegionId, &'a RenderEntity)> {
    let region = context
        .frame
        .region_id
        .filter(|_| context.frame.status == ClientStatus::Active)?;
    let own = context
        .frame
        .entities
        .iter()
        .find(|e| e.local && e.hp > 0)?;
    Some((region, own))
}

pub(super) fn update(
    context: Context,
    mut output: Playback,
    settings: Res<SettingsState>,
    time: Res<Time<Real>>,
    mut memory: Local<Memory>,
) {
    let now = time.elapsed_secs_f64();
    if now >= memory.caption_until {
        output.clear_caption();
    }
    let Some((region, own)) = player(&context) else {
        output.clear_caption();
        if (memory.open.is_some() || memory.ambient.is_some()) && output.stop().is_some() {
            memory.open = None;
            memory.ambient = None;
        }
        memory.warmed = None;
        return;
    };
    let locale = settings.active_locale();
    let actor = Vec2::new(own.x_cm, own.z_cm);
    if memory.warmed.replace((region, locale)) != Some((region, locale)) {
        output.warm(&context, region, actor, locale);
    }
    let right = context
        .camera
        .single()
        .ok()
        .map_or(Vec2::X, |t| (t.rotation * Vec3::X).xz().normalize_or_zero());
    let request = context.opened(locale).and_then(|line| {
        let at = context.at(region, &line.npc)?;
        (actor.distance_squared(at) <= RANGE_CM * RANGE_CM).then_some((line, at))
    });
    if let Some((line, at)) = request {
        if memory.open.as_ref() != Some(&line) {
            output.clear_caption();
            if !output.say(&line, actor, at, right) {
                return;
            }
            memory.ambient = None;
            if context.ui.speech().is_none() {
                output.caption(&line, true);
            }
            memory.caption_until = now + CAPTION_MIN_S;
            memory.open = Some(line);
        }
        memory.bark_at = now + AMBIENT_INTERVAL_S;
        return;
    }
    if memory.open.is_some() {
        output.clear_caption();
        if output.stop().is_none() {
            return;
        }
        memory.open = None;
    }
    if memory.ambient.as_ref().is_some_and(|line| {
        line.locale != locale
            || context
                .at(region, &line.npc)
                .is_none_or(|at| actor.distance_squared(at) > RANGE_CM * RANGE_CM)
    }) {
        output.clear_caption();
        if output.stop().is_none() {
            return;
        }
        memory.ambient = None;
    } else if !settings.dialogue_captions {
        output.clear_caption();
    }
    if !settings.periodic_barks
        || settings.open
        || context.city.open
        || now < memory.bark_at
        || now < memory.check_ambient_at
    {
        return;
    }
    memory.check_ambient_at = now + 1.;
    if let Some((npc, at)) = context.closest(region, actor) {
        let line = Speaking {
            npc: npc.into(),
            cue: Some(format!("bark-{}", memory.bark_index % 3 + 1)),
            locale,
        };
        if !output.say(&line, actor, at, right) {
            return;
        }
        output.caption(&line, settings.dialogue_captions);
        memory.ambient = Some(line);
        memory.caption_until = now + CAPTION_MIN_S;
        memory.bark_at = now + AMBIENT_INTERVAL_S;
        memory.bark_index = memory.bark_index.wrapping_add(1);
    }
}
