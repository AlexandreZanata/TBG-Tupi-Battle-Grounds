//! Shared bilingual counter prompt, service tabs, attendant portraits and read-only catalog previews.
use super::{Handler, ServiceContext, Target, localized, previews};
use crate::frontier_ui as theme;
use crate::game::{
    GameCatalog,
    i18n::{self, Locale, UiFont},
    settings::SettingsState,
};
use crate::game::{counter_kit, life::text as life_text};
use bevy::{prelude::*, ui::RelativeCursorPosition};
use tbg_world_core::{
    Reputation,
    content::{LocalizedText, MapPlace, RanchSource, ServiceAvailability, SettlementService},
};

const INK: Color = theme::SURFACE;
const CARD: Color = theme::CARD;
const GOLD: Color = theme::GOLD;
const EDGE: Color = theme::BORDER;
const PAPER: Color = theme::IVORY;
const MUTED: Color = theme::SECONDARY;
const BARRED: Color = theme::DANGER;
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(in crate::game) enum Button {
    Prompt,
    Close,
    Tab(usize),
}
#[derive(Component)]
pub(in crate::game) struct Root;
pub(in crate::game) fn setup(mut cmd: Commands) {
    cmd.init_resource::<ServiceContext>();
    cmd.spawn((
        Root,
        GlobalZIndex(38),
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
pub(in crate::game) fn text(l: Locale, v: &LocalizedText) -> &str {
    localized(l, &v.pt_br, &v.en_us)
}
fn heading(l: Locale, p: &MapPlace) -> &str {
    localized(l, &p.pt_br, &p.en_us)
}
/// The attendant portrait for an NPC model.
pub(in crate::game) fn portrait(key: &str) -> String {
    if key.starts_with("farmer_") {
        format!("ui/settlement/{key}.png")
    } else {
        format!("ui/roster/{key}_portrait.png")
    }
}
struct Ui<'a, 'w, 's> {
    cmd: &'a mut Commands<'w, 's>,
    fonts: &'a UiFont,
    assets: &'a AssetServer,
    ranch: Option<&'a RanchSource>,
    l: Locale,
}
impl Ui<'_, '_, '_> {
    fn box_at(&mut self, parent: Entity, mut node: Node, bg: Color) -> Entity {
        node.border_radius = theme::small_radius();
        self.cmd
            .spawn((
                ChildOf(parent),
                node,
                BackgroundColor(bg),
                BorderColor::all(EDGE),
            ))
            .id()
    }
    fn row(&mut self, parent: Entity, gap: f32) -> Entity {
        self.box_at(
            parent,
            Node {
                column_gap: px(gap),
                align_items: AlignItems::Center,
                ..default()
            },
            Color::NONE,
        )
    }
    fn col(&mut self, parent: Entity, gap: f32) -> Entity {
        self.box_at(
            parent,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(gap),
                flex_shrink: 1.,
                min_width: px(0),
                ..default()
            },
            Color::NONE,
        )
    }
    fn label(&mut self, parent: Entity, value: impl Into<String>, size: f32, color: Color) {
        self.cmd.spawn((
            ChildOf(parent),
            Text::new(value),
            i18n::ui_text_font(self.fonts, size),
            TextColor(color),
        ));
    }
    fn image(&mut self, parent: Entity, path: String, w: f32, h: f32) {
        self.cmd.spawn((
            ChildOf(parent),
            ImageNode::new(self.assets.load(path)),
            Node {
                width: px(w),
                height: px(h),
                flex_shrink: 0.,
                ..default()
            },
        ));
    }
    fn button(&mut self, parent: Entity, caption: &str, button: Button, on: bool) {
        let id = self.box_at(
            parent,
            Node {
                padding: UiRect::axes(px(10), px(6)),
                border: UiRect::all(px(1)),
                align_items: AlignItems::Center,
                ..default()
            },
            if on { theme::SELECTED } else { CARD },
        );
        self.cmd
            .entity(id)
            .insert((button, RelativeCursorPosition::default()));
        if on {
            self.cmd.entity(id).insert(BorderColor::all(GOLD));
        }
        self.label(id, caption, theme::TEXT_SIZE, if on { GOLD } else { PAPER });
    }
    fn tabs(&mut self, parent: Entity, s: &SettlementService, active: usize) {
        let line = self.box_at(
            parent,
            Node {
                column_gap: px(5),
                row_gap: px(5),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            },
            Color::NONE,
        );
        for (i, cap) in s.capabilities.iter().enumerate() {
            self.button(line, text(self.l, &cap.label), Button::Tab(i), i == active);
        }
    }
    fn prompt(&mut self, root: Entity, name: &str, icon: &str, who: &str, future: bool) {
        let p = self.box_at(
            root,
            Node {
                position_type: PositionType::Absolute,
                bottom: vh(18.),
                padding: UiRect::axes(px(14), px(7)),
                column_gap: px(10),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                ..default()
            },
            INK,
        );
        self.cmd
            .entity(p)
            .insert((Button::Prompt, RelativeCursorPosition::default()));
        self.image(p, format!("ui/map_icons/{icon}.png"), 30., 30.);
        let c = self.col(p, 1.);
        self.label(c, format!("[G]  {name}"), 15., GOLD);
        if future {
            self.label(
                c,
                format!("{who}  ·  {}", localized(self.l, "Em breve", "Coming soon")),
                12.,
                MUTED,
            );
        } else {
            self.label(c, who, 12., MUTED);
        }
    }
    fn native_tabs(&mut self, root: Entity, s: &SettlementService, index: usize) {
        if s.capabilities.len() == 1 {
            return;
        }
        let parent = self.box_at(
            root,
            Node {
                position_type: PositionType::Absolute,
                top: px(64),
                padding: UiRect::all(px(7)),
                border: UiRect::all(px(1)),
                ..default()
            },
            INK,
        );
        self.tabs(parent, s, index);
    }
    /// The counter's card: a catalog preview, or why the explorer's reputation bars it.
    fn preview(
        &mut self,
        root: Entity,
        s: &SettlementService,
        p: &MapPlace,
        (tab, barred): (usize, Option<Reputation>),
    ) {
        let Some(cap) = s.capabilities.get(tab) else {
            return;
        };
        let panel = counter_kit::dialog(self.cmd, root, 690., 0.);
        let top = self.box_at(panel, counter_kit::header_node(), Color::NONE);
        let group = self.row(top, 10.);
        self.image(group, format!("ui/map_icons/{}.png", p.icon), 32., 32.);
        self.cmd.spawn((
            ChildOf(group),
            Text::new(heading(self.l, p)),
            TextFont::from_font_size(theme::TITLE_SIZE).with_font(theme::title_font(self.assets)),
            TextColor(PAPER),
        ));
        self.button(
            top,
            localized(self.l, "Fechar [Esc]", "Close [Esc]"),
            Button::Close,
            false,
        );
        let panel = counter_kit::dialog_body(self.cmd, root, panel);
        self.tabs(panel, s, tab);
        let owner = self.box_at(
            panel,
            Node {
                align_items: AlignItems::Center,
                column_gap: px(16),
                padding: UiRect::all(px(9)),
                ..default()
            },
            CARD,
        );
        self.image(owner, portrait(&s.npc.model), 64., 73.);
        let desc = self.col(owner, 4.);
        self.label(
            desc,
            format!("{}  ·  {}", s.npc.name, text(self.l, &s.npc.role)),
            15.,
            PAPER,
        );
        self.label(desc, text(self.l, &s.description), 13., MUTED);
        let status = match cap.availability {
            ServiceAvailability::Available if s.id == "resource_farm" && cap.id == "farmer" => {
                localized(self.l, "Atendimento no campo", "Service in the fields")
            }
            ServiceAvailability::Available if s.id == "grand_ranch" && cap.id == "exhibits" => {
                localized(self.l, "Nos currais", "In the pens")
            }
            ServiceAvailability::TemporarilyUnavailable => localized(
                self.l,
                "Temporariamente indisponível",
                "Temporarily unavailable",
            ),
            ServiceAvailability::Disabled => localized(self.l, "Indisponível", "Unavailable"),
            _ => localized(self.l, "Em breve", "Coming soon"),
        };
        if let Some(rep) = barred {
            self.label(panel, life_text::barred(self.l, rep), 18., BARRED);
            let why = localized(
                self.l,
                "Sua reputação na fronteira impede este atendimento. O tempo de Forasteiro ou Bandido só corre online, vivo, na fronteira e fora de combate.",
                "Your frontier reputation bars this service. Outsider or Bandit time only runs down online, alive, in the frontier and out of combat.",
            );
            self.label(panel, why, 14., PAPER);
            return;
        }
        self.label(panel, status, 18., GOLD);
        if s.id == "resource_farm" && cap.id == "farmer" {
            self.label(panel,localized(self.l,"Procure Iara, Bento ou Rosa nas áreas de trabalho para colher materiais e trocar recursos.","Meet Iara, Bento or Rosa in their work areas to gather materials and barter resources."),14.,PAPER);
            return;
        }
        self.label(panel, previews::purpose(&s.id, &cap.id, self.l), 14., PAPER);
        self.samples(panel, &s.id, &cap.id);
    }

    fn samples(&mut self, parent: Entity, service: &str, capability: &str) {
        let samples = previews::samples(service, capability, self.l, self.ranch);
        if samples.is_empty() {
            return;
        }
        self.label(
            parent,
            localized(self.l, "Referências do catálogo", "Catalog references"),
            12.,
            MUTED,
        );
        let merchandise = matches!(
            service,
            "resource_market"
                | "player_market"
                | "weapon_workshop"
                | "frontier_forge"
                | "mount_artisan"
                | "mount_stable"
                | "resource_farm"
                | "frontier_apothecary"
        ) && capability != "skins";
        let grid = self.box_at(
            parent,
            Node {
                column_gap: px(8),
                row_gap: px(8),
                flex_wrap: FlexWrap::Wrap,
                ..default()
            },
            Color::NONE,
        );
        for sample in samples {
            let card = self.box_at(
                grid,
                Node {
                    width: px(if merchandise { 192. } else { 160. }),
                    padding: UiRect::all(px(7)),
                    align_items: AlignItems::Center,
                    column_gap: px(8),
                    ..default()
                },
                CARD,
            );
            if merchandise {
                counter_kit::trade_image(self.cmd, card, self.assets, sample.image, 56., 4.);
            } else {
                self.image(card, sample.image, 30., 30.);
            }
            self.label(card, sample.title, 12., PAPER);
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::game) struct View(
    Option<tbg_world_core::RegionId>,
    Option<Target>,
    bool,
    usize,
    Locale,
    Reputation,
);
pub(in crate::game) fn paint(
    mut cmd: Commands,
    ctx: Res<ServiceContext>,
    catalog: Res<GameCatalog>,
    settings: Res<SettingsState>,
    root: Single<Entity, With<Root>>,
    fonts: Res<UiFont>,
    assets: Res<AssetServer>,
    mut previous: Local<Option<View>>,
) {
    let l = settings.active_locale();
    let view = View(ctx.region, ctx.near, ctx.open, ctx.tab, l, ctx.reputation);
    if previous.as_ref() == Some(&view) {
        return;
    }
    *previous = Some(view);
    cmd.entity(*root).despawn_related::<Children>();
    let Some(region) = ctx.region.and_then(|id| catalog.0.region_by_id(id)) else {
        return;
    };
    let mut ui = Ui {
        cmd: &mut cmd,
        fonts: &fonts,
        assets: &assets,
        ranch: region.ranch(),
        l,
    };
    match ctx.near {
        Some(Target::Farmer(n)) if !ctx.open => {
            if let Some(f) = region.farmers().get(usize::from(n - 1)) {
                ui.prompt(
                    *root,
                    &f.name,
                    "farm",
                    localized(l, "Troca de recursos", "Resource barter"),
                    false,
                );
            }
        }
        Some(Target::Building(i)) => {
            let Some(s) = region.settlement_services().get(i) else {
                return;
            };
            let Some(p) = region.settlement_place(s) else {
                return;
            };
            if !ctx.open {
                ui.prompt(
                    *root,
                    heading(l, p),
                    &p.icon,
                    &s.npc.name,
                    s.capabilities
                        .iter()
                        .all(|cap| cap.availability != ServiceAvailability::Available),
                );
            } else if ctx.handler(&catalog) == Handler::Preview {
                ui.preview(*root, s, p, (ctx.tab, None));
            } else if ctx.handler(&catalog) == Handler::Restricted {
                ui.preview(*root, s, p, (ctx.tab, Some(ctx.reputation)));
            } else {
                ui.native_tabs(*root, s, ctx.tab);
            }
        }
        _ => {}
    }
}
