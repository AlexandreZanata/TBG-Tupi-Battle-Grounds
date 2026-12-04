//! The last death's summary (ADR-0041 §4, §9): who brought the explorer down and what the
//! fight cost. It answers a fall seen in this session (the explorer's row turning defeated),
//! so the death a login reports is never shown again; dismissed by its button or by time.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_protocol::{DeathSummary, EntityLife};

use super::text;
use crate::game::{
    GameFrame,
    counter_kit::{BAD, INK, MUTED, PAPER, Ui},
    hunter_bag::tr,
    i18n::{Locale, UiFont},
    settings::SettingsState,
};

const SHOWN_S: f32 = 20.;
/// The summary is settled (loot into escrow) after the fall; past this, show what is known.
const SETTLE_S: f32 = 8.;

#[derive(Component, Clone, Copy)]
pub(super) struct Dismiss;

#[derive(Component)]
pub(super) struct Root;

#[derive(Default)]
pub(super) struct Card {
    was_down: bool,
    /// The summary known when the explorer fell, and when; the next one answers that fall.
    waiting: Option<(Option<DeathSummary>, f32)>,
    shown: Option<(DeathSummary, f32)>,
    painted: Option<(u32, Locale)>,
}

impl Card {
    /// Watch the explorer fall, then return the first summary that answers it: a changed one,
    /// or after a while whatever the authority reports.
    pub(super) fn observe(
        &mut self,
        down: bool,
        death: Option<&DeathSummary>,
        now: f32,
    ) -> Option<DeathSummary> {
        if down && !self.was_down {
            self.waiting = Some((death.cloned(), now));
        }
        self.was_down = down;
        let (before, since) = self.waiting.as_ref()?;
        let late = now - since >= SETTLE_S;
        let found = death
            .filter(|d| late || before.as_ref() != Some(*d))
            .cloned();
        if found.is_some() || late {
            self.waiting = None;
        }
        found
    }
}

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        Root,
        crate::game::map::GameplayHud,
        GlobalZIndex(37),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            top: vh(30.),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
}

fn paint(ui: &mut Ui, root: Entity, death: &DeathSummary) {
    let l = ui.l;
    let card = ui.node(
        root,
        Node {
            width: px(470),
            max_width: vw(90.),
            padding: UiRect::all(px(14)),
            row_gap: px(6),
            border: UiRect::all(px(1)),
            flex_direction: FlexDirection::Column,
            ..default()
        },
        INK,
    );
    let by = if death.by.is_empty() {
        tr(l, "derrotado pela natureza", "brought down by the wild").to_owned()
    } else {
        format!("{} {}", tr(l, "derrotado por", "brought down by"), death.by)
    };
    let title = format!(
        "{} {}) — {by}.",
        tr(l, "Você caiu (vida", "You fell (life"),
        // The life that ended, counted from 1 as players do.
        death.life.saturating_add(1)
    );
    ui.label(card, title, 17., BAD);
    let lost = if death.lost.is_empty() {
        tr(l, "nada da bolsa", "nothing from your bag").to_owned()
    } else {
        text::goods(l, &death.lost)
    };
    ui.label(
        card,
        format!("{} {lost}", tr(l, "Perdeu:", "Lost:")),
        13.,
        PAPER,
    );
    let note = tr(
        l,
        "Suas armas perderam durabilidade. Seus dinossauros guardam a vida que tinham.",
        "Your weapons lost durability. Your dinosaurs keep the health they had.",
    );
    ui.label(card, note, 11.5, MUTED);
    ui.button(card, tr(l, "Fechar", "Close"), Some(Dismiss), false);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    frame: Res<GameFrame>,
    settings: Res<SettingsState>,
    time: Res<Time>,
    mouse: Res<ButtonInput<MouseButton>>,
    window: Single<&Window, With<PrimaryWindow>>,
    buttons: Query<&RelativeCursorPosition, With<Dismiss>>,
    root: Single<Entity, With<Root>>,
    (font, assets): (Res<UiFont>, Res<AssetServer>),
    mut card: Local<Card>,
) {
    let now = time.elapsed_secs();
    let down = frame
        .entities
        .iter()
        .any(|e| e.local && e.life == EntityLife::Defeated);
    match frame.life.as_deref() {
        None => *card = Card::default(),
        Some(view) => {
            if let Some(death) = card.observe(down, view.death.as_ref(), now) {
                card.shown = Some((death, now + SHOWN_S));
            }
        }
    }
    let dismissed = window.focused
        && mouse.just_pressed(MouseButton::Left)
        && buttons.iter().any(RelativeCursorPosition::cursor_over);
    if dismissed || card.shown.as_ref().is_some_and(|(_, until)| now >= *until) {
        card.shown = None;
    }
    let l = settings.active_locale();
    let wanted = card.shown.as_ref().map(|(d, _)| (d.life, l));
    if wanted == card.painted {
        return;
    }
    card.painted = wanted;
    commands.entity(*root).despawn_related::<Children>();
    if let Some((death, _)) = card.shown.as_ref() {
        let mut ui = Ui {
            cmd: &mut commands,
            font: &font,
            assets: &assets,
            l,
        };
        paint(&mut ui, *root, death);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn death(life: u32, by: &str) -> DeathSummary {
        DeathSummary {
            life,
            by: by.to_owned(),
            lost: Vec::new(),
        }
    }

    #[test]
    fn adr0041_the_login_death_is_old_news_and_a_new_fall_shows_its_summary_once() {
        let old = death(2, "");
        let mut card = Card::default();
        assert_eq!(card.observe(false, Some(&old), 0.), None, "known at login");
        // Fallen: the old summary does not answer the new fall.
        assert_eq!(card.observe(true, Some(&old), 1.), None);
        let new = death(3, "Kaua");
        assert_eq!(card.observe(true, Some(&new), 2.), Some(new.clone()));
        assert_eq!(card.observe(false, Some(&new), 3.), None, "shown once");
    }

    #[test]
    fn a_summary_that_never_changes_is_shown_once_it_settles() {
        let same = death(0, "");
        let mut card = Card::default();
        assert_eq!(card.observe(true, Some(&same), 10.), None);
        assert_eq!(card.observe(true, Some(&same), 12.), None);
        assert_eq!(card.observe(false, Some(&same), 10. + SETTLE_S), Some(same));
        assert_eq!(card.observe(false, None, 30.), None);
    }
}
