//! Account, registration and recovery panels on the launcher stage.

use super::{
    Choice,
    account::wording as w,
    components::*,
    form::{Field, Form, LOOKS, Page},
    labels,
};
use crate::game::i18n::{Locale, UiFont};
use bevy::{prelude::*, ui::RelativeCursorPosition};

#[derive(Component)]
pub(super) struct FieldText(Field);

pub(super) fn account(c: &mut Commands, body: Entity, form: &Form, l: Locale, font: &UiFont) {
    if form.page == Page::Session {
        button(
            c,
            body,
            Choice::Play,
            w(l, "Play online", "Jogar online"),
            true,
            font,
        );
        let r = row(c, body);
        button(
            c,
            r,
            Choice::Renew,
            w(l, "Renew session", "Renovar sessão"),
            false,
            font,
        );
        button(
            c,
            r,
            Choice::Logout,
            w(l, "Sign out", "Sair da conta"),
            false,
            font,
        );
    } else {
        fields(c, body, form, l, font);
        let submit = match form.page {
            Page::Register | Page::KeyRegister => w(l, "Create account", "Criar conta"),
            Page::Forgot => w(l, "Send recovery link", "Enviar link de recuperação"),
            Page::Reset => w(l, "Save new password", "Salvar nova senha"),
            Page::Verify => w(l, "Confirm email", "Confirmar e-mail"),
            _ => w(l, "Sign in", "Entrar"),
        };
        button(c, body, Choice::Submit, submit, true, font);
        let r = row(c, body);
        match form.page {
            Page::Login | Page::KeyLogin => {
                button(
                    c,
                    r,
                    Choice::Signup,
                    w(l, "Create an account", "Criar uma conta"),
                    false,
                    font,
                );
                if form.mail != Some(false) {
                    button(
                        c,
                        r,
                        Choice::Go(Page::Forgot),
                        w(l, "Forgot password", "Esqueci a senha"),
                        false,
                        font,
                    );
                }
                button(
                    c,
                    r,
                    Choice::Go(Page::Verify),
                    w(
                        l,
                        "I have a confirmation code",
                        "Tenho um código de confirmação",
                    ),
                    false,
                    font,
                );
            }
            Page::Forgot => button(
                c,
                r,
                Choice::Go(Page::Reset),
                w(l, "I have a recovery code", "Já tenho o código"),
                false,
                font,
            ),
            _ => {}
        }
    }
    {
        let r = row(c, body);
        button(
            c,
            r,
            Choice::Back,
            w(l, "Back  [Esc]", "Voltar  [Esc]"),
            false,
            font,
        );
        button(
            c,
            r,
            Choice::Web,
            w(l, "Open web portal", "Abrir portal web"),
            false,
            font,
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
