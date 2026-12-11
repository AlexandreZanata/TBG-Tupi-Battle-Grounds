//! Responsive launcher stage, home navigation, settings and panel transitions.

use super::{
    Choice, LauncherOptions,
    account::wording as w,
    account_view,
    api::Requests,
    components::*,
    form::{Form, LOOKS, Notice, Page},
    labels,
    onboarding::{
        self,
        creator::{self, CreatorMode, Tab},
    },
};
use crate::menu_scene::IllustratedLogin;
use crate::{
    frontier_ui::{self, DEEP, SURFACE, TITLE_SIZE},
    game::{
        i18n::{Locale, UiFont},
        settings::SettingsState,
    },
};
use bevy::{
    input::mouse::{MouseScrollUnit, MouseWheel},
    prelude::*,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};

#[derive(Component)]
pub(super) struct Root;
#[derive(Component)]
pub(super) struct Panel;
#[derive(Component)]
pub(super) struct PanelBody;
#[derive(Component)]
pub(super) struct Entrance(f32);
#[derive(Component)]
pub(super) struct Loading;
#[derive(Resource)]
pub(super) struct Version(String);

pub(super) fn setup(mut c: Commands, assets: Res<AssetServer>, options: Res<LauncherOptions>) {
    c.insert_resource(UiFont(assets.load("ui/fonts/ui_sans.ttf")));
    if options.asset_root.join(IllustratedLogin::IMAGE).is_file() {
        c.insert_resource(IllustratedLogin);
    }
    let version = tbg_origins_updater::Installation::detect()
        .map(|i| i.version.to_string())
        .unwrap_or_else(|_| {
            include_str!("../../../../packaging/build/release-version")
                .trim()
                .to_owned()
        });
    c.insert_resource(Version(version));
}

pub(super) fn resize(window: Single<&Window, With<PrimaryWindow>>, mut scale: ResMut<UiScale>) {
    let factor = (window.width() / 1280.)
        .min(window.height() / 720.)
        .clamp(0.76, 3.);
    if scale.0 != factor {
        scale.0 = factor;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn rebuild(
    mut c: Commands,
    assets: Res<AssetServer>,
    settings: Res<SettingsState>,
    form: Res<Form>,
    requests: Res<Requests>,
    opts: Res<LauncherOptions>,
    font: Res<UiFont>,
    version: Res<Version>,
    illustration: Option<Res<IllustratedLogin>>,
    old: Query<Entity, With<Root>>,
    old_body: Query<&ScrollPosition, With<PanelBody>>,
    mut previous: Local<Option<(u64, Locale, bool, Page, Tab)>>,
) {
    let l = settings.active_locale();
    let tab = form.onboarding.creator.tab;
    let state = (form.version, l, requests.busy(), form.page, tab);
    if *previous == Some(state) {
        return;
    }
    let entrance = previous.is_none_or(|p| p.3 != form.page || p.1 != l);
    // A new creator tab starts at its top, without the panel's entrance motion.
    let fresh = entrance || previous.is_some_and(|p| p.4 != tab);
    *previous = Some(state);
    let mut scroll = ScrollPosition::default();
    if !fresh && let Ok(position) = old_body.single() {
        scroll.y = position.y;
    }
    let illustrated = illustration.is_some();
    let centered = illustrated && form.preview_appearance().is_none();
    // The approved cover is shown bare (registration adds its own shade), so the
    // panel-side darkening only lies over the frontier scenery.
    let cover = illustrated && (centered || form.is_registration());
    for root in &old {
        c.entity(root).despawn();
    }
    let root = c
        .spawn((
            Root,
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: if centered {
                    JustifyContent::Center
                } else {
                    JustifyContent::FlexEnd
                },
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .id();
    if !cover {
        c.entity(root)
            .insert(BackgroundGradient::from(LinearGradient::to_right(vec![
                ColorStop::auto(Color::NONE),
                ColorStop::auto(DEEP.with_alpha(0.15)),
                ColorStop::auto(DEEP.with_alpha(0.82)),
            ])));
    }
    let home = form.page == Page::Home;
    if !illustrated {
        c.spawn((
            ImageNode::new(assets.load("branding/logo_menu.png")),
            Node {
                position_type: PositionType::Absolute,
                top: percent(5),
                left: percent(5),
                width: percent(23),
                max_width: px(285),
                aspect_ratio: Some(720. / 335.),
                ..default()
            },
            ChildOf(root),
        ));
    }
    let panel = c
        .spawn((
            Panel,
            Node {
                width: percent(if home { 36. } else { 44. }),
                max_width: px(if home { 440. } else { 590. }),
                max_height: percent(if form.is_registration() { 88. } else { 83. }),
                min_width: px(if home { 270. } else { 328. }),
                margin: UiRect {
                    right: percent(if centered { 0. } else { 5. }),
                    bottom: px(44),
                    ..default()
                },
                padding: UiRect::all(px(if home { 26. } else { 22. })),
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::radius(),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(SURFACE),
            BorderColor::all(EDGE),
            BoxShadow::new(DEEP.with_alpha(0.64), px(0), px(8), px(0), px(22)),
            ChildOf(root),
        ))
        .id();
    if entrance {
        c.entity(panel).insert(Entrance(0.));
    }
    let (title, hint) = match (form.page, form.onboarding.creator.mode) {
        (Page::OnboardExplorer, CreatorMode::LegacyOnce) => labels::customization(l),
        (page, _) => (labels::title(page, l), labels::hint(page, l)),
    };
    panel_heading(&mut c, panel, title, hint, &font, &assets);
    divider(&mut c, panel);
    request_status(&mut c, panel, &form, l, requests.busy(), &font);
    if form.page == Page::OnboardExplorer {
        creator::view::tabs(&mut c, panel, &form, l, &font);
        creator::view::toolbar(&mut c, root, &form, l, &font);
    }
    let body = c
        .spawn((
            PanelBody,
            Node {
                width: percent(100),
                min_height: px(0),
                margin: UiRect::top(px(6)),
                flex_direction: FlexDirection::Column,
                row_gap: px(if home { 8 } else { 6 }),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            scroll,
            RelativeCursorPosition::default(),
            ChildOf(panel),
        ))
        .id();
    match form.page {
        Page::Home => home_actions(&mut c, body, l, &font, &assets),
        Page::Settings => preferences(&mut c, body, l, &settings, &opts, &font),
        page if page.onboarding() => {
            onboarding::view::draw(&mut c, body, &form, l, &font, requests.busy(), &assets)
        }
        _ => account_view::account(&mut c, body, &form, l, &font),
    }
    if form.page == Page::Session {
        creator::view::customize_entry(&mut c, body, &form, l, &font);
    }
    footer(&mut c, root, l, &settings, &form, &version.0, &font);
}

fn panel_heading(
    c: &mut Commands,
    panel: Entity,
    title: &str,
    hint: &str,
    font: &UiFont,
    assets: &AssetServer,
) {
    c.spawn((
        Text::new(title),
        TextFont::from_font_size(TITLE_SIZE).with_font(frontier_ui::title_font(assets)),
        TextColor(INK),
        Node {
            flex_shrink: 0.,
            ..default()
        },
        ChildOf(panel),
    ));
    if !hint.is_empty() {
        let text = label(c, panel, hint, 15., MUTED, font);
        c.entity(text).insert(Node {
            margin: UiRect::vertical(px(6)),
            flex_shrink: 0.,
            ..default()
        });
    }
}

fn request_status(
    c: &mut Commands,
    panel: Entity,
    form: &Form,
    l: Locale,
    busy: bool,
    font: &UiFont,
) {
    let msg = if busy {
        w(l, "Contacting the server…", "Acessando o servidor…").to_owned()
    } else if let Notice::System(_, error) = form.notice {
        let reason = labels::system_reason(error, l);
        format!("{}\n{reason}", labels::notice(form.notice, l))
    } else {
        labels::notice(form.notice, l).to_owned()
    };
    if !msg.is_empty() {
        let color = match form.notice {
            _ if busy => GOLD,
            Notice::Failure(_)
            | Notice::System(..)
            | Notice::ConfirmFirst
            | Notice::Expired
            | Notice::BadImport
            | Notice::Refused => DANGER,
            Notice::Saved
            | Notice::IdentitySaved
            | Notice::Verified
            | Notice::Reset
            | Notice::Imported => SUCCESS,
            _ => GOLD,
        };
        notice(c, panel, &msg, color, font);
    }
    if busy {
        let track = c
            .spawn((
                Node {
                    height: px(3),
                    width: percent(100),
                    overflow: Overflow::clip(),
                    border_radius: frontier_ui::small_radius(),
                    flex_shrink: 0.,
                    ..default()
                },
                BackgroundColor(BORDER),
                ChildOf(panel),
            ))
            .id();
        c.spawn((
            Loading,
            Node {
                width: percent(25),
                height: percent(100),
                ..default()
            },
            BackgroundColor(GOLD),
            ChildOf(track),
        ));
    }
}

fn home_actions(c: &mut Commands, p: Entity, l: Locale, f: &UiFont, assets: &AssetServer) {
    let status = row(c, p);
    c.spawn((
        Node {
            width: px(7),
            height: px(7),
            border_radius: BorderRadius::all(px(4)),
            ..default()
        },
        BackgroundColor(MUTED),
        ChildOf(status),
    ));
    label(
        c,
        status,
        w(
            l,
            "World • connection unverified",
            "Mundo • conexão não verificada",
        ),
        13.,
        MUTED,
        f,
    );
    for (action, caption, icon) in [
        (Choice::Play, w(l, "Play online", "Jogar online"), "play"),
        (
            Choice::Account,
            w(l, "Explorer account", "Conta do explorador"),
            "account",
        ),
        (
            Choice::Go(Page::Settings),
            w(l, "Settings", "Configurações"),
            "settings",
        ),
        (
            Choice::Updates,
            w(l, "Check for updates", "Verificar atualizações"),
            "updates",
        ),
        (Choice::Quit, w(l, "Quit", "Sair"), "quit"),
    ] {
        let text = navigation(
            c,
            p,
            action,
            caption,
            assets.load(format!("ui/main_menu/icons/{icon}.png")),
            f,
        );
        if action == Choice::Updates {
            crate::desktop_update::launcher_caption(c, text);
        }
    }
}

fn preferences(
    c: &mut Commands,
    p: Entity,
    l: Locale,
    s: &SettingsState,
    opts: &LauncherOptions,
    f: &UiFont,
) {
    button(
        c,
        p,
        Choice::Language,
        w(l, "Language   ·   English", "Idioma   ·   Português"),
        false,
        f,
    );
    button(
        c,
        p,
        Choice::Mute,
        if s.muted {
            w(l, "Sound   ·   Off", "Som   ·   Desligado")
        } else {
            w(l, "Sound   ·   On", "Som   ·   Ligado")
        },
        false,
        f,
    );
    let controls = row(c, p);
    label(
        c,
        controls,
        &format!(
            "{}  {}%",
            w(l, "Master volume", "Volume geral"),
            (s.master_volume * 100.).round()
        ),
        14.,
        INK,
        f,
    );
    button(c, controls, Choice::Quieter, "−", false, f);
    button(c, controls, Choice::Louder, "+", false, f);
    label(c, p, w(l, "Game server", "Servidor do jogo"), 13., GOLD, f);
    label(c, p, &opts.endpoint, 13., MUTED, f);
    button(c, p, Choice::Back, w(l, "Back", "Voltar"), false, f);
}

fn footer(
    c: &mut Commands,
    root: Entity,
    l: Locale,
    s: &SettingsState,
    form: &Form,
    version: &str,
    f: &UiFont,
) {
    let footer = c
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                bottom: px(0),
                left: px(0),
                right: px(0),
                min_height: px(48),
                padding: UiRect::axes(percent(5), px(7)),
                column_gap: px(16),
                border: UiRect::top(px(1)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(DEEP.with_alpha(0.91)),
            BorderColor::all(EDGE.with_alpha(0.68)),
            ChildOf(root),
        ))
        .id();
    let selected = form.preview_appearance().unwrap_or(&s.appearance);
    let role = LOOKS
        .iter()
        .find(|role| role.0 == selected)
        .unwrap_or(&LOOKS[0]);
    // While onboarding, the portrait wears the creator's look, named by its starting preset.
    let name = if form.page.onboarding() {
        creator::preset_name(&form.onboarding.creator, l)
    } else {
        w(l, role.1, role.2)
    };
    label(c, footer, name, 16., INK, f);
    if form.page == Page::Home {
        let hint = label(c, footer, "", 13., GOLD, f);
        c.entity(hint).insert(Tooltip);
    }
    c.spawn((
        Node {
            flex_grow: 1.,
            ..default()
        },
        ChildOf(footer),
    ));
    label(
        c,
        footer,
        &format!("{} {version}", w(l, "Version", "Versão")),
        13.,
        MUTED,
        f,
    );
    if form.page != Page::Settings {
        button(
            c,
            footer,
            Choice::Language,
            if l == Locale::PtBr { "PT-BR" } else { "EN-US" },
            false,
            f,
        );
    }
}

pub(super) fn motion(
    time: Res<Time>,
    mut panels: Query<(&mut Entrance, &mut UiTransform), Without<Loading>>,
    mut loading: Query<&mut UiTransform, With<Loading>>,
) {
    for (mut entry, mut transform) in &mut panels {
        if entry.0 < 1. {
            entry.0 = (entry.0 + time.delta_secs() * 6.).min(1.);
            *transform = UiTransform::from_xy(px(9. * (1. - entry.0).powi(2)), px(0));
        }
    }
    for mut transform in &mut loading {
        *transform = UiTransform::from_xy(
            percent(150. * (1. + (time.elapsed_secs() * 4.).sin())),
            px(0),
        );
    }
}

pub(super) fn scroll(
    mut wheel: MessageReader<MouseWheel>,
    mut areas: Query<(&RelativeCursorPosition, &mut ScrollPosition)>,
) {
    for e in wheel.read() {
        let delta = if e.unit == MouseScrollUnit::Line {
            e.y * 24.
        } else {
            e.y
        };
        for (cursor, mut pos) in &mut areas {
            if cursor.cursor_over() {
                pos.y = (pos.y - delta).max(0.);
            }
        }
    }
}
