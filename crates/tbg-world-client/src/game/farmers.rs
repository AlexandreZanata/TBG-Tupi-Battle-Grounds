//! Show a nearby farm worker's quote and submit material exchanges through the live game session.
use super::{
    GameCatalog, GameFrame, Link, Session,
    counter_kit::trade_image,
    hunter_bag::item_icon,
    i18n::{self, Locale},
    send,
    settings::SettingsState,
};
use crate::frontier_ui as theme;
use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_core::{
    Position,
    content::{DefinitionKind, FARMER_IDS},
};
use tbg_world_protocol::FarmNotice;

#[derive(Component)]
pub(super) struct FarmPanel;
#[derive(Component)]
pub(super) enum Caption {
    Name,
    Offer,
    Inventory,
    Status,
    Trade,
    Gather,
}
#[derive(Component)]
pub(super) struct Choice(u8);

const MATERIALS: [&str; 3] = ["plant_fiber", "wood", "healing_herb"];

#[derive(Component)]
pub(super) struct TradeMaterial {
    received: bool,
    material: usize,
}

#[derive(Resource, Default)]
pub(super) struct InteractionState {
    near: Option<u8>,
    pub(super) open: bool,
    last_request: Option<f64>,
}

pub(super) fn setup(mut commands: Commands, assets: Res<AssetServer>, font: Res<i18n::UiFont>) {
    commands.init_resource::<InteractionState>();
    let panel = commands
        .spawn((
            FarmPanel,
            super::map::GameplayHud,
            GlobalZIndex(28),
            Node {
                position_type: PositionType::Absolute,
                right: px(22),
                bottom: px(104),
                width: px(338),
                flex_direction: FlexDirection::Column,
                row_gap: px(7),
                padding: UiRect::all(px(13)),
                border: UiRect::all(px(1)),
                border_radius: theme::radius(),
                display: Display::None,
                ..default()
            },
            BackgroundColor(theme::SURFACE),
            BorderColor::all(theme::BRONZE),
        ))
        .id();
    commands.spawn((
        Caption::Name,
        Text::new(""),
        TextFont::from_font_size(23.).with_font(theme::title_font(&assets)),
        TextColor(theme::IVORY),
        ChildOf(panel),
    ));
    setup_offer(&mut commands, &assets, &font, panel);
    for (cap, size, tint) in [
        (Caption::Inventory, 13., theme::IVORY),
        (Caption::Status, 12., theme::SECONDARY),
    ] {
        commands.spawn((
            cap,
            Text::new(""),
            i18n::ui_text_font(&font, size),
            TextColor(tint),
            ChildOf(panel),
        ));
    }
    for (op, cap) in [(1, Caption::Trade), (2, Caption::Gather)] {
        let button = commands
            .spawn((
                RelativeCursorPosition::default(),
                Choice(op),
                ChildOf(panel),
                Node {
                    min_height: px(31),
                    padding: UiRect::axes(px(10), px(4)),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    border_radius: theme::small_radius(),
                    ..default()
                },
                BackgroundColor(theme::CARD),
                BorderColor::all(theme::BRONZE),
            ))
            .id();
        commands.spawn((
            cap,
            Text::new(""),
            i18n::ui_text_font(&font, theme::TEXT_SIZE),
            TextColor(theme::IVORY),
            ChildOf(button),
        ));
    }
}

fn setup_offer(cmd: &mut Commands, assets: &AssetServer, font: &i18n::UiFont, panel: Entity) {
    let row = cmd
        .spawn((
            Node {
                width: percent(100),
                column_gap: px(10),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    let path = item_icon(MATERIALS[0]);
    let take = trade_image(cmd, row, assets, path, 62., 4.);
    cmd.entity(take).insert(TradeMaterial {
        received: false,
        material: 0,
    });
    cmd.spawn((
        Caption::Offer,
        Text::new(""),
        TextLayout::justify(Justify::Center),
        i18n::ui_text_font(font, 14.),
        TextColor(theme::IVORY),
        ChildOf(row),
    ));
    let give = trade_image(cmd, row, assets, path, 62., 4.);
    cmd.entity(give).insert(TradeMaterial {
        received: true,
        material: 0,
    });
}

pub(super) fn nearby(frame: &GameFrame, catalog: &GameCatalog) -> Option<(f32, u8)> {
    let own = frame.entities.iter().find(|e| e.local && e.hp > 0)?;
    let region = frame.region_id.and_then(|id| catalog.0.region_by_id(id))?;
    frame
        .entities
        .iter()
        .filter_map(|e| {
            let id = catalog.0.definition_id(e.content_ref)?;
            if id.kind != DefinitionKind::Farmer {
                return None;
            }
            let d = (e.x_cm - own.x_cm).powi(2) + (e.z_cm - own.z_cm).powi(2);
            let p = Position::new(own.x_cm as i32, own.z_cm as i32);
            let q = Position::new(e.x_cm as i32, e.z_cm as i32);
            (d <= 350. * 350. && region.clear_attack_line(p, q))
                .then(|| {
                    FARMER_IDS
                        .iter()
                        .position(|k| *k == id.key)
                        .map(|n| (d, n as u8 + 1))
                })
                .flatten()
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

pub(super) fn hit_worker(frame: &GameFrame, catalog: &GameCatalog, n: u8, p: Position) -> bool {
    let Some(id) = n
        .checked_sub(1)
        .and_then(|n| FARMER_IDS.get(usize::from(n)))
    else {
        return false;
    };
    frame.entities.iter().any(|e| {
        catalog
            .0
            .definition_id(e.content_ref)
            .is_some_and(|d| d.kind == DefinitionKind::Farmer && d.key == *id)
            && (p.x_cm as f32 - e.x_cm).hypot(p.z_cm as f32 - e.z_cm) <= 140.
    })
}
struct Copy {
    role: &'static str,
    task: &'static str,
    material: [&'static str; 3],
    bag: &'static str,
    stock: &'static str,
    trade: &'static str,
    gather: &'static str,
    status: [&'static str; 6],
}
fn labels(pt: bool, id: usize) -> Copy {
    if pt {
        Copy {
            role: ["Cultivadora", "Almoxarife", "Carroceira"][id],
            task: [
                "Trabalha nos canteiros",
                "Separa as ervas na despensa",
                "Transporta madeira para a fazenda",
            ][id],
            material: ["Fibra", "Madeira", "Erva"],
            bag: "Sua bolsa",
            stock: "Em estoque",
            trade: "Trocar",
            gather: "Ajudar na colheita  ·  +2 fibras",
            status: [
                "",
                "Troca concluída.",
                "Colheita entregue.",
                "Estoque atualizado. Confira a oferta.",
                "Itens ou espaço insuficientes.",
                "Aguarde o próximo feixe (20 s).",
            ],
        }
    } else {
        Copy {
            role: ["Grower", "Storekeeper", "Carter"][id],
            task: [
                "Tends the growing beds",
                "Sorts herbs in the storehouse",
                "Hauls timber to the farm",
            ][id],
            material: ["Fiber", "Wood", "Herb"],
            bag: "Your bag",
            stock: "In stock",
            trade: "Exchange",
            gather: "Help harvest  ·  +2 fiber",
            status: [
                "",
                "Exchange completed.",
                "Harvest delivered.",
                "Stock updated. Review the offer.",
                "Insufficient items or capacity.",
                "Wait for the next bundle (20 s).",
            ],
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(super) fn update(
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    city: Res<super::city::ServiceContext>,
    mouse: Res<ButtonInput<MouseButton>>,
    time: Res<Time>,
    assets: Res<AssetServer>,
    mut state: ResMut<InteractionState>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    mut panel: Single<&mut Node, (With<FarmPanel>, Without<Choice>)>,
    mut buttons: Query<(&Choice, &RelativeCursorPosition, &mut Node), Without<FarmPanel>>,
    mut text: Query<(&Caption, &mut Text)>,
    mut thumbnails: Query<(&mut TradeMaterial, &mut ImageNode)>,
) {
    let near = city.farmer();
    if state.near != near {
        state.near = near;
        state.last_request = None;
        session.sync.farm = None;
    }
    let open = matches!(city.handler(&catalog), super::city::Handler::Farmer(_));
    if state.open != open {
        state.open = open;
    }
    let Some(id) = near.filter(|_| state.open) else {
        if panel.display != Display::None {
            panel.display = Display::None;
        }
        return;
    };
    let Some(role) = catalog
        .0
        .region("capital")
        .and_then(|r| r.farmers().get(usize::from(id - 1)))
    else {
        return;
    };
    if panel.display != Display::Flex {
        panel.display = Display::Flex;
    }
    for (mut current, mut image) in &mut thumbnails {
        let material = usize::from(if current.received {
            role.give[0]
        } else {
            role.take[0]
        });
        if current.material != material {
            current.material = material;
            image.image = assets.load(item_icon(MATERIALS[material]));
        }
    }
    let now = time.elapsed_secs_f64();
    let snapshot = session.sync.farm.filter(|n| n.farmer == id);
    let pt = settings.active_locale() == Locale::PtBr;
    let c = labels(pt, usize::from(id - 1));
    let busy = state.last_request.is_some_and(|t| now - t < 0.6);
    let clicked = buttons
        .iter()
        .find(|(_, cursor, node)| {
            mouse.just_pressed(MouseButton::Left)
                && node.display != Display::None
                && cursor.cursor_over()
        })
        .map(|(b, _, _)| b.0);
    let mut operation = None;
    if !busy && let Some(op) = clicked {
        operation = snapshot.map(|_| op);
    }
    if state.open && snapshot.is_none() && !busy {
        operation = Some(0);
    }
    if let Some(op) = operation
        && let Some(conn) = link.0.as_mut()
    {
        let at = session.clock.elapsed();
        if let Some(msg) = session
            .sync
            .prepare_farm(id, op, snapshot.map_or(0, |n| n.revision), at)
        {
            send(&mut session.sync, &catalog.0, conn, &msg, at);
            state.last_request = Some(now);
        }
    }
    for (b, _, mut node) in &mut buttons {
        node.display = if b.0 == 2 && (id != 1 || !state.open || snapshot.is_none()) {
            Display::None
        } else {
            Display::Flex
        };
    }
    let details = state.open.then_some(snapshot).flatten();
    for (key, mut label) in &mut text {
        let value = match key {
            Caption::Name => format!("{}  ·  {}", role.name, c.role),
            Caption::Offer => {
                if state.open {
                    format!(
                        "{} × {}  →  {} × {}",
                        c.material[role.take[0] as usize],
                        role.take[1],
                        c.material[role.give[0] as usize],
                        role.give[1]
                    )
                } else {
                    c.task.into()
                }
            }
            Caption::Inventory => details.map_or_else(String::new, |n| {
                format!(
                    "{}  ·  {} × {}  ·  {} × {}  ·  {} × {}\n{}  ·  {} × {}",
                    c.bag,
                    c.material[0],
                    n.bag[0],
                    c.material[1],
                    n.bag[1],
                    c.material[2],
                    n.bag[2],
                    c.stock,
                    c.material[role.give[0] as usize],
                    n.stock[role.give[0] as usize]
                )
            }),
            Caption::Status => details
                .map_or("", |FarmNotice { result, .. }| c.status[result as usize])
                .into(),
            Caption::Trade => if !state.open {
                if pt { "Conversar   [E]" } else { "Talk   [E]" }
            } else {
                c.trade
            }
            .into(),
            Caption::Gather => c.gather.into(),
        };
        if label.0 != value {
            label.0 = value;
        }
    }
}
