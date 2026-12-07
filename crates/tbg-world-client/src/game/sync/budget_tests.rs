//! C008 inbound budget: held steering plus engaged auto-strikes stay inside the server's rate.

use std::collections::VecDeque;

use super::tests::{fixture_catalog, ms, row, snapshot, start};
use super::*;
use tbg_world_protocol::{ClientMsg, Intent, IntentKind, IntentResult, ResultCode};

/// One-way network delay of the simulated link.
const LATENCY_MS: u64 = 20;
/// About 144 presented frames per second.
const FRAME_MS: u64 = 7;
const RUN_MS: u64 = 30_000;

/// Replica of the C008 "Inbound wall-clock rate" bucket: 30 messages/s, burst 40,
/// in message-milliseconds so the refill stays exact.
struct ServerBucket {
    credits: u64,
    at: u64,
}

impl ServerBucket {
    const CAPACITY: u64 = 40 * 1_000;

    fn spend(&mut self, now: u64) -> bool {
        self.credits = (self.credits + (now - self.at) * 30).min(Self::CAPACITY);
        self.at = now;
        let ok = self.credits >= 1_000;
        if ok {
            self.credits -= 1_000;
        }
        ok
    }
}

#[derive(Clone, Copy)]
enum Strikes {
    /// Every strike fails a server rule (out of reach, unarmed on foot, outside the encounter).
    Refused,
    /// Strikes land whenever the 20-tick contact cooldown has elapsed.
    Cooldown,
}

/// A 20 Hz server that resolves at most two requests per tick (C008) and sends a
/// view every other tick, answering every intent with a receipt.
struct Server {
    bucket: ServerBucket,
    overflow_at: Option<u64>,
    arriving: VecDeque<(u64, ClientMsg)>,
    queued: VecDeque<ClientMsg>,
    outbox: VecDeque<(u64, ServerMsg)>,
    tick: u64,
    view_seq: u64,
    resolved: u64,
    applied_move: u64,
    ready_tick: u64,
    strikes: Strikes,
    landed: u32,
    refused: u32,
    steers: u32,
    received: u32,
}

impl Server {
    fn new(strikes: Strikes) -> Self {
        Self {
            bucket: ServerBucket {
                credits: ServerBucket::CAPACITY,
                at: 0,
            },
            overflow_at: None,
            arriving: VecDeque::new(),
            queued: VecDeque::new(),
            outbox: VecDeque::new(),
            tick: 0,
            view_seq: 1,
            resolved: 0,
            applied_move: 0,
            ready_tick: 0,
            strikes,
            landed: 0,
            refused: 0,
            steers: 0,
            received: 0,
        }
    }

    fn admit(&mut self, now: u64) {
        while self.arriving.front().is_some_and(|(at, _)| *at <= now) {
            let Some((at, message)) = self.arriving.pop_front() else {
                break;
            };
            self.received += 1;
            if !self.bucket.spend(at) && self.overflow_at.is_none() {
                self.overflow_at = Some(at);
            }
            self.queued.push_back(message);
        }
    }

    fn step(&mut self, now: u64, rows: &[EntityRow]) {
        self.tick += 1;
        for _ in 0..2 {
            let Some(ClientMsg::Intent(intent)) = self.queued.pop_front() else {
                break;
            };
            let seq = intent.client_seq;
            let result_code = self.resolve(intent);
            self.resolved = seq;
            let receipt = ServerMsg::IntentResult(IntentResult {
                client_seq: seq,
                result_code,
            });
            self.outbox.push_back((now + LATENCY_MS, receipt));
        }
        if self.tick % 2 == 0 {
            self.view_seq += 1;
            let mut view = snapshot(1, self.view_seq, self.tick, rows);
            view.last_resolved_client_seq = self.resolved;
            view.last_applied_move_seq = self.applied_move;
            view.self_attack_ready_tick = self.ready_tick;
            self.outbox
                .push_back((now + LATENCY_MS, ServerMsg::Snapshot(view)));
        }
    }

    fn resolve(&mut self, intent: Intent) -> ResultCode {
        match intent.kind {
            IntentKind::Steer { .. } => {
                self.steers += 1;
                self.applied_move = intent.client_seq;
                ResultCode::Accepted
            }
            IntentKind::AttackTarget { .. } => match self.strikes {
                Strikes::Cooldown if self.tick >= self.ready_tick => {
                    self.ready_tick = self.tick + 20;
                    self.landed += 1;
                    ResultCode::Accepted
                }
                _ => {
                    self.refused += 1;
                    ResultCode::RuleRejected
                }
            },
            _ => ResultCode::Accepted,
        }
    }
}

/// Run the client's movement, auto-strike and aim systems every frame against `server`.
fn run(strikes: Strikes, flip_aim: bool) -> Server {
    let catalog = fixture_catalog();
    let local = row(1, 1, 0);
    let creature = EntityRow {
        content_ref: 1,
        hp: 30,
        max_hp: 30,
        ..row(2, 1, 50)
    };
    let rows = [local, creature];
    let mut sync = start(&catalog, &rows);
    sync.select_target(&catalog, ms(0));
    let mut server = Server::new(strikes);
    let mut steps = 0;
    for t in 0..RUN_MS {
        while server.outbox.front().is_some_and(|(at, _)| *at <= t) {
            let (_, message) = server.outbox.pop_front().unwrap();
            let shown = format!("{message:?}");
            if let Err(error) = sync.receive(&catalog, message, ms(t)) {
                panic!("{error:?} at {t} ms on {shown}");
            }
        }
        server.admit(t);
        if t % 50 == 0 {
            server.step(t, &rows);
        }
        if t % FRAME_MS != 0 {
            continue;
        }
        let now = ms(t);
        // Each system sends as soon as it prepares, like `session_loop::send`.
        let mut send = |sync: &mut ClientSync, message: Option<ClientMsg>| {
            if let Some(message) = message {
                sync.record_sent(&catalog, &message, now).unwrap();
                server.arriving.push_back((t + LATENCY_MS, message));
            }
        };
        // Fixed updates run inside a frame: one prediction step per 50 ms crossed.
        while steps < t / 50 {
            steps += 1;
            sync.begin_step(&catalog);
            if sync.movement_due(now) {
                let steer = sync.prepare_movement(0, 0, now);
                send(&mut sync, steer);
            }
        }
        if sync.attack_ready() {
            let strike = sync.prepare_attack(&catalog, now);
            send(&mut sync, strike);
        }
        if flip_aim {
            if sync.target().is_some() {
                sync.clear_target();
            } else {
                sync.select_target(&catalog, now);
            }
        }
        let aim = sync.prepare_aim(now);
        send(&mut sync, aim);
    }
    eprintln!(
        "received {}/s, steer {}/s, strikes landed {} refused {}, overflow {:?} ms",
        server.received as u64 * 1_000 / RUN_MS,
        server.steers as u64 * 1_000 / RUN_MS,
        server.landed,
        server.refused,
        server.overflow_at,
    );
    server
}

#[test]
fn c008_refused_auto_strikes_retry_inside_the_inbound_budget() {
    let server = run(Strikes::Refused, false);
    assert_eq!(server.overflow_at, None);
    // Held steering keeps its one intent per 50 ms tick.
    assert!(server.steers >= 19 * 30, "steers {}", server.steers);
    // A refused strike is retried a few times per second, not on every receipt.
    assert!(server.refused <= 5 * 30, "refused {}", server.refused);
    assert!(server.refused >= 2 * 30, "refused {}", server.refused);
}

#[test]
fn c012_strikes_still_land_on_every_cooldown_without_early_retries() {
    let server = run(Strikes::Cooldown, false);
    assert_eq!(server.overflow_at, None);
    // A 20-tick (1 s) contact cooldown plus the view and link delays: the client before
    // the pacing fix landed 28 strikes in this run, so pacing must not delay any.
    assert!(server.landed >= 28, "landed {}", server.landed);
    // The next strike waits for the view that carries its new ready tick.
    assert!(server.refused <= 2, "refused {}", server.refused);
}

#[test]
fn c008_a_runaway_intent_loop_cannot_exhaust_the_server_budget_or_starve_steering() {
    let server = run(Strikes::Refused, true);
    assert_eq!(server.overflow_at, None);
    assert!(server.steers >= 19 * 30, "steers {}", server.steers);
}
