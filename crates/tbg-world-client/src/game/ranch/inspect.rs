//! Exhibit inspection (ADR-0051 RANCH-A4): a viewing volume at each slot's inspection point,
//! apart from combat targeting, opens a read-only card about the animal behind the fence. It
//! never selects, targets or buys anything; trade opens with the commercial stage.

use bevy::prelude::*;
use tbg_world_core::content::{Diet, ExhibitFamily, ExhibitState, PenPurpose, PenStatus};

use super::{Ranch, explorer, site::Exhibit};
use crate::frontier_ui as theme;
use crate::game::{
    ClientStatus, GameFrame,
    city::ServiceContext,
    counter_kit::{self, Ui},
    hud::ControlsHelpOpen,
    hunter_bag::{HunterBagState, tr},
    i18n::{Locale, UiFont},
    map::TacticalMap,
    roster::RosterState,
    settings::SettingsState,
};

/// Radius of the viewing volume around an inspection point.
const VIEW_RADIUS_M: f32 = 2.2;

#[derive(Resource, Default)]
pub(in crate::game) struct Inspection {
    /// The exhibit whose viewing volume holds the explorer.
    near: Option<usize>,
    open: bool,
}

#[derive(Component)]
pub(in crate::game) struct InspectionRoot;

pub(in crate::game) fn setup(mut cmd: Commands) {
    cmd.init_resource::<Inspection>();
    cmd.spawn((
        InspectionRoot,
        GlobalZIndex(37),
        bevy::ui::FocusPolicy::Pass,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
    ));
}

/// The viewing volume the explorer stands in, nearest first.
fn volume(exhibits: &[Exhibit], at: Vec2) -> Option<usize> {
    exhibits
        .iter()
        .enumerate()
        .map(|(i, e)| (e.inspect.distance(at), i))
        .filter(|(d, _)| *d <= VIEW_RADIUS_M)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i)| i)
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn route(
    frame: Res<GameFrame>,
    ranch: Res<Ranch>,
    keys: Res<ButtonInput<KeyCode>>,
    counter: Res<ServiceContext>,
    map: Res<TacticalMap>,
    settings: Res<SettingsState>,
    bag: Res<HunterBagState>,
    roster: Res<RosterState>,
    help: Res<ControlsHelpOpen>,
    mut state: ResMut<Inspection>,
) {
    let free = frame.status == ClientStatus::Active
        && !counter.engaged()
        && !map.captures_input()
        && !settings.open
        && !bag.open
        && !roster.open
        && !help.0;
    let near = ranch
        .site
        .as_ref()
        .zip(explorer(&frame))
        .filter(|_| free)
        .and_then(|(site, at)| volume(&site.exhibits, at));
    if near != state.near {
        state.near = near;
        state.open = false;
    }
    if near.is_none() {
        return;
    }
    if keys.just_pressed(KeyCode::KeyG) {
        state.open = !state.open;
    } else if state.open && keys.just_pressed(KeyCode::Escape) {
        state.open = false;
    }
}

/// The family's display name, shared with the ranch counter's preview.
pub(in crate::game) fn family_name(l: Locale, family: ExhibitFamily) -> &'static str {
    match family {
        ExhibitFamily::Raptor => "Raptor",
        ExhibitFamily::Carnotaurus => tr(l, "Carnotauro", "Carnotaurus"),
        ExhibitFamily::Ankylosaurus => tr(l, "Anquilossauro", "Ankylosaurus"),
        ExhibitFamily::Parasaurolophus => tr(l, "Parassaurolofo", "Parasaurolophus"),
        ExhibitFamily::Triceratops => tr(l, "Tricerátops", "Triceratops"),
    }
}

fn state_name(l: Locale, state: ExhibitState) -> &'static str {
    match state {
        ExhibitState::Occupied => tr(l, "Ocupado", "Occupied"),
        ExhibitState::Available => tr(l, "Disponível", "Available"),
        ExhibitState::Sold => tr(l, "Vendido", "Sold"),
        ExhibitState::AwaitingRestock => tr(l, "Aguardando reposição", "Awaiting restock"),
    }
}

fn pen_line(l: Locale, e: &Exhibit) -> String {
    let purpose = match e.purpose {
        PenPurpose::Exhibit => tr(l, "Exposição", "Exhibit"),
        PenPurpose::Training => tr(l, "Treinamento", "Training"),
        PenPurpose::Recovery => tr(l, "Recuperação", "Recovery"),
        PenPurpose::Breeding => tr(l, "Criação", "Breeding"),
    };
    let diet = match e.family.diet() {
        Diet::Predator => tr(l, "Predador", "Predator"),
        Diet::Herbivore => tr(l, "Herbívoro", "Herbivore"),
    };
    format!("{}: {purpose}  ·  {diet}", tr(l, "Curral", "Pen"))
}

fn note(l: Locale, e: &Exhibit) -> &'static str {
    match (e.status, e.purpose) {
        (PenStatus::Prepared, _) => tr(
            l,
            "Curral preparado. Esta espécie ainda não tem suporte de montaria e não está à venda.",
            "Prepared pen. This species has no mount support yet and is not for sale.",
        ),
        (_, PenPurpose::Training) => tr(
            l,
            "Um raptor em treinamento com o domador do criatório.",
            "A raptor in training with the ranch tamer.",
        ),
        (_, PenPurpose::Recovery) => tr(
            l,
            "Um raptor em recuperação aos cuidados da veterinária.",
            "A raptor recovering in the veterinarian's care.",
        ),
        _ => tr(
            l,
            "Exemplar representativo da espécie. A comercialização de montarias abrirá em uma próxima etapa.",
            "A representative of its species. Mount trade will open in a later stage.",
        ),
    }
}

fn icon(e: &Exhibit) -> String {
    match (e.status, e.family) {
        (PenStatus::Prepared, _) => "ui/map_icons/grand_ranch.png".into(),
        (_, ExhibitFamily::Carnotaurus) => "ui/icons/carnotaurus_forest.png".into(),
        (_, ExhibitFamily::Ankylosaurus) => "ui/icons/ankylosaurus_moss.png".into(),
        _ => "ui/icons/raptor_forest.png".into(),
    }
}

fn prompt(ui: &mut Ui, root: Entity, e: &Exhibit) {
    let l = ui.l;
    let node = Node {
        position_type: PositionType::Absolute,
        bottom: vh(18.),
        padding: UiRect::axes(px(14), px(7)),
        column_gap: px(10),
        align_items: AlignItems::Center,
        border: UiRect::all(px(1)),
        ..default()
    };
    let p = ui.node(root, node, theme::SURFACE);
    ui.image(p, icon(e), 30.);
    let c = ui.col(p, 1., Val::Auto);
    let caption = tr(l, "Observar exemplar", "Inspect animal");
    ui.label(c, format!("[G]  {caption}"), 15., theme::GOLD);
    ui.label(c, family_name(l, e.family), 12., theme::SECONDARY);
}

fn card(ui: &mut Ui, root: Entity, e: &Exhibit) {
    let l = ui.l;
    let panel = counter_kit::dialog(ui.cmd, root, 520., 0.);
    let top = ui.header(panel);
    let group = ui.row(top, 10.);
    ui.image(group, icon(e), 40.);
    ui.title(group, family_name(l, e.family));
    ui.label(
        top,
        tr(l, "Fechar [Esc]", "Close [Esc]"),
        theme::TEXT_SIZE,
        theme::SECONDARY,
    );
    ui.label(panel, pen_line(l, e), 15., theme::IVORY);
    let slot = format!("{}: {}", tr(l, "Baia", "Slot"), e.key);
    ui.label(panel, slot, 13., theme::SECONDARY);
    let state = ExhibitState::before_commerce(e.status);
    ui.label(panel, state_name(l, state), 18., theme::GOLD);
    ui.label(panel, note(l, e), 14., theme::IVORY);
}

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn paint(
    mut cmd: Commands,
    state: Res<Inspection>,
    ranch: Res<Ranch>,
    settings: Res<SettingsState>,
    root: Single<Entity, With<InspectionRoot>>,
    fonts: Res<UiFont>,
    assets: Res<AssetServer>,
    mut previous: Local<Option<(Option<usize>, bool, Locale)>>,
) {
    let l = settings.active_locale();
    let view = (state.near, state.open, l);
    if *previous == Some(view) {
        return;
    }
    *previous = Some(view);
    cmd.entity(*root).despawn_related::<Children>();
    let Some(e) = state
        .near
        .and_then(|i| ranch.site.as_ref()?.exhibits.get(i))
    else {
        return;
    };
    let mut ui = Ui {
        cmd: &mut cmd,
        font: &fonts,
        assets: &assets,
        l,
    };
    if state.open {
        card(&mut ui, *root, e);
    } else {
        prompt(&mut ui, *root, e);
    }
}
