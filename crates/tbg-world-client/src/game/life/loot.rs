//! The loot prompt (ADR-0041 §9): while a defeat the explorer won holds goods in escrow, a
//! small prompt names them and their time left; its button or `C` (Coletar) claims the first.

use bevy::{prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow};
use tbg_world_protocol::{LifeAction, LootOffer};

use super::{
    lane::{self, LifeLane, Origin},
    text,
};
use crate::game::{
    GameCatalog, GameFrame, Link, Session,
    counter_kit::{INK, PAPER, Ui},
    hunter_bag::tr,
    i18n::{Locale, UiFont},
    settings::SettingsState,
};

pub(in crate::game) const CLAIM_KEY: KeyCode = KeyCode::KeyC;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) struct Claim(u64);

#[derive(Component)]
pub(super) struct Root;

pub(super) fn setup(mut commands: Commands) {
    commands.spawn((
        Root,
        crate::game::map::GameplayHud,
        GlobalZIndex(35),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            bottom: vh(27.),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
}

/// "Saque disponível (12s): 5× Madeira, 3× Fibra".
pub(super) fn caption(l: Locale, offer: &LootOffer) -> String {
    format!(
        "{} ({}s): {}",
        tr(l, "Saque disponível", "Loot available"),
        offer.expires_in_s,
        text::goods(l, &offer.goods)
    )
}

fn paint(ui: &mut Ui, root: Entity, offer: &LootOffer, waiting: bool) {
    let l = ui.l;
    let prompt = ui.node(
        root,
        Node {
            padding: UiRect::axes(px(14), px(7)),
            column_gap: px(12),
            border: UiRect::all(px(1)),
            align_items: AlignItems::Center,
            max_width: vw(80.),
            ..default()
        },
        INK,
    );
    ui.label(prompt, caption(l, offer), 14., PAPER);
    let label = if waiting {
        tr(l, "Coletando…", "Collecting…").to_owned()
    } else {
        format!("[C]  {}", tr(l, "Coletar", "Collect"))
    };
    ui.button(
        prompt,
        &label,
        (!waiting).then_some(Claim(offer.loot)),
        true,
    );
}

#[derive(bevy::ecs::system::SystemParam)]
pub(super) struct Controls<'w, 's> {
    keys: Res<'w, ButtonInput<KeyCode>>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
    window: Single<'w, 's, &'static Window, With<PrimaryWindow>>,
    buttons: Query<'w, 's, (&'static Claim, &'static RelativeCursorPosition)>,
    root: Single<'w, 's, Entity, With<Root>>,
    font: Res<'w, UiFont>,
    assets: Res<'w, AssetServer>,
    settings: Res<'w, SettingsState>,
    input: crate::game::map::WorldInput<'w>,
}

#[allow(clippy::too_many_arguments)]
pub(super) fn update(
    mut commands: Commands,
    ui: Controls,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    mut lane: ResMut<LifeLane>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    mut painted: Local<Option<(u64, u8, bool, Locale)>>,
) {
    let offer = frame.life.as_deref().and_then(|v| v.loot.first());
    let waiting = lane.pending(Origin::Loot);
    if let Some(offer) = offer
        && ui.window.focused
    {
        let keyed = ui.keys.just_pressed(CLAIM_KEY) && ui.input.enabled();
        let clicked = ui.mouse.just_pressed(MouseButton::Left)
            && ui
                .buttons
                .iter()
                .any(|(c, cursor)| c.0 == offer.loot && cursor.cursor_over());
        if keyed || clicked {
            let action = LifeAction::ClaimLoot { loot: offer.loot };
            let parts = (&mut *session, &mut *link, &*game);
            lane::request(&mut lane, parts, &frame, Origin::Loot, action);
        }
    }
    let l = ui.settings.active_locale();
    let wanted = offer.map(|o| (o.loot, o.expires_in_s, lane.pending(Origin::Loot), l));
    if wanted == *painted {
        return;
    }
    *painted = wanted;
    commands.entity(*ui.root).despawn_related::<Children>();
    if let Some(offer) = offer {
        let mut kit = Ui {
            cmd: &mut commands,
            font: &ui.font,
            assets: &ui.assets,
            l,
        };
        paint(&mut kit, *ui.root, offer, waiting);
    }
}
