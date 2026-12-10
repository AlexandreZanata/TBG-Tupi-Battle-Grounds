//! Exhibit inspection (ADR-0051 RANCH-A4, ADR-0052): a viewing volume at each slot's inspection
//! point, apart from combat targeting, opens a read-only card about the animal behind the
//! fence: the listed individual's registry, genes, stats and price from the public board, kept
//! current while it is open, or the empty slot's restock wait. It never selects, targets or
//! buys anything; purchases happen at the counter.

use bevy::prelude::*;
use tbg_world_core::content::{Catalog, Diet, ExhibitFamily, ExhibitState, PenPurpose, PenStatus};

use super::{Ranch, explorer, site::Exhibit, stock};
use crate::frontier_ui as theme;
use crate::game::{
    ClientStatus, GameCatalog, GameFrame,
    city::ServiceContext,
    counter_kit::{self, Ui},
    hud::ControlsHelpOpen,
    hunter_bag::{HunterBagState, tr},
    i18n::{Locale, UiFont},
    map::TacticalMap,
    roster::RosterState,
    settings::SettingsState,
};
use tbg_world_protocol::{RanchBoard, RanchOffer};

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
        ExhibitFamily::Tyrannosaurus => tr(l, "Tiranossauro Rex", "Tyrannosaurus Rex"),
        ExhibitFamily::Brontosaurus => tr(l, "Brontossauro", "Brontosaurus"),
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
            "Um animal de trabalho do criatório; não está à venda.",
            "One of the ranch's working animals; not for sale.",
        ),
    }
}

pub(in crate::game) fn family_portrait(family: ExhibitFamily) -> &'static str {
    match family {
        ExhibitFamily::Raptor => "ui/icons/raptor_forest.png",
        ExhibitFamily::Carnotaurus => "ui/icons/carnotaurus_forest.png",
        ExhibitFamily::Ankylosaurus => "ui/icons/ankylosaurus_moss.png",
        ExhibitFamily::Parasaurolophus => "ui/icons/parasaurolophus_young.png",
        ExhibitFamily::Triceratops => "ui/icons/triceratops_young.png",
        ExhibitFamily::Tyrannosaurus => "ui/icons/tyrannosaurus_mount.png",
        ExhibitFamily::Brontosaurus => "ui/icons/brontosaurus_mount.png",
    }
}

fn icon(catalog: &Catalog, e: &Exhibit, offer: Option<&RanchOffer>) -> &'static str {
    if let Some(offer) = offer {
        stock::offer_icon(catalog, offer)
    } else if e.status == PenStatus::Prepared {
        "ui/map_icons/grand_ranch.png"
    } else {
        family_portrait(e.family)
    }
}

fn prompt(ui: &mut Ui, root: Entity, e: &Exhibit, catalog: &Catalog, offer: Option<&RanchOffer>) {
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
    ui.image(p, icon(catalog, e, offer), 30.);
    let c = ui.col(p, 1., Val::Auto);
    let caption = tr(l, "Observar exemplar", "Inspect animal");
    ui.label(c, format!("[G]  {caption}"), 15., theme::GOLD);
    let subtitle = match offer {
        Some(o) => format!("{}  ·  Nº {}", stock::offer_name(l, catalog, o), o.instance),
        None if e.stocked => format!(
            "{}  ·  {}",
            family_name(l, e.family),
            tr(l, "baia vazia", "empty slot")
        ),
        None => family_name(l, e.family).to_owned(),
    };
    ui.label(c, subtitle, 12., theme::SECONDARY);
}

/// The price line in every payment the counter accepts.
fn price_line(l: Locale, o: &RanchOffer) -> String {
    let bundles = tr(l, "lotes de ração", "feed bundles");
    format!(
        "{} {} TC  ·  {} {} {bundles}  ·  {} {} {bundles} + {} TC",
        tr(l, "Preço", "Price"),
        o.price,
        tr(l, "ou", "or"),
        o.units,
        tr(l, "ou", "or"),
        o.mixed_units,
        o.mixed_coins
    )
}

/// A slot of an open exhibit pen: the listed individual on sale, or the wait for the next.
fn stocked_card(ui: &mut Ui, panel: Entity, e: &Exhibit, board: Option<&RanchBoard>, waited: f32) {
    let l = ui.l;
    let Some(board) = board else {
        let reading = tr(
            l,
            "Consultando o estoque do criatório…",
            "Reading the ranch's stock…",
        );
        ui.label(panel, reading, 14., theme::IVORY);
        return;
    };
    let Some(offer) = stock::in_slot(board, &e.key) else {
        let state = state_name(l, ExhibitState::AwaitingRestock);
        ui.label(panel, state, 18., theme::GOLD);
        let family = board.families.iter().find(|f| f.key == e.family.key());
        if let Some(f) = family {
            let left = f.restock_in_s.saturating_sub(waited as u32);
            let line = format!(
                "{} ~{}",
                tr(l, "Próxima reposição em", "Next restock in"),
                stock::wait(left)
            );
            ui.label(panel, line, 14., theme::IVORY);
        }
        let note = tr(
            l,
            "O próximo animal da espécie ocupará esta baia.",
            "The species' next animal will stand in this slot.",
        );
        ui.label(panel, note, 13., theme::SECONDARY);
        return;
    };
    let registry = format!(
        "{} Nº {}  ·  {} {}",
        tr(l, "Registro", "Registry"),
        offer.instance,
        tr(l, "Baia", "Slot"),
        e.key
    );
    ui.label(panel, registry, 13., theme::SECONDARY);
    stock::sheet(ui, panel, offer, None);
    ui.label(panel, price_line(l, offer), 14., theme::GOLD);
    let saddle = if stock::family_of(board, offer).is_some_and(|f| f.saddle_included) {
        tr(l, "Sela incluída.", "Saddle included.")
    } else {
        tr(l, "Vendido sem sela.", "Sold without a saddle.")
    };
    let buy = tr(
        l,
        "Compre com Tainá no balcão do criatório.",
        "Buy it from Tainá at the ranch counter.",
    );
    ui.label(panel, format!("{saddle} {buy}"), 13., theme::IVORY);
}

fn card(
    ui: &mut Ui,
    root: Entity,
    e: &Exhibit,
    catalog: &Catalog,
    board: Option<&RanchBoard>,
    waited: f32,
) {
    let l = ui.l;
    let offer = board
        .and_then(|b| stock::in_slot(b, &e.key))
        .filter(|_| e.stocked);
    let panel = counter_kit::dialog(ui.cmd, root, 560., 0.);
    let top = ui.header(panel);
    let group = ui.row(top, 10.);
    ui.image(group, icon(catalog, e, offer), 40.);
    let title = offer.map_or_else(
        || family_name(l, e.family).to_owned(),
        |o| stock::offer_name(l, catalog, o),
    );
    ui.title(group, title);
    ui.label(
        top,
        tr(l, "Fechar [Esc]", "Close [Esc]"),
        theme::TEXT_SIZE,
        theme::SECONDARY,
    );
    ui.label(panel, pen_line(l, e), 15., theme::IVORY);
    if e.stocked {
        stocked_card(ui, panel, e, board, waited);
        return;
    }
    let slot = format!("{}: {}", tr(l, "Baia", "Slot"), e.key);
    ui.label(panel, slot, 13., theme::SECONDARY);
    let state = ExhibitState::before_commerce(e.status);
    ui.label(panel, state_name(l, state), 18., theme::GOLD);
    ui.label(panel, note(l, e), 14., theme::IVORY);
}

/// What the card shows: the slot, open or not, the language, the board revision and the
/// half-minute of the restock wait.
type Painted = (Option<usize>, bool, Locale, u64, u32);

#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn paint(
    mut cmd: Commands,
    state: Res<Inspection>,
    ranch: Res<Ranch>,
    frame: Res<GameFrame>,
    game: Res<GameCatalog>,
    time: Res<Time>,
    settings: Res<SettingsState>,
    root: Single<Entity, With<InspectionRoot>>,
    fonts: Res<UiFont>,
    assets: Res<AssetServer>,
    mut previous: Local<Option<Painted>>,
    mut seen: Local<(u64, f32)>,
) {
    let l = settings.active_locale();
    let board = frame.ranch_board.as_deref();
    let revision = board.map_or(0, |b| b.revision);
    let now = time.elapsed_secs();
    if seen.0 != revision {
        *seen = (revision, now);
    }
    // The announced wait counts down from when this board arrived.
    let waited = now - seen.1;
    let view = (state.near, state.open, l, revision, (waited / 30.0) as u32);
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
    let offer = board
        .and_then(|b| stock::in_slot(b, &e.key))
        .filter(|_| e.stocked);
    if state.open {
        card(&mut ui, *root, e, &game.0, board, waited);
    } else {
        prompt(&mut ui, *root, e, &game.0, offer);
    }
}
