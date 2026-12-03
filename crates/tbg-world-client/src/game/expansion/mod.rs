//! Shared desktop expansion panels, requests and response feedback.

mod display;
mod forms;
mod scenery;

use bevy::{
    input::{ButtonState, keyboard::KeyboardInput},
    prelude::*,
    ui::RelativeCursorPosition,
    window::PrimaryWindow,
};
use serde_json::{Value, json};
use tbg_world_protocol::{ClientMsg, ExpansionPanel, ResultCode, SeasonalView};

use super::{GameCatalog, GameFrame, Link, Session, settings::SettingsState};

pub(super) use scenery::{ambience, boss_telegraph, decorations, locations};

#[derive(Default, Resource)]
pub(super) struct Panel {
    open: Option<ExpansionPanel>,
    mode: &'static str,
    text: String,
    page: u16,
    quantity: u16,
    vendor: Option<&'static str>,
    queued: Option<(ExpansionPanel, Value)>,
    delivery: Option<Delivery>,
    unresolved: Option<(ExpansionPanel, Value)>,
    retries: u8,
    feedback: Option<&'static str>,
    last_poll: f64,
    next_boss: bool,
    next_tags: f64,
    selected: usize,
    previous_event: Option<(String, i64)>,
    previous_boss: Option<u64>,
    toast: Option<(String, f64)>,
}

struct Delivery {
    seq: u64,
    screen: ExpansionPanel,
    body: Value,
    deadline: f64,
}

impl Panel {
    fn settle(&mut self, session: &Session, now: f64) {
        let Some(delivery) = self.delivery.as_ref() else {
            return;
        };
        let reply = session
            .sync
            .expansion_result
            .filter(|r| r.client_seq == delivery.seq);
        let timed_out = now >= delivery.deadline;
        if reply.is_none() && !timed_out {
            return;
        }
        let Some(delivery) = self.delivery.take() else {
            return;
        };
        match reply.map(|r| r.result_code) {
            Some(ResultCode::Accepted) => {
                self.retries = 0;
                self.feedback = None;
            }
            Some(ResultCode::Busy) | None if self.retries < 2 && self.queued.is_none() => {
                self.retries += 1;
                self.queued = Some((delivery.screen, delivery.body));
            }
            Some(ResultCode::Busy) | None => {
                self.feedback = Some("pending");
                if matches!(
                    delivery.body["action"].as_str(),
                    Some("execute" | "claim" | "change")
                ) {
                    self.unresolved = Some((delivery.screen, delivery.body));
                }
            }
            _ => self.feedback = Some("rejected"),
        }
    }

    pub(super) fn captures_input(&self) -> bool {
        self.open.is_some()
    }

    fn show(&mut self, panel: ExpansionPanel) {
        self.open = Some(panel);
        self.mode = if panel == ExpansionPanel::Commerce {
            "browse"
        } else {
            "view"
        };
        self.page = 0;
        self.quantity = 1;
        self.vendor = None;
        self.selected = 0;
        self.text.clear();
        if self.delivery.is_none() && self.queued.is_none() {
            self.refresh();
        }
    }

    fn refresh(&mut self) {
        if let Some(panel) = self.open {
            let body = match panel {
                ExpansionPanel::Clan if self.mode == "search" => {
                    json!({"action": "search", "query": self.text.trim(), "page": self.page})
                }
                ExpansionPanel::Commerce if self.vendor.is_some() => json!({
                    "action":"browse_vendor", "vendor":self.vendor, "page":self.page
                }),
                ExpansionPanel::Clan | ExpansionPanel::Commerce => {
                    json!({"action": self.mode, "page": self.page})
                }
                _ => json!({}),
            };
            self.queued = Some((panel, body));
        }
    }
}

pub(super) fn setup(mut commands: Commands) {
    display::setup(&mut commands);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn input(
    keys: Res<ButtonInput<KeyCode>>,
    mut text: MessageReader<KeyboardInput>,
    window: Single<&Window, With<PrimaryWindow>>,
    mouse: Res<ButtonInput<MouseButton>>,
    choices: Query<(&display::Choice, &RelativeCursorPosition, &ComputedNode)>,
    frame: Res<GameFrame>,
    mut panel: ResMut<Panel>,
    session: Res<Session>,
    map: Res<super::map::TacticalMap>,
    roster: Res<super::roster::RosterState>,
) {
    if !window.focused || map.captures_input() || roster.open {
        text.clear();
        return;
    }
    if keys.just_pressed(KeyCode::Escape) {
        panel.open = None;
        if panel.retries == 0 {
            panel.queued = None;
        }
    }
    if panel.open.is_none() && frame.region_id.is_some() {
        if let Some((_, screen)) = [
            (KeyCode::KeyK, ExpansionPanel::Clan),
            (KeyCode::KeyU, ExpansionPanel::Commerce),
            (KeyCode::KeyN, ExpansionPanel::Events),
        ]
        .into_iter()
        .find(|(key, _)| keys.just_pressed(*key))
        {
            panel.show(screen);
            text.clear();
            return;
        }
    }
    for event in text.read() {
        if panel.open != Some(ExpansionPanel::Clan) || event.state != ButtonState::Pressed {
            continue;
        }
        if event.key_code == KeyCode::Backspace {
            panel.text.pop();
        } else if let Some(input) = event.text.as_deref()
            && panel.text.len() + input.len() <= 200
            && !input.chars().any(char::is_control)
        {
            panel.text.push_str(input);
        }
    }
    if panel.open.is_some() && mouse.just_pressed(MouseButton::Left) {
        for (choice, cursor, node) in &choices {
            if cursor.cursor_over() && !node.is_empty() {
                let clan = data(&session, ExpansionPanel::Clan);
                let shop = data(&session, ExpansionPanel::Commerce);
                if panel.delivery.is_none() && panel.queued.is_none()
                    || matches!(choice, display::Choice::Close)
                {
                    panel.retries = 0;
                    if panel.unresolved.is_none() {
                        panel.feedback = None;
                    }
                    forms::apply(*choice, &mut panel, &clan, &shop);
                }
                break;
            }
        }
    }
}

pub(super) fn data(session: &Session, panel: ExpansionPanel) -> Value {
    session
        .sync
        .expansion(panel)
        .and_then(|notice| serde_json::from_str(&notice.body).ok())
        .unwrap_or(Value::Null)
}

pub(super) fn seasons(session: &Session) -> SeasonalView {
    session
        .sync
        .expansion(ExpansionPanel::Events)
        .and_then(|notice| serde_json::from_str(&notice.body).ok())
        .unwrap_or_default()
}

pub(super) fn update(
    mut panel: ResMut<Panel>,
    settings: Res<SettingsState>,
    frame: Res<GameFrame>,
    catalog: Res<GameCatalog>,
    mut session: ResMut<Session>,
    mut link: NonSendMut<Link>,
    mut surface: display::Surface,
) {
    let now = session.clock.elapsed();
    let seconds = now.as_secs_f64();
    panel.settle(&session, seconds);
    let current_boss = data(&session, ExpansionPanel::Boss);
    let interval = if current_boss["boss"]["hp"].as_u64().is_some_and(|hp| hp > 0) {
        0.45
    } else {
        1.0
    };
    if let Some(connection) = link.0.as_mut() {
        let periodic = panel.queued.is_none() && seconds >= panel.last_poll + interval;
        let tags = periodic && seconds >= panel.next_tags;
        let tag_request = tags.then(|| {
            let entities: Vec<_> = frame
                .entities
                .iter()
                .filter(|e| {
                    !e.local
                        && catalog.0.definition_id(e.content_ref).is_some_and(|def| {
                            matches!(
                                def.kind,
                                tbg_world_core::content::DefinitionKind::Mount
                                    | tbg_world_core::content::DefinitionKind::Rider
                            )
                        })
                })
                .take(12)
                .map(|e| (e.id, e.generation))
                .collect();
            (ExpansionPanel::ClanTags, json!({"entities":entities}))
        });
        let request = panel.queued.clone().or(tag_request).or_else(|| {
            periodic.then(|| {
                (
                    if panel.next_boss {
                        ExpansionPanel::Boss
                    } else {
                        ExpansionPanel::Events
                    },
                    json!({}),
                )
            })
        });
        if let Some((screen, body)) = request
            && let Some(message) = session
                .sync
                .prepare_expansion(screen, body.to_string(), now)
        {
            match connection.try_send(&message) {
                Ok(()) => {
                    if let Err(error) = session.sync.record_sent(&catalog.0, &message, now) {
                        session.sync.close(error.label());
                    }
                }
                Err(super::transport::SendError::Busy) => return,
                Err(super::transport::SendError::InvalidMessage) => {
                    panel.queued = None;
                    panel.feedback = Some("invalid");
                    return;
                }
                Err(_) => {
                    session.sync.close("Connection could not send");
                    return;
                }
            }
            if periodic {
                panel.last_poll = seconds;
                if tags {
                    panel.next_tags = seconds + 8.0;
                } else {
                    panel.next_boss = !panel.next_boss;
                }
            } else if let ClientMsg::Expansion(request) = message {
                if matches!(screen, ExpansionPanel::Clan | ExpansionPanel::Commerce) {
                    panel.delivery = Some(Delivery {
                        seq: request.client_seq,
                        screen,
                        body,
                        deadline: seconds + 5.0,
                    });
                }
                panel.queued = None;
            }
        }
    }
    let locale = settings.active_locale();
    let seasonal = seasons(&session);
    let boss = current_boss;
    if let Some(event) = &seasonal.active
        && panel
            .previous_event
            .as_ref()
            .is_none_or(|(name, id)| name != &event.id || *id != event.occurrence)
    {
        panel.previous_event = Some((event.id.clone(), event.occurrence));
        panel.toast = Some((event.name.clone(), seconds + 6.0));
    }
    if let Some(id) = boss["boss"]["encounter"].as_u64()
        && panel.previous_boss != Some(id)
    {
        panel.previous_boss = Some(id);
        panel.toast = Some((display::boss_name(&boss["boss"], locale), seconds + 6.0));
    }
    let region = frame
        .region_id
        .and_then(|id| catalog.0.region_by_id(id))
        .map(|region| super::i18n::region_name(locale, region));
    surface.render(
        &panel,
        &session,
        locale,
        region,
        &seasonal,
        &boss["boss"],
        seconds,
    );
}

pub(super) fn open(panel: Option<Res<Panel>>) -> bool {
    panel.is_some_and(|panel| panel.captures_input())
}
