//! Account, registration and recovery panels on the launcher stage.

use super::{
    Choice,
    account::wording as w,
    components::*,
    form::{Field, Form, LOOKS, Page},
    labels,
};
use crate::{
    frontier_ui,
    game::i18n::{Locale, UiFont},
};
use bevy::{prelude::*, text::LineBreak, ui::RelativeCursorPosition};

#[derive(Component)]
pub(super) struct FieldText(Field);

pub(super) fn account(c: &mut Commands, body: Entity, form: &Form, l: Locale, font: &UiFont) {
    if form.page == Page::Session {
        primary(
            c,
            body,
            Choice::Play,
            w(l, "Play online", "Jogar online"),
            font,
        );
        let r = spread(c, body);
        link(
            c,
            r,
            Choice::EditIdentity,
            w(l, "Edit public profile", "Editar perfil público"),
            font,
        );
        link(
            c,
            r,
            Choice::Renew,
            w(l, "Renew session", "Renovar sessão"),
            font,
        );
        link(
            c,
            r,
            Choice::Logout,
            w(l, "Sign out", "Sair da conta"),
            font,
        );
    } else {
        fields(c, body, form, l, font);
        let submit = match form.page {
            Page::Register | Page::KeyRegister => w(l, "Create account", "Criar conta"),
            Page::PublicIdentity => w(l, "Save profile", "Salvar perfil"),
            Page::Forgot => w(l, "Send recovery link", "Enviar link de recuperação"),
            Page::Reset => w(l, "Save new password", "Salvar nova senha"),
            Page::Verify => w(l, "Confirm email", "Confirmar e-mail"),
            _ => w(l, "Sign in", "Entrar"),
        };
        primary(c, body, Choice::Submit, submit, font);
        let r = spread(c, body);
        match form.page {
            Page::Login | Page::KeyLogin => {
                link(
                    c,
                    r,
                    Choice::Signup,
                    w(l, "Create an account", "Criar uma conta"),
                    font,
                );
                if form.mail != Some(false) {
                    link(
                        c,
                        r,
                        Choice::Go(Page::Forgot),
                        w(l, "Forgot password?", "Esqueci a senha"),
                        font,
                    );
                }
            }
            Page::Register | Page::KeyRegister => link(
                c,
                r,
                Choice::Go(Page::Login),
                w(l, "I already have an account", "Já tenho uma conta"),
                font,
            ),
            Page::Forgot => link(
                c,
                r,
                Choice::Go(Page::Reset),
                w(l, "I have a recovery code", "Já tenho o código"),
                font,
            ),
            _ => {}
        }
    }
    divider(c, body);
    let r = spread(c, body);
    link(
        c,
        r,
        Choice::Back,
        w(l, "‹ Back  [Esc]", "‹ Voltar  [Esc]"),
        font,
    );
    link(
        c,
        r,
        Choice::Web,
        w(l, "Web portal ›", "Portal web ›"),
        font,
    );
}

/// A row whose two ends hold the actions: one on the left, one on the right.
fn spread(c: &mut Commands, p: Entity) -> Entity {
    let r = row(c, p);
    c.entity(r).insert(Node {
        width: percent(100),
        column_gap: px(8),
        flex_wrap: FlexWrap::Wrap,
        row_gap: px(5),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    });
    r
}

fn fields(c: &mut Commands, p: Entity, form: &Form, l: Locale, f: &UiFont) {
    if matches!(
        form.page,
        Page::Login | Page::KeyLogin | Page::Register | Page::KeyRegister
    ) {
        let signup = form.page.signup();
        let mut modes = Vec::new();
        if !signup || form.mail != Some(false) {
            modes.push((
                Choice::Go(if signup { Page::Register } else { Page::Login }),
                w(l, "Email and password", "E-mail e senha"),
                matches!(form.page, Page::Login | Page::Register),
            ));
        }
        modes.push((
            Choice::Go(if signup {
                Page::KeyRegister
            } else {
                Page::KeyLogin
            }),
            w(l, "Explorer key", "Chave do explorador"),
            matches!(form.page, Page::KeyLogin | Page::KeyRegister),
        ));
        segmented(c, p, &modes, f);
    }
    if form.page.signup() {
        label(c, p, w(l, "Character", "Personagem"), 14., INK, f);
        let looks: Vec<_> = LOOKS
            .iter()
            .enumerate()
            .map(|(i, look)| {
                (
                    Choice::Look(i),
                    if l == Locale::PtBr { look.2 } else { look.1 },
                    i == form.appearance,
                )
            })
            .collect();
        segmented(c, p, &looks, f);
    }
    if form.page.signup() || form.page == Page::PublicIdentity {
        identity_fields(c, p, form, l, f);
    }
    let credentials = form
        .page
        .fields()
        .iter()
        .copied()
        .filter(|f| !matches!(f, Field::DisplayName | Field::PlayerId));
    for (index, field) in credentials.enumerate() {
        let paste = (index == 0).then(|| (Choice::Paste, w(l, "Paste  Ctrl+V", "Colar  Ctrl+V")));
        editor(c, p, form, field, l, f, paste);
    }
    if form.page == Page::KeyRegister {
        let key = if form.reveal {
            form.generated.clone()
        } else {
            "•".repeat(32)
        };
        label(
            c,
            p,
            w(l, "Your explorer key", "Sua chave do explorador"),
            14.,
            INK,
            f,
        );
        let key_text = label(c, p, &key, 14., INK, f);
        c.entity(key_text).insert((
            TextLayout::linebreak(LineBreak::AnyCharacter),
            BackgroundColor(FIELD),
            BorderColor::all(BORDER),
            Node {
                width: percent(100),
                padding: UiRect::axes(px(12), px(8)),
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                flex_shrink: 0.,
                ..default()
            },
        ));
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
                w(l, "● I saved my key", "● Guardei minha chave")
            } else {
                w(l, "□ I saved my key", "□ Guardei minha chave")
            },
            form.backed_up,
            f,
        );
    }
}

fn identity_fields(c: &mut Commands, p: Entity, form: &Form, l: Locale, f: &UiFont) {
    let card = c
        .spawn((
            Node {
                width: percent(100),
                padding: UiRect::axes(px(11), px(8)),
                row_gap: px(4),
                flex_direction: FlexDirection::Column,
                flex_shrink: 0.,
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                ..default()
            },
            BorderColor::all(BORDER),
            BackgroundColor(frontier_ui::CARD),
            ChildOf(p),
        ))
        .id();
    let columns = row(c, card);
    for field in [Field::DisplayName, Field::PlayerId] {
        let column = c
            .spawn((
                Node {
                    flex_grow: 1.,
                    flex_basis: px(148),
                    min_width: px(148),
                    row_gap: px(3),
                    flex_direction: FlexDirection::Column,
                    ..default()
                },
                ChildOf(columns),
            ))
            .id();
        let suggest = (field == Field::PlayerId).then(|| {
            (
                Choice::SuggestPlayerId,
                w(l, "Use suggestion", "Usar sugestão"),
            )
        });
        editor(c, column, form, field, l, f, suggest);
    }
    label(
        c,
        card,
        w(
            l,
            "Your name appears above your character. The ID is unique and editable.",
            "Seu nome aparece sobre o personagem. O ID é único e editável.",
        ),
        13.,
        MUTED,
        f,
    );
}

fn editor(
    c: &mut Commands,
    p: Entity,
    form: &Form,
    field: Field,
    l: Locale,
    f: &UiFont,
    action: Option<(Choice, &str)>,
) {
    let head = spread(c, p);
    c.entity(head).insert(Node {
        width: percent(100),
        min_height: px(23),
        column_gap: px(8),
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::SpaceBetween,
        ..default()
    });
    let focused = form.focus == Some(field);
    label(
        c,
        head,
        labels::field(field, l),
        14.,
        if focused { GOLD_BRIGHT } else { INK },
        f,
    );
    if let Some((choice, text)) = action {
        link(c, head, choice, text, f);
    }
    let line = c
        .spawn((
            Node {
                width: percent(100),
                column_gap: px(6),
                align_items: AlignItems::Stretch,
                ..default()
            },
            ChildOf(p),
        ))
        .id();
    let input = c
        .spawn((
            Choice::Focus(field),
            RelativeCursorPosition::default(),
            Node {
                flex_grow: 1.,
                min_width: px(0),
                min_height: px(42),
                padding: UiRect::axes(px(12), px(5)),
                overflow: Overflow::clip(),
                align_items: AlignItems::Center,
                border: UiRect::all(px(1)),
                border_radius: frontier_ui::small_radius(),
                ..default()
            },
            BorderColor::all(if focused { GOLD_BRIGHT } else { BORDER }),
            BackgroundColor(FIELD),
            ChildOf(line),
        ))
        .id();
    let id = label(c, input, "", 16., INK, f);
    c.entity(id)
        .insert((FieldText(field), TextLayout::default().with_no_wrap()));
    if field.secret() && field != Field::Proof {
        button(c, line, Choice::Reveal, show(l, form.reveal), false, f);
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
