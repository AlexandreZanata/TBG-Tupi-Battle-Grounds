//! Shared desktop launcher composition, character portraits and editable account fields.

use super::{
    Choice, LauncherOptions,
    account::wording as w,
    api::Requests,
    form::{Field, Form, LOOKS, Notice, Page},
    labels,
};
use crate::game::{
    i18n::{self, Locale, UiFont},
    settings::SettingsState,
};
use bevy::{prelude::*, ui::RelativeCursorPosition};

const PANEL: Color = Color::srgb(0.075, 0.105, 0.09);
const CARD: Color = Color::srgb(0.13, 0.17, 0.14);
const EDGE: Color = Color::srgb(0.31, 0.34, 0.26);
const INK: Color = Color::srgb(0.94, 0.93, 0.85);
const MUTED: Color = Color::srgb(0.73, 0.78, 0.70);
const GOLD: Color = Color::srgb(0.91, 0.75, 0.46);
const PRIMARY: Color = Color::srgb(0.19, 0.36, 0.25);

#[derive(Component)]
pub(super) struct Root;
#[derive(Component)]
pub(super) struct FieldText(Field);
#[derive(Component)]
pub(super) struct ButtonTint(Color);
fn label(c: &mut Commands, p: Entity, s: &str, size: f32, color: Color, f: &UiFont) -> Entity {
    c.spawn((
        Text::new(s),
        i18n::ui_text_font(f, size),
        TextColor(color),
        ChildOf(p),
    ))
    .id()
}
fn row(c: &mut Commands, p: Entity) -> Entity {
    c.spawn((
        Node {
            width: percent(100),
            column_gap: px(8),
            flex_wrap: FlexWrap::Wrap,
            row_gap: px(5),
            align_items: AlignItems::Center,
            ..default()
        },
        ChildOf(p),
    ))
    .id()
}
fn button(c: &mut Commands, p: Entity, action: Choice, s: &str, primary: bool, f: &UiFont) {
    let col = if primary { PRIMARY } else { CARD };
    let id = c
        .spawn((
            action,
            RelativeCursorPosition::default(),
            ButtonTint(col),
            Node {
                min_height: px(if primary { 39 } else { 30 }),
                padding: UiRect::axes(px(12), px(4)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border_radius: BorderRadius::all(px(4)),
                border: UiRect::all(px(1)),
                ..default()
            },
            BorderColor::all(if primary { GOLD } else { EDGE }),
            BackgroundColor(col),
            ChildOf(p),
        ))
        .id();
    label(
        c,
        id,
        s,
        if primary { 16. } else { 13. },
        if primary { INK } else { MUTED },
        f,
    );
}
pub(super) fn setup(mut c: Commands, assets: Res<AssetServer>) {
    c.spawn(Camera2d);
    c.insert_resource(UiFont(assets.load("ui/fonts/ui_sans.ttf")));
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
    old: Query<Entity, With<Root>>,
    mut previous: Local<Option<(u64, Locale, bool)>>,
) {
    let l = settings.active_locale();
    let state = (form.version, l, requests.busy());
    if *previous == Some(state) {
        return;
    }
    *previous = Some(state);
    for root in &old {
        c.entity(root).despawn();
    }
    let root = c
        .spawn((
            Root,
            Node {
                width: percent(100),
                height: percent(100),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgb(0.035, 0.055, 0.046)),
        ))
        .id();
    let panel = c
        .spawn((
            Node {
                width: percent(94),
                max_width: px(895),
                padding: UiRect::all(px(16)),
                column_gap: px(22),
                border: UiRect::all(px(1)),
                border_radius: BorderRadius::all(px(8)),
                ..default()
            },
            BackgroundColor(PANEL),
            BorderColor::all(EDGE),
            ChildOf(root),
        ))
        .id();
    let left = c
        .spawn((
            Node {
                width: percent(28),
                flex_direction: FlexDirection::Column,
                justify_content: JustifyContent::Center,
                row_gap: px(9),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    let selected = LOOKS[form.appearance];
    c.spawn((
        ImageNode::new(assets.load(format!("ui/roster/{}_portrait.png", selected.0))),
        Node {
            width: percent(100),
            aspect_ratio: Some(224. / 256.),
            ..default()
        },
        ChildOf(left),
    ));
    label(
        &mut c,
        left,
        if l == Locale::PtBr {
            selected.2
        } else {
            selected.1
        },
        19.,
        GOLD,
        &font,
    );
    let body = c
        .spawn((
            Node {
                flex_basis: px(0),
                flex_grow: 1.,
                min_width: px(0),
                flex_direction: FlexDirection::Column,
                row_gap: px(8),
                ..default()
            },
            ChildOf(panel),
        ))
        .id();
    let head = row(&mut c, body);
    label(&mut c, head, labels::title(form.page, l), 28., INK, &font);
    button(
        &mut c,
        head,
        Choice::Language,
        if l == Locale::PtBr { "EN" } else { "PT" },
        false,
        &font,
    );
    let hint = labels::hint(form.page, l);
    if !hint.is_empty() {
        label(&mut c, body, hint, 13., MUTED, &font);
    }
    if form.page == Page::Home {
        button(
            &mut c,
            body,
            Choice::Play,
            w(l, "Play online  [Enter]", "Jogar online  [Enter]"),
            true,
            &font,
        );
        button(
            &mut c,
            body,
            Choice::Account,
            w(l, "Explorer account  [A]", "Conta do explorador  [A]"),
            false,
            &font,
        );
        button(
            &mut c,
            body,
            Choice::Quit,
            w(l, "Quit  [Esc]", "Sair do jogo  [Esc]"),
            false,
            &font,
        );
        crate::desktop_update::widget(&mut c, body, &font, false);
        label(&mut c, body, &opts.endpoint, 12., MUTED, &font);
    } else if form.page == Page::Session {
        button(
            &mut c,
            body,
            Choice::Play,
            w(l, "Play online", "Jogar online"),
            true,
            &font,
        );
        let r = row(&mut c, body);
        button(
            &mut c,
            r,
            Choice::Renew,
            w(l, "Renew session", "Renovar sessão"),
            false,
            &font,
        );
        button(
            &mut c,
            r,
            Choice::Logout,
            w(l, "Sign out", "Sair da conta"),
            false,
            &font,
        );
    } else {
        fields(&mut c, body, &form, l, &font);
        let submit = match form.page {
            Page::Register | Page::KeyRegister => w(l, "Create account", "Criar conta"),
            Page::Forgot => w(l, "Send recovery link", "Enviar link de recuperação"),
            Page::Reset => w(l, "Save new password", "Salvar nova senha"),
            Page::Verify => w(l, "Confirm email", "Confirmar e-mail"),
            _ => w(l, "Sign in", "Entrar"),
        };
        button(&mut c, body, Choice::Submit, submit, true, &font);
        let r = row(&mut c, body);
        match form.page {
            Page::Login | Page::KeyLogin => {
                button(
                    &mut c,
                    r,
                    Choice::Signup,
                    w(l, "Create an account", "Criar uma conta"),
                    false,
                    &font,
                );
                if form.mail != Some(false) {
                    button(
                        &mut c,
                        r,
                        Choice::Go(Page::Forgot),
                        w(l, "Forgot password", "Esqueci a senha"),
                        false,
                        &font,
                    );
                }
                button(
                    &mut c,
                    r,
                    Choice::Go(Page::Verify),
                    w(
                        l,
                        "I have a confirmation code",
                        "Tenho um código de confirmação",
                    ),
                    false,
                    &font,
                );
            }
            Page::Forgot => button(
                &mut c,
                r,
                Choice::Go(Page::Reset),
                w(l, "I have a recovery code", "Já tenho o código"),
                false,
                &font,
            ),
            _ => {}
        }
    }
    if form.page != Page::Home {
        let r = row(&mut c, body);
        button(
            &mut c,
            r,
            Choice::Back,
            w(l, "Back  [Esc]", "Voltar  [Esc]"),
            false,
            &font,
        );
        button(
            &mut c,
            r,
            Choice::Web,
            w(l, "Open web portal", "Abrir portal web"),
            false,
            &font,
        );
    }
    let msg = if requests.busy() {
        w(l, "Contacting the server…", "Acessando o servidor…")
    } else {
        labels::notice(form.notice, l)
    };
    if !msg.is_empty() {
        label(
            &mut c,
            body,
            msg,
            13.,
            if matches!(form.notice, Notice::Failure(_)) {
                Color::srgb(1., 0.69, 0.45)
            } else {
                GOLD
            },
            &font,
        );
    }
}
fn fields(c: &mut Commands, p: Entity, form: &Form, l: Locale, f: &UiFont) {
    if matches!(
        form.page,
        Page::Login | Page::KeyLogin | Page::Register | Page::KeyRegister
    ) {
        let signup = form.page.signup();
        let r = row(c, p);
        if !signup || form.mail != Some(false) {
            button(
                c,
                r,
                Choice::Go(if signup { Page::Register } else { Page::Login }),
                w(l, "Email", "E-mail"),
                matches!(form.page, Page::Login | Page::Register),
                f,
            );
        }
        button(
            c,
            r,
            Choice::Go(if signup {
                Page::KeyRegister
            } else {
                Page::KeyLogin
            }),
            w(l, "Explorer key", "Chave do explorador"),
            matches!(form.page, Page::KeyLogin | Page::KeyRegister),
            f,
        );
    }
    if form.page.signup() {
        label(c, p, w(l, "Character", "Personagem"), 13., GOLD, f);
        let r = row(c, p);
        for (i, look) in LOOKS.iter().enumerate() {
            button(
                c,
                r,
                Choice::Look(i),
                if l == Locale::PtBr { look.2 } else { look.1 },
                i == form.appearance,
                f,
            );
        }
    }
    for field in form.page.fields() {
        label(c, p, labels::field(*field, l), 12., MUTED, f);
        let focused = form.focus == Some(*field);
        let input = c
            .spawn((
                Choice::Focus(*field),
                RelativeCursorPosition::default(),
                Node {
                    width: percent(100),
                    min_height: px(32),
                    padding: UiRect::axes(px(9), px(4)),
                    overflow: Overflow::clip(),
                    align_items: AlignItems::Center,
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BorderColor::all(if focused { GOLD } else { EDGE }),
                BackgroundColor(Color::srgb(0.055, 0.077, 0.064)),
                ChildOf(p),
            ))
            .id();
        let id = label(c, input, "", 15., INK, f);
        c.entity(id)
            .insert((FieldText(*field), TextLayout::default().with_no_wrap()));
    }
    if form.page == Page::KeyRegister {
        let key = if form.reveal {
            form.generated.clone()
        } else {
            "•".repeat(32)
        };
        label(c, p, &key, 13., INK, f);
        let r = row(c, p);
        button(
            c,
            r,
            Choice::Copy,
            w(l, "Copy key", "Copiar chave"),
            false,
            f,
        );
        button(c, r, Choice::Reveal, show(l, form.reveal), false, f);
        button(
            c,
            p,
            Choice::Backup,
            if form.backed_up {
                w(l, "✓ I saved my key", "✓ Guardei minha chave")
            } else {
                w(l, "□ I saved my key", "□ Guardei minha chave")
            },
            form.backed_up,
            f,
        );
    } else if !form.page.fields().is_empty() {
        let r = row(c, p);
        button(
            c,
            r,
            Choice::Paste,
            w(l, "Paste  [Ctrl+V]", "Colar  [Ctrl+V]"),
            false,
            f,
        );
        if form.page.fields().iter().any(|f| f.secret()) {
            button(c, r, Choice::Reveal, show(l, form.reveal), false, f);
        }
    }
}
fn show(l: Locale, reveal: bool) -> &'static str {
    if reveal {
        w(l, "Hide", "Ocultar")
    } else {
        w(l, "Show", "Mostrar")
    }
}
pub(super) fn field_text(form: Res<Form>, mut text: Query<(&FieldText, &mut Text)>) {
    for (field, mut value) in &mut text {
        let f = field.0;
        let shown = form.editors[f as usize].shown(f, form.reveal, form.focus == Some(f));
        if value.0 != shown {
            value.0 = shown;
        }
    }
}
pub(super) fn hover(
    mut items: Query<(&ButtonTint, &RelativeCursorPosition, &mut BackgroundColor)>,
) {
    for (t, c, mut color) in &mut items {
        let next = if c.cursor_over() {
            Color::srgb(0.26, 0.36, 0.26)
        } else {
            t.0
        };
        if color.0 != next {
            color.0 = next;
        }
    }
}
