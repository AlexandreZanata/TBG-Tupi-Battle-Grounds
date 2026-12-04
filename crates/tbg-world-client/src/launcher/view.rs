//! Responsive launcher stage, home navigation, settings and panel transitions.

use super::{
    Choice, LauncherOptions,
    account::wording as w,
    account_view,
    api::Requests,
    components::*,
    form::{Form, LOOKS, Notice, Page},
    labels, onboarding,
};
use crate::game::{
    i18n::{Locale, UiFont},
    settings::SettingsState,
};
use crate::menu_scene::IllustratedLogin;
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
            include_str!("../../../../packaging/release-version")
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
    mut previous: Local<Option<(u64, Locale, bool, Page)>>,
) {
    let l = settings.active_locale();
    let state = (form.version, l, requests.busy(), form.page);
    if *previous == Some(state) {
        return;
    }
    let entrance = previous.is_none_or(|p| p.3 != form.page || p.1 != l);
    *previous = Some(state);
    let illustrated = illustration.is_some();
    let centered = illustrated && form.preview_appearance().is_none();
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
    let home = form.page == Page::Home;
    if !illustrated {
        c.spawn((
            ImageNode::new(assets.load("branding/logo_menu.png")),
            Node {
                position_type: PositionType::Absolute,
                top: percent(3.5),
                left: percent(if home { 50. } else { 28. }),
                width: percent(if home { 22. } else { 17. }),
                max_width: px(if home { 275. } else { 210. }),
                aspect_ratio: Some(720. / 335.),
                ..default()
            },
            UiTransform::from_xy(percent(-50), px(0)),
            ChildOf(root),
        ));
    }
    let panel = c
        .spawn((
            Panel,
            Node {
                width: percent(if home { 32. } else { 45. }),
                max_width: px(if home { 370. } else { 560. }),
                max_height: percent(84),
                min_width: px(if home { 258. } else { 310. }),
                margin: UiRect {
                    right: percent(if centered {
                        0.0
                    } else if home {
                        7.0
                    } else {
                        4.0
                    }),
                    top: percent(if home && !centered { 4. } else { 0. }),
                    ..default()
                },
                padding: UiRect::axes(
                    px(if home { 23. } else { 18. }),
                    px(if home { 23. } else { 16. }),
                ),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BoxShadow::new(
                Color::srgba(0.015, 0.025, 0.016, 0.45),
                px(0),
                px(6),
                px(0),
                px(19),
            ),
            ChildOf(root),
        ))
        .id();
    if entrance {
        c.entity(panel).insert(Entrance(0.));
    }
    c.spawn((
        ImageNode::new(assets.load("ui/field-kit/detail.png")).with_mode(NodeImageMode::Sliced(
            TextureSlicer {
                border: BorderRect::all(20.),
                center_scale_mode: SliceScaleMode::Stretch,
                sides_scale_mode: SliceScaleMode::Stretch,
                max_corner_scale: 1.,
            },
        )),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(0),
            bottom: px(0),
            ..default()
        },
        ChildOf(panel),
    ));
    let body = c
        .spawn((
            Node {
                width: percent(100),
                flex_direction: FlexDirection::Column,
                row_gap: px(if home { 8 } else { 5 }),
                overflow: Overflow::scroll_y(),
                ..default()
            },
            ScrollPosition::default(),
            RelativeCursorPosition::default(),
            ChildOf(panel),
        ))
        .id();
    if form.page.fields().len() > 0 || matches!(form.page, Page::KeyRegister | Page::Session) {
        // The account pages share one eyebrow above their title.
        label(
            &mut c,
            body,
            w(l, "EXPLORER ACCOUNT", "CONTA DO EXPLORADOR"),
            11.,
            GOLD,
            &font,
        );
    }
    label(
        &mut c,
        body,
        labels::title(form.page, l),
        if home { 25. } else { 24. },
        INK,
        &font,
    );
    let hint = labels::hint(form.page, l);
    if !hint.is_empty() {
        label(&mut c, body, hint, 13., MUTED, &font);
    }
    match form.page {
        Page::Home => home_actions(&mut c, body, l, &font, &assets),
        Page::Settings => preferences(&mut c, body, l, &settings, &opts, &font),
        page if page.onboarding() => {
            onboarding::view::draw(&mut c, body, &form, l, &font, requests.busy())
        }
        _ => account_view::account(&mut c, body, &form, l, &font),
    }
    let msg = if requests.busy() {
        w(l, "Contacting the server…", "Acessando o servidor…")
    } else {
        labels::notice(form.notice, l)
    };
    if !msg.is_empty() {
        let color = match form.notice {
            _ if requests.busy() => GOLD,
            Notice::Failure(_) | Notice::ConfirmFirst | Notice::Expired | Notice::BadImport => {
                DANGER
            }
            Notice::Saved | Notice::Verified | Notice::Reset | Notice::Imported => SUCCESS,
            _ => GOLD,
        };
        notice(&mut c, body, msg, color, &font);
    }
    if requests.busy() {
        let track = c
            .spawn((
                Node {
                    height: px(2),
                    width: percent(100),
                    overflow: Overflow::clip(),
                    ..default()
                },
                BackgroundColor(EDGE),
                ChildOf(body),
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
    footer(&mut c, root, l, &settings, &form, &version.0, &font);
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
    c.spawn((
        Node {
            height: px(1),
            width: percent(100),
            margin: UiRect::vertical(px(3)),
            ..default()
        },
        BackgroundColor(EDGE),
        ChildOf(p),
    ));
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
                min_height: px(47),
                padding: UiRect::axes(percent(4), px(7)),
                column_gap: px(18),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundGradient::from(LinearGradient::to_top(vec![
                ColorStop::auto(Color::srgba(0.025, 0.040, 0.033, 0.94)),
                ColorStop::auto(Color::srgba(0.025, 0.040, 0.033, 0.66)),
            ])),
            ChildOf(root),
        ))
        .id();
    let selected = form.preview_appearance().unwrap_or(&s.appearance);
    let role = LOOKS
        .iter()
        .find(|role| role.0 == selected)
        .unwrap_or(&LOOKS[0]);
    label(c, footer, w(l, role.1, role.2), 16., INK, f);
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
