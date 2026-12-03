//! Keep the stable UI local until a player explicitly sends a customization intention.

use bevy::{
    ecs::system::SystemParam, prelude::*, ui::RelativeCursorPosition, window::PrimaryWindow,
};
use tbg_world_core::{Position, content::DefinitionKind};
use tbg_world_protocol::{MountAction, MountResult};

use super::super::{
    GameCatalog, GameFrame, Link, Session, hunter_bag, i18n, orders::Orders, send,
    settings::SettingsState,
};
use super::{
    BORDER_ACTIVE, BORDER_BRASS, Control, StableCloseButton, StableLabel, StableModal,
    StablePromptButton, StableUiState, TEXT_MUTED, Tab, choices, ledger, localize, mount_ref,
};

#[derive(SystemParam)]
pub(in crate::game) struct Widgets<'w, 's> {
    prompt: Single<
        'w,
        's,
        (&'static RelativeCursorPosition, &'static mut Node),
        (
            With<StablePromptButton>,
            Without<StableModal>,
            Without<Control>,
        ),
    >,
    modal: Single<
        'w,
        's,
        &'static mut Node,
        (
            With<StableModal>,
            Without<StablePromptButton>,
            Without<Control>,
        ),
    >,
    close: Query<'w, 's, &'static RelativeCursorPosition, With<StableCloseButton>>,
    buttons: Query<
        'w,
        's,
        (
            &'static Control,
            &'static RelativeCursorPosition,
            &'static ComputedNode,
            &'static mut Node,
            &'static mut BorderColor,
        ),
        (Without<StableModal>, Without<StablePromptButton>),
    >,
    icon: Single<
        'w,
        's,
        (
            &'static mut super::OptionIcon,
            &'static mut ImageNode,
            &'static mut Node,
        ),
        (
            With<super::OptionIcon>,
            Without<StableModal>,
            Without<StablePromptButton>,
            Without<Control>,
        ),
    >,
    labels: Query<
        'w,
        's,
        (
            &'static StableLabel,
            &'static mut Text,
            &'static mut TextColor,
        ),
    >,
}

#[derive(SystemParam)]
pub(in crate::game) struct Input<'w, 's> {
    window: Query<'w, 's, &'static Window, With<PrimaryWindow>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    map: Res<'w, crate::game::map::TacticalMap>,
    roster: Res<'w, crate::game::roster::RosterState>,
    mouse: Res<'w, ButtonInput<MouseButton>>,
}

pub(in crate::game) fn world_controls_enabled(stable: Res<StableUiState>) -> bool {
    !stable.open
}

pub(in crate::game) fn update(
    input: Input,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    assets: Res<AssetServer>,
    mut state: ResMut<StableUiState>,
    mut bag: ResMut<hunter_bag::HunterBagState>,
    mut orders: ResMut<Orders>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    mut widgets: Widgets,
) {
    state.in_zone = inside(&frame, &catalog);
    let active = active_mount(&frame, &catalog);
    if settings.open || input.map.captures_input() || input.roster.open || input.roster.consumed {
        state.open = false;
    } else {
        toggle(&input, &widgets, &mut state);
    }
    if state.open && widgets.modal.display == Display::None {
        orders.cancel();
        if !state.requests.outstanding() {
            state.view = None;
            state.requests.clear_outcome();
        }
    }
    if !state.open {
        state.selection = None;
        state.compare = false;
    }
    let desired = state.inspected.and_then(|key| mount_ref(&catalog, key));
    if let Some(mut view) = state.requests.observe(&session)
        && Some(view.mount_ref) == desired
    {
        if matches!(
            view.status,
            MountResult::Restricted | MountResult::Invalid | MountResult::Incompatible
        ) && let Some(prior) = state.view.take()
            && prior.style.revision == view.style.revision
        {
            view.items = prior.items;
            view.skins = prior.skins;
        }
        state.view = Some(view);
    }

    if state.open {
        bag.open = false;
        if state.inspected.is_none() {
            let key = super::super::mount_profile::STABLE_MOUNTS
                .iter()
                .find(|mount| Some(mount.catalog_key) == active)
                .map_or("starter-mount", |mount| mount.catalog_key);
            state.inspect(key);
        }
        let clicked = clicked_control(&input, &mut widgets);
        if let Some(control) = clicked {
            act(control, &frame, &catalog, &mut state);
        }
        if state.view.is_none()
            && let Some(ordinal) = state.inspected.and_then(|key| mount_ref(&catalog, key))
        {
            state.requests.browse(ordinal);
        }
        state.requests.dispatch(&mut session, &catalog, &mut link);
    }

    switch_mount(&mut state, &catalog, &mut session, &mut link);
    show(&mut widgets, &state);
    render(
        &mut widgets,
        &state,
        &frame,
        &catalog,
        active,
        settings.active_locale(),
        &assets,
    );
}

fn inside(frame: &GameFrame, catalog: &GameCatalog) -> bool {
    frame
        .entities
        .iter()
        .find(|entity| entity.local)
        .zip(
            frame
                .region_id
                .and_then(|id| catalog.0.region_by_id(id))
                .and_then(|region| region.stable()),
        )
        .is_some_and(|(player, stable)| {
            stable.contains(Position::new(
                player.x_cm.round() as i32,
                player.z_cm.round() as i32,
            ))
        })
}

fn active_mount<'a>(frame: &GameFrame, catalog: &'a GameCatalog) -> Option<&'a str> {
    let local = frame.entities.iter().find(|entity| entity.local)?;
    let mount = local
        .rider
        .parked
        .and_then(|(id, generation)| {
            frame
                .entities
                .iter()
                .find(|entity| (entity.id, entity.generation) == (id, generation))
        })
        .unwrap_or(local);
    let definition = catalog.0.definition_id(mount.content_ref)?;
    if definition.kind != DefinitionKind::Mount {
        return None;
    }
    let starter = catalog.0.mount();
    if starter
        .evolution()
        .iter()
        .any(|stage| stage.key() == definition.key)
    {
        Some(starter.key())
    } else {
        Some(definition.key)
    }
}

fn toggle(input: &Input, widgets: &Widgets, state: &mut StableUiState) {
    if !state.in_zone {
        state.open = false;
        return;
    }
    if !input.window.single().is_ok_and(|window| window.focused) {
        return;
    }
    if input.keys.just_pressed(KeyCode::KeyG) {
        state.open = !state.open;
    }
    if input.keys.just_pressed(KeyCode::Escape) {
        state.open = false;
    }
    if input.mouse.just_pressed(MouseButton::Left) {
        if state.open
            && widgets
                .close
                .iter()
                .any(RelativeCursorPosition::cursor_over)
        {
            state.open = false;
        } else if !state.open && widgets.prompt.0.cursor_over() {
            state.open = true;
        }
    }
}

fn clicked_control(input: &Input, widgets: &mut Widgets) -> Option<Control> {
    if !input.mouse.just_pressed(MouseButton::Left)
        || !input.window.single().is_ok_and(|window| window.focused)
    {
        return None;
    }
    widgets
        .buttons
        .iter_mut()
        .find(|(_, cursor, computed, node, _)| {
            node.display != Display::None && !computed.is_empty() && cursor.cursor_over()
        })
        .map(|(control, ..)| *control)
}

fn group<'a>(
    catalog: &'a GameCatalog,
    frame: &GameFrame,
    inspected: Option<&str>,
    view: Option<&'a tbg_world_protocol::MountCustomizationView>,
    tab: Tab,
) -> choices::Options<'a> {
    let mount = catalog.0.mount();
    let form = inspected
        .and_then(|key| ledger::preview_form(frame, catalog, key))
        .and_then(|(ordinal, _)| catalog.0.definition_id(ordinal))
        .map_or(mount.key(), |definition| definition.key);
    choices::Options::new(mount.customization(), form, view, tab)
}

fn act(control: Control, frame: &GameFrame, catalog: &GameCatalog, state: &mut StableUiState) {
    if let Control::Retry = control {
        state.requests.retry();
        return;
    }
    if state.requests.outstanding() && matches!(control, Control::Inspect(_) | Control::UseMount) {
        return;
    }
    let options = group(
        catalog,
        frame,
        state.inspected,
        state.view.as_ref(),
        state.tab,
    );
    match control {
        Control::Inspect(key) => {
            state.inspect(key);
            state.requests.clear_outcome();
        }
        Control::Tab(tab) => {
            state.tab = tab;
            state.page = 0;
            state.selection = None;
            state.compare = false;
        }
        Control::Row(index) => {
            state.selection = options.row(state.page, index);
            state.compare = false;
        }
        Control::Previous => state.page = state.page.saturating_sub(1),
        Control::Next => state.page += 1,
        Control::Compare => state.compare = !state.compare,
        Control::UseMount => state.requested_mount = state.inspected,
        Control::Apply | Control::Restore => change(control, state, frame, catalog),
        Control::Retry => {}
    }
}

fn change(control: Control, state: &mut StableUiState, frame: &GameFrame, catalog: &GameCatalog) {
    let Some(view) = state.view.as_ref() else {
        return;
    };
    let options = group(catalog, frame, state.inspected, Some(view), state.tab);
    let action = if matches!(control, Control::Restore) {
        Some(MountAction::RestoreDefaults)
    } else {
        state.selection.and_then(|choice| options.apply(choice))
    };
    if let Some(action) = action {
        state.requests.change(view, action);
        if matches!(action, MountAction::RestoreDefaults) {
            state.selection = None;
            state.compare = false;
        }
    }
}

fn switch_mount(
    state: &mut StableUiState,
    catalog: &GameCatalog,
    session: &mut Session,
    link: &mut Link,
) {
    let requested = state.requested_mount.take().filter(|_| state.in_zone);
    if state.requests.changing() {
        return;
    }
    if let Some(key) = requested
        && let Some(ordinal) = mount_ref(catalog, key)
        && let Some(connection) = link.0.as_mut()
    {
        let now = session.clock.elapsed();
        if let Some(message) = session.sync.prepare_select_mount(ordinal, now) {
            send(&mut session.sync, &catalog.0, connection, &message, now);
            state.open = false;
        }
    }
}

fn display(show: bool) -> Display {
    if show { Display::Flex } else { Display::None }
}

fn show(widgets: &mut Widgets, state: &StableUiState) {
    let prompt = display(state.in_zone && !state.open);
    let modal = display(state.open);
    if widgets.prompt.1.display != prompt {
        widgets.prompt.1.display = prompt;
    }
    if widgets.modal.display != modal {
        widgets.modal.display = modal;
    }
}

fn render(
    widgets: &mut Widgets,
    state: &StableUiState,
    frame: &GameFrame,
    catalog: &GameCatalog,
    active: Option<&str>,
    locale: i18n::Locale,
    assets: &AssetServer,
) {
    if !state.open {
        // The prompt is shared with the modal labels and still follows locale.
        for (label, mut text, _) in &mut widgets.labels {
            if let StableLabel::Fixed(key) = label {
                let value = i18n::tr(locale, *key);
                if text.0 != value {
                    text.0 = value.to_owned();
                }
            }
        }
        return;
    }
    let options = group(
        catalog,
        frame,
        state.inspected,
        state.view.as_ref(),
        state.tab,
    );
    if widgets.icon.0.0 != state.selection {
        let icon = state.selection.and_then(|choice| options.icon(choice));
        widgets.icon.2.display = display(icon.is_some());
        if let Some(icon) = icon {
            widgets.icon.1.image = assets.load(format!("ui/field-kit/{icon}.png"));
        }
        widgets.icon.0.0 = state.selection;
    }
    for (control, cursor, _, mut node, mut border) in &mut widgets.buttons {
        let show = display(choices::visible(*control, state, &options, active));
        if node.display != show {
            node.display = show;
        }
        let accent = choices::selected(*control, state, &options) || cursor.cursor_over();
        let wanted = BorderColor::all(if accent { BORDER_ACTIVE } else { BORDER_BRASS });
        if *border != wanted {
            *border = wanted;
        }
    }
    for (label, mut text, mut color) in &mut widgets.labels {
        let (value, tint) = render_label(label, state, &options, frame, catalog, active, locale);
        if text.0 != value {
            text.0 = value;
        }
        if let Some(tint) = tint
            && color.0 != tint
        {
            color.0 = tint;
        }
    }
}

fn render_label(
    label: &StableLabel,
    state: &StableUiState,
    options: &choices::Options,
    frame: &GameFrame,
    catalog: &GameCatalog,
    active: Option<&str>,
    locale: i18n::Locale,
) -> (String, Option<Color>) {
    let text = match *label {
        StableLabel::Fixed(key) => i18n::tr(locale, key).to_owned(),
        StableLabel::Control(control) => choices::caption(control, state, options, locale),
        StableLabel::MountName(key) => options.active_mount_name(key, locale),
        StableLabel::Heading => options.species(locale).unwrap_or_default().to_owned(),
        StableLabel::Experience => state.inspected.map_or_else(String::new, |key| {
            ledger::caption(frame, catalog, locale, key)
        }),
        StableLabel::Outcome => state.requests.caption(locale).to_owned(),
        StableLabel::PreviewHint => localize(
            locale,
            "Arraste para girar · Role para aproximar",
            "Drag to orbit · Scroll to zoom",
        )
        .to_owned(),
        StableLabel::Detail => {
            let (value, rarity) =
                choices::detail(state, options, locale, state.inspected == active);
            return (
                value,
                Some(rarity.map_or(TEXT_MUTED, choices::rarity_color)),
            );
        }
    };
    (text, None)
}
