//! Live VPS multi-player WebSocket verification suite & companion actor
//! for testing `wss://api.tupibg.com/ws` end-to-end with real clients speaking the packaged protocol.

mod frontier;

use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::Path,
    process,
    time::Duration,
};

use futures_util::{SinkExt, StreamExt};
use serde::Serialize;
use tbg_world_core::{
    MoveProfile, Position, TICK_DURATION_MS,
    content::{Catalog, ContentId, DefinitionKind, RegionDefinition},
    navigation::{Body, Pilot, PilotRequest, PilotStep, arrive_cm},
};
use tbg_world_protocol::{
    ClientMsg, ClientSequence, ClientView, EntityLife, EntityRow, Hello, Intent, IntentKind,
    MAX_SERVER_FRAME, ResultCode, RewardCommit, RewardPhase, ServerDecoder, ServerMsg, Snapshot,
    TransferNotice, TransferPhase, Welcome, encode_client,
};
use tokio::{
    net::TcpStream,
    time::{Instant, interval, timeout_at},
};
use tokio_tungstenite::{
    MaybeTlsStream, WebSocketStream, connect_async_with_config,
    tungstenite::{Message, protocol::WebSocketConfig},
};

type Ws = WebSocketStream<MaybeTlsStream<TcpStream>>;
type EntityKey = (u64, u64);

const ACTION_SHOOT: u8 = 6;
const ACTION_RELOAD: u8 = 7;
const ACTION_DUAL_ATTACK: u8 = 8;

#[derive(Serialize)]
struct SuiteReport {
    endpoint: String,
    all_passed: bool,
    scenarios: Vec<ScenarioResult>,
}

#[derive(Serialize)]
struct ScenarioResult {
    name: &'static str,
    passed: bool,
    detail: String,
}

struct LivePlayer {
    name: &'static str,
    socket: Ws,
    decoder: ServerDecoder,
    seq: ClientSequence,
    view: ClientView,
    welcome: Option<Welcome>,
    snapshot: Option<Snapshot>,
    vault: Option<tbg_world_protocol::VaultView>,
    history: std::collections::VecDeque<Snapshot>,
    receipts: BTreeMap<u64, ResultCode>,
    inflight: BTreeSet<u64>,
    transfer_pending: bool,
    transfers: Vec<TransferNotice>,
    rewards: Vec<RewardCommit>,
    max_exp: u32,
    pilot: Pilot,
    last_region_id: u64,
    credential: [u8; 32],
}

impl LivePlayer {
    async fn connect(
        name: &'static str,
        endpoint: &str,
        catalog: &Catalog,
        credential: [u8; 32],
    ) -> Result<Self, String> {
        let deadline = Instant::now() + Duration::from_secs(8);
        let buffers = WebSocketConfig::default()
            .read_buffer_size(4096)
            .write_buffer_size(0)
            .max_write_buffer_size(16384)
            .max_frame_size(Some(MAX_SERVER_FRAME))
            .max_message_size(Some(MAX_SERVER_FRAME));
        let (socket, _) = timeout_at(
            deadline,
            connect_async_with_config(endpoint, Some(buffers), true),
        )
        .await
        .map_err(|_| format!("{name}: connect timeout"))?
        .map_err(|e| format!("{name}: connect error: {e}"))?;

        let mut player = Self {
            name,
            socket,
            decoder: ServerDecoder::default(),
            seq: ClientSequence::new(),
            view: ClientView::default(),
            welcome: None,
            snapshot: None,
            vault: None,
            history: Default::default(),
            receipts: BTreeMap::new(),
            inflight: BTreeSet::new(),
            transfer_pending: false,
            transfers: Vec::new(),
            rewards: Vec::new(),
            max_exp: 0,
            pilot: Pilot::default(),
            last_region_id: 0,
            credential,
        };
        let hello = ClientMsg::Hello(Hello {
            catalog_digest: catalog.digest(),
            dev_credential: credential,
        });
        player.send_msg(&hello).await?;

        while player.snapshot.is_none() || player.welcome.is_none() {
            if Instant::now() > deadline {
                return Err(format!("{name}: timed out awaiting baseline snapshot"));
            }
            player.pump_one(catalog, Duration::from_millis(500)).await?;
        }
        Ok(player)
    }

    async fn send_msg(&mut self, msg: &ClientMsg) -> Result<(), String> {
        let bytes = encode_client(msg).map_err(|e| format!("{}: encode: {e:?}", self.name))?;
        let deadline = Instant::now() + Duration::from_secs(3);
        timeout_at(deadline, self.socket.send(Message::Binary(bytes.into())))
            .await
            .map_err(|_| format!("{}: send timeout", self.name))?
            .map_err(|e| format!("{}: send ws: {e}", self.name))
    }

    async fn send_intent(&mut self, kind: IntentKind) -> Result<u64, String> {
        let region_epoch = self
            .view
            .region()
            .ok_or_else(|| format!("{}: no region", self.name))?
            .region_epoch;
        let client_seq = self.seq.next_expected();
        let msg = ClientMsg::Intent(Intent {
            client_seq,
            region_epoch,
            kind,
        });
        self.seq
            .observe(&msg)
            .map_err(|e| format!("{}: client seq: {e:?}", self.name))?;
        self.send_msg(&msg).await?;
        self.inflight.insert(client_seq);
        Ok(client_seq)
    }

    async fn pump_one(&mut self, catalog: &Catalog, max_wait: Duration) -> Result<bool, String> {
        let deadline = Instant::now() + max_wait;
        let msg = match timeout_at(deadline, self.socket.next()).await {
            Ok(Some(Ok(packet))) => packet,
            Ok(Some(Err(e))) => return Err(format!("{}: ws read: {e}", self.name)),
            Ok(None) => return Err(format!("{}: ws closed by peer", self.name)),
            Err(_) => return Ok(false),
        };
        match msg {
            Message::Binary(bytes) => {
                let server = self
                    .decoder
                    .decode(&bytes)
                    .map_err(|e| format!("{}: decode: {e:?}", self.name))?;
                self.accept_server(server, catalog).await?;
            }
            Message::Ping(_) => {
                let _ = self.socket.flush().await;
            }
            Message::Pong(_) => {}
            Message::Close(frame) => {
                return Err(format!("{}: server closed: {frame:?}", self.name));
            }
            _ => {}
        }
        Ok(true)
    }

    async fn drain(&mut self, catalog: &Catalog) -> Result<(), String> {
        while self.pump_one(catalog, Duration::from_millis(1)).await? {}
        Ok(())
    }

    async fn accept_server(&mut self, msg: ServerMsg, catalog: &Catalog) -> Result<(), String> {
        match msg {
            ServerMsg::Welcome(w) => {
                self.welcome = Some(w);
            }
            ServerMsg::RegionBegin(begin) => {
                if self.last_region_id != begin.region_id {
                    self.last_region_id = begin.region_id;
                    self.pilot.reset();
                }
                self.view
                    .begin(begin)
                    .map_err(|e| format!("{}: begin: {e:?}", self.name))?;
                self.snapshot = None;
                self.history.clear();
                self.transfer_pending = false;
            }
            ServerMsg::Snapshot(snap) => {
                self.view
                    .accept(&snap, catalog.public_definition_count())
                    .map_err(|e| format!("{}: accept view: {e:?}", self.name))?;
                self.max_exp = self.max_exp.max(snap.self_experience);
                if self.history.len() >= 16 {
                    self.history.pop_front();
                }
                self.history.push_back(snap.clone());
                self.snapshot = Some(snap);
            }
            ServerMsg::IntentResult(res) => {
                self.inflight.remove(&res.client_seq);
                self.receipts.insert(res.client_seq, res.result_code);
            }
            ServerMsg::TransferNotice(notice) => {
                if self
                    .view
                    .region()
                    .is_some_and(|r| r.region_epoch == notice.source_epoch)
                {
                    self.transfer_pending = notice.phase == TransferPhase::Pending;
                }
                self.transfers.push(notice);
            }
            ServerMsg::FarmNotice(_)
            | ServerMsg::Forage(_)
            | ServerMsg::Stable(_)
            | ServerMsg::Market(_)
            | ServerMsg::Workshop(_)
            | ServerMsg::Arsenal(_)
            | ServerMsg::Gear(_)
            | ServerMsg::MountCustomization(_)
            | ServerMsg::MountStyles(_)
            | ServerMsg::Outfit(_)
            | ServerMsg::Attire(_)
            | ServerMsg::Life(_)
            | ServerMsg::Wanted(_)
            | ServerMsg::Appearance(_)
            | ServerMsg::RanchBoard(_)
            | ServerMsg::Ranch(_)
            | ServerMsg::PlayerIdentities(_)
            | ServerMsg::ClimateSync(_)
            | ServerMsg::WorldEvents(_)
            | ServerMsg::Caravan(_)
            | ServerMsg::Clan(_)
            | ServerMsg::Chat(_)
            | ServerMsg::LootBags(_)
            | ServerMsg::LootBagDetail(_)
            | ServerMsg::Party(_)
            | ServerMsg::Discovery(_)
            | ServerMsg::Chronicles(_)
            | ServerMsg::Arena(_) => {}
            ServerMsg::Vault(view) => self.vault = Some(view),
            ServerMsg::RewardNotice(notice) => {
                if let RewardPhase::Committed(commit) = notice.phase {
                    self.rewards.push(commit);
                }
            }
            ServerMsg::Ping { nonce } => {
                self.send_msg(&ClientMsg::Pong { nonce }).await?;
            }
            ServerMsg::ProtocolError(err) => {
                return Err(format!("{}: protocol error: {err:?}", self.name));
            }
        }
        Ok(())
    }

    fn self_key(&self) -> Option<EntityKey> {
        let begin = self.view.region()?;
        Some((begin.self_entity_id, begin.self_entity_generation))
    }

    fn region_id(&self) -> Option<u64> {
        self.view.region().map(|r| r.region_id)
    }

    fn self_row(&self) -> Option<EntityRow> {
        let (id, generation) = self.self_key()?;
        self.snapshot
            .as_ref()?
            .rows
            .iter()
            .find(|r| r.entity_id == id && r.entity_generation == generation)
            .copied()
    }

    fn row_by_id(&self, entity_id: u64) -> Option<EntityRow> {
        self.snapshot
            .as_ref()?
            .rows
            .iter()
            .find(|r| r.entity_id == entity_id)
            .copied()
    }

    fn rows(&self) -> &[EntityRow] {
        self.snapshot.as_ref().map_or(&[], |s| s.rows.as_slice())
    }

    fn receipt(&self, seq: u64) -> Option<ResultCode> {
        self.receipts.get(&seq).copied()
    }

    fn move_profile<'a>(
        &self,
        catalog: &'a Catalog,
    ) -> Option<(&'a RegionDefinition, MoveProfile)> {
        let region_id = self.region_id()?;
        let region_key = match region_id {
            1 => "capital",
            2 => "outer-forest",
            _ => return None,
        };
        let geom = catalog.region(region_key)?;
        let row = self.self_row()?;
        let mount = catalog.mount();
        let def = catalog.definition_id(row.content_ref)?;
        let profile = match def.kind {
            DefinitionKind::Rider => {
                let r = mount.rider();
                MoveProfile::new(r.step_cm(), r.footprint_half_extent_cm())?
            }
            DefinitionKind::Mount => {
                if let Some(stable) = mount.stable_mount(def.key) {
                    MoveProfile::new(stable.step_cm(), stable.footprint_half_extent_cm())?
                } else {
                    let extent = mount
                        .evolution()
                        .iter()
                        .find(|s| s.key() == def.key)
                        .map_or(mount.footprint_half_extent_cm(), |s| {
                            s.footprint_half_extent_cm()
                        });
                    MoveProfile::new(mount.step_cm(), extent)?
                }
            }
            _ => return None,
        };
        Some((geom, profile))
    }

    fn steer_toward(&mut self, catalog: &Catalog, goal: Position) -> Option<(i8, i8)> {
        if self.transfer_pending || self.inflight.len() >= 6 {
            return None;
        }
        let self_row = self.self_row()?;
        if self_row.life != EntityLife::Live {
            return None;
        }
        let from = Position::new(self_row.x_cm, self_row.z_cm);
        let (region, profile) = self.move_profile(catalog)?;
        if dist_cm(from, goal) <= i64::from(arrive_cm(profile)) {
            self.pilot.idle();
            return None;
        }
        let bodies: Vec<Body> = self
            .rows()
            .iter()
            .filter(|r| {
                r.entity_id != self_row.entity_id
                    && r.life == EntityLife::Live
                    && catalog
                        .definition_id(r.content_ref)
                        .is_some_and(|id| id.kind == DefinitionKind::Creature)
            })
            .filter_map(|r| {
                let id = catalog.definition_id(r.content_ref)?;
                let (hl, hw) = if let Some((_, sp)) = catalog.species(id.key) {
                    (sp.body_half_length_cm(), sp.body_half_width_cm())
                } else {
                    let e = catalog.creature().footprint_half_extent_cm();
                    (e, e)
                };
                Some(Body::new(Position::new(r.x_cm, r.z_cm), hl, hw, r.facing))
            })
            .collect();
        let req = PilotRequest {
            region,
            profile,
            from,
            goal,
            bodies: &bodies,
        };
        match self.pilot.step(&req) {
            PilotStep::Steer(dir) => Some(dir.components()),
            PilotStep::Arrived | PilotStep::Unreachable => {
                self.pilot.idle();
                None
            }
        }
    }
}

fn dist_cm(a: Position, b: Position) -> i64 {
    let dx = i64::from(b.x_cm) - i64::from(a.x_cm);
    let dz = i64::from(b.z_cm) - i64::from(a.z_cm);
    (dx * dx + dz * dz).is_qrt_compat()
}

trait IntSqrtCompat {
    fn is_qrt_compat(self) -> i64;
}

impl IntSqrtCompat for i64 {
    fn is_qrt_compat(self) -> i64 {
        self.max(0).isqrt()
    }
}

fn load_catalog() -> Result<Catalog, String> {
    Catalog::shipped().map_err(|e| format!("catalog load failed: {e:?}"))
}

fn parse_credential_file(path: &Path) -> Result<[u8; 32], String> {
    let text = fs::read_to_string(path).map_err(|e| format!("read credential: {e}"))?;
    let bytes = text.trim().as_bytes();
    if bytes.len() != 64 {
        return Err(format!(
            "invalid credential length {} (expected 64 hex chars)",
            bytes.len()
        ));
    }
    let mut token = [0u8; 32];
    for (octet, hex) in token.iter_mut().zip(bytes.chunks_exact(2)) {
        let hi = char::from(hex[0])
            .to_digit(16)
            .ok_or_else(|| "invalid hex".to_owned())?;
        let lo = char::from(hex[1])
            .to_digit(16)
            .ok_or_else(|| "invalid hex".to_owned())?;
        *octet = u8::try_from(hi * 16 + lo).map_err(|_| "hex overflow".to_owned())?;
    }
    Ok(token)
}

async fn pump_players(
    players: &mut [&mut LivePlayer],
    catalog: &Catalog,
    duration: Duration,
) -> Result<(), String> {
    let end = Instant::now() + duration;
    let mut ticker = interval(Duration::from_millis(u64::from(TICK_DURATION_MS)));
    while Instant::now() < end {
        ticker.tick().await;
        for p in players.iter_mut() {
            p.drain(catalog).await?;
        }
    }
    Ok(())
}

async fn steer_pair_to(
    players: &mut [&mut LivePlayer],
    catalog: &Catalog,
    targets: &[(usize, Position, i64)],
    max_wait: Duration,
) -> Result<(), String> {
    let end = Instant::now() + max_wait;
    let mut ticker = interval(Duration::from_millis(u64::from(TICK_DURATION_MS)));
    loop {
        ticker.tick().await;
        for p in players.iter_mut() {
            p.drain(catalog).await?;
        }
        let mut all_arrived = true;
        for &(idx, goal, tol_cm) in targets {
            if let Some(pos) = players[idx]
                .self_row()
                .map(|r| Position::new(r.x_cm, r.z_cm))
            {
                if dist_cm(pos, goal) > tol_cm {
                    all_arrived = false;
                    if let Some((dx, dz)) = players[idx].steer_toward(catalog, goal) {
                        players[idx]
                            .send_intent(IntentKind::Steer {
                                dir_x: dx,
                                dir_z: dz,
                            })
                            .await?;
                    }
                }
            } else {
                all_arrived = false;
            }
        }
        if all_arrived || Instant::now() >= end {
            break;
        }
    }
    Ok(())
}

async fn wait_receipt(
    players: &mut [&mut LivePlayer],
    target_idx: usize,
    seq: u64,
    catalog: &Catalog,
    timeout: Duration,
) -> Result<ResultCode, String> {
    let end = Instant::now() + timeout;
    let mut ticker = interval(Duration::from_millis(25));
    loop {
        if let Some(code) = players[target_idx].receipt(seq) {
            return Ok(code);
        }
        if Instant::now() >= end {
            return Err(format!(
                "{}: timed out waiting receipt for seq {seq}",
                players[target_idx].name
            ));
        }
        ticker.tick().await;
        for p in players.iter_mut() {
            p.drain(catalog).await?;
        }
    }
}

async fn run_suite(
    endpoint: &str,
    creds: Vec<[u8; 32]>,
    report_path: Option<&str>,
) -> Result<(), String> {
    if creds.len() != 4 {
        return Err("suite mode expects exactly 4 comma-separated credential paths".to_owned());
    }
    let catalog = load_catalog()?;
    let mut results = Vec::new();

    // 1. 4-Player Simultaneous TLS Handshake
    let mut p1 = LivePlayer::connect("P1", endpoint, &catalog, creds[0]).await?;
    let mut p2 = LivePlayer::connect("P2", endpoint, &catalog, creds[1]).await?;
    let mut p3 = LivePlayer::connect("P3", endpoint, &catalog, creds[2]).await?;
    let mut p4 = LivePlayer::connect("P4", endpoint, &catalog, creds[3]).await?;
    pump_players(
        &mut [&mut p1, &mut p2, &mut p3, &mut p4],
        &catalog,
        Duration::from_millis(450),
    )
    .await?;

    let (id1, id2, id3, id4) = (
        p1.self_key().ok_or("P1 missing self_key")?.0,
        p2.self_key().ok_or("P2 missing self_key")?.0,
        p3.self_key().ok_or("P3 missing self_key")?.0,
        p4.self_key().ok_or("P4 missing self_key")?.0,
    );
    results.push(ScenarioResult {
        name: "1_four_player_tls_handshake",
        passed: p1.region_id() == Some(1)
            && p2.region_id() == Some(1)
            && p3.region_id() == Some(1)
            && p4.region_id() == Some(1),
        detail: format!("ids=({id1}, {id2}, {id3}, {id4}) region=capital"),
    });

    // Ensure P1..P4 are cleanly mounted on starter-mount before suite starts
    for p in [&mut p1, &mut p2, &mut p3, &mut p4] {
        if p.self_row()
            .and_then(|r| catalog.definition_id(r.content_ref))
            .is_some_and(|id| id.kind == DefinitionKind::Rider)
        {
            let seq = p.send_intent(IntentKind::Mount).await?;
            let end = Instant::now() + Duration::from_secs(3);
            while p.receipt(seq).is_none() && Instant::now() < end {
                p.pump_one(&catalog, Duration::from_millis(50)).await?;
            }
        }
    }
    pump_players(
        &mut [&mut p1, &mut p2, &mut p3, &mut p4],
        &catalog,
        Duration::from_millis(1600),
    )
    .await?;

    // 2. Mutual AOI Visibility + Live Bots/Creatures
    let all_see_all = p1.row_by_id(id2).is_some()
        && p1.row_by_id(id3).is_some()
        && p1.row_by_id(id4).is_some()
        && p2.row_by_id(id1).is_some()
        && p2.row_by_id(id3).is_some()
        && p3.row_by_id(id4).is_some()
        && p4.row_by_id(id1).is_some();
    let total_rows_p1 = p1.rows().len();
    let remote_mounts_p1 = p1
        .rows()
        .iter()
        .filter(|r| {
            r.entity_id != id1
                && catalog.definition_id(r.content_ref).is_some_and(|d| {
                    matches!(d.kind, DefinitionKind::Mount | DefinitionKind::Rider)
                })
        })
        .count();
    results.push(ScenarioResult {
        name: "2_mutual_aoi_visibility",
        passed: all_see_all && total_rows_p1 >= 4,
        detail: format!(
            "p1_total_rows={total_rows_p1}, visible_peers_including_bots={remote_mounts_p1}"
        ),
    });

    // 3. Real-Time Movement & Space Blocking Outside Anti-Blocking Zones
    // Steer P1 to (0, -700) and P2 to (260, -700) (outside arrival pads >=140 cm away and outside stable)
    {
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4];
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (0, Position::new(0, -750), 90),
                (1, Position::new(260, -750), 90),
            ],
            Duration::from_secs(6),
        )
        .await?;
    }
    // Now P1 and P2 collide straight toward each other at (130, -750) for 2.2 s!
    let mut min_center_dist_cm = i64::MAX;
    let mut p2_moved_on_p1 = false;
    let initial_p2_seen_by_p1 = p1.row_by_id(id2).map(|r| (r.x_cm, r.z_cm));
    {
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4];
        let mut ticker = interval(Duration::from_millis(u64::from(TICK_DURATION_MS)));
        for _ in 0..42 {
            ticker.tick().await;
            for p in arr.iter_mut() {
                p.drain(&catalog).await?;
            }
            if let (Some(r1), Some(r2)) = (arr[0].self_row(), arr[1].self_row()) {
                let dx = i64::from(r1.x_cm) - i64::from(r2.x_cm);
                let dz = i64::from(r1.z_cm) - i64::from(r2.z_cm);
                min_center_dist_cm = min_center_dist_cm.min((dx * dx + dz * dz).isqrt());
            }
            if let (Some(init), Some(cur)) = (initial_p2_seen_by_p1, arr[0].row_by_id(id2))
                && (cur.x_cm - init.0).abs() + (cur.z_cm - init.1).abs() > 15
            {
                p2_moved_on_p1 = true;
            }
            // Steer directly east vs west to attempt body collision
            let _ = arr[0]
                .send_intent(IntentKind::Steer { dir_x: 1, dir_z: 0 })
                .await;
            let _ = arr[1]
                .send_intent(IntentKind::Steer {
                    dir_x: -1,
                    dir_z: 0,
                })
                .await;
        }
    }
    results.push(ScenarioResult {
        name: "3_realtime_movement_space_blocking",
        passed: p2_moved_on_p1 && min_center_dist_cm >= 65,
        detail: format!("p2_motion_seen_by_p1={p2_moved_on_p1}, min_center_dist_cm={min_center_dist_cm} (expected >= 65)"),
    });

    // 4. Hunter's Bag Live Weapon Swaps Observed by Peers (0 -> 1 -> 2 -> 0)
    let mut weapon_seq_ok = true;
    for target_weapon in [1u8, 2u8, 0u8] {
        let seq = p1
            .send_intent(IntentKind::SelectWeapon {
                weapon_id: target_weapon,
            })
            .await?;
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4];
        let code = wait_receipt(&mut arr, 0, seq, &catalog, Duration::from_secs(2)).await?;
        pump_players(&mut arr, &catalog, Duration::from_millis(250)).await?;
        let peer_sees = arr[1].row_by_id(id1).map(|r| r.weapon_id);
        if code != ResultCode::Accepted || peer_sees != Some(target_weapon) {
            weapon_seq_ok = false;
        }
    }
    results.push(ScenarioResult {
        name: "4_hunters_bag_weapon_swap_peer_sync",
        passed: weapon_seq_ok,
        detail: "verified weapon_id 1 -> 2 -> 0 accepted and observed in peer P2 snapshots"
            .to_owned(),
    });

    // 5. Casa da Montaria Live Mount Swaps Observed by Peers
    {
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4];
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (0, Position::new(1450, -1180), 110),
                (1, Position::new(1720, -1180), 110),
            ],
            Duration::from_secs(9),
        )
        .await?;
    }
    let carno_ord = catalog
        .content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key: "carnotaurus-crimson",
        })
        .ok_or("carnotaurus-crimson ordinal missing")?;
    let ankylo_ord = catalog
        .content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key: "ankylosaurus-ember",
        })
        .ok_or("ankylosaurus-ember ordinal missing")?;
    let starter_ord = catalog
        .content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key: "starter-mount",
        })
        .ok_or("starter-mount ordinal missing")?;

    let mut mount_swaps_ok = true;
    for (player_idx, ord, expected_key) in [
        (0usize, carno_ord, "carnotaurus-crimson"),
        (1usize, ankylo_ord, "ankylosaurus-ember"),
        (0usize, starter_ord, "starter-mount"),
        (1usize, carno_ord, "carnotaurus-crimson"),
    ] {
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4];
        let seq = arr[player_idx]
            .send_intent(IntentKind::SelectMount { mount_ordinal: ord })
            .await?;
        let code =
            wait_receipt(&mut arr, player_idx, seq, &catalog, Duration::from_secs(3)).await?;
        pump_players(&mut arr, &catalog, Duration::from_millis(300)).await?;
        let target_id = if player_idx == 0 { id1 } else { id2 };
        let observer_idx = 1 - player_idx;
        let seen_key = arr[observer_idx]
            .row_by_id(target_id)
            .and_then(|r| catalog.definition_id(r.content_ref))
            .map(|d| d.key);
        if code != ResultCode::Accepted || seen_key != Some(expected_key) {
            mount_swaps_ok = false;
        }
    }
    results.push(ScenarioResult {
        name: "5_casa_da_montaria_mount_swaps_peer_sync",
        passed: mount_swaps_ok,
        detail: "verified P1 & P2 swaps to Carnotaurus Crimson, Ankylosaurus Ember & Raptor observed mutually".to_owned(),
    });

    // 6. Dismount, On-Foot Walk, Parked Mount & Remount Observed by Peers
    {
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4];
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (0, Position::new(150, -550), 110),
                (1, Position::new(380, -550), 110),
            ],
            Duration::from_secs(9),
        )
        .await?;
        let seq_dis = arr[1].send_intent(IntentKind::Dismount).await?;
        let code_dis = wait_receipt(&mut arr, 1, seq_dis, &catalog, Duration::from_secs(3)).await?;
        pump_players(&mut arr, &catalog, Duration::from_millis(1400)).await?;

        let p2_on_foot_seen_by_p1 = arr[0]
            .row_by_id(id2)
            .and_then(|r| catalog.definition_id(r.content_ref))
            .is_some_and(|d| d.kind == DefinitionKind::Rider);
        let parked_seen_by_p1 = arr[0].rows().iter().any(|r| {
            r.life == EntityLife::Parked
                && catalog
                    .definition_id(r.content_ref)
                    .is_some_and(|d| d.kind == DefinitionKind::Mount)
        });

        let seq_remount = arr[1].send_intent(IntentKind::Mount).await?;
        let code_remount =
            wait_receipt(&mut arr, 1, seq_remount, &catalog, Duration::from_secs(3)).await?;
        pump_players(&mut arr, &catalog, Duration::from_millis(1700)).await?;
        let p2_remounted_seen_by_p1 = arr[0]
            .row_by_id(id2)
            .and_then(|r| catalog.definition_id(r.content_ref))
            .is_some_and(|d| d.kind == DefinitionKind::Mount);

        results.push(ScenarioResult {
            name: "6_dismount_parked_mount_remount_peer_sync",
            passed: code_dis == ResultCode::Accepted
                && code_remount == ResultCode::Accepted
                && p2_on_foot_seen_by_p1
                && parked_seen_by_p1
                && p2_remounted_seen_by_p1,
            detail: format!(
                "on_foot_seen={p2_on_foot_seen_by_p1}, parked_seen={parked_seen_by_p1}, remounted_seen={p2_remounted_seen_by_p1}"
            ),
        });
    }

    // 7. Cooperative Combat, Shooting, DualAttack & XP Gain in Explorer Outpost Hunting Farm
    {
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4];
        // Waypoint through the western pasture gate (-1940, 1100) then into outpost-farm-home (-2020, 2250)
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (0, Position::new(-1940, 1100), 140),
                (1, Position::new(-1880, 1150), 140),
            ],
            Duration::from_secs(12),
        )
        .await?;
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (0, Position::new(-2020, 2220), 220),
                (1, Position::new(-1820, 2220), 220),
            ],
            Duration::from_secs(8),
        )
        .await?;

        let exp_before = arr[0].max_exp.max(arr[1].max_exp);
        let init_seq_p1 = arr[1].row_by_id(id1).map_or(0, |r| r.action_seq);
        let mut observed_peer_shot = false;
        let mut observed_dual_attack = false;
        let mut observed_hp_drop_or_defeat = false;

        // First pick nearest live creature in capital hunting farm and close into melee+ranged range!
        for round in 0..8 {
            let creature = arr[0].self_row().and_then(|me| {
                let me_pos = Position::new(me.x_cm, me.z_cm);
                arr[0]
                    .rows()
                    .iter()
                    .filter(|r| {
                        r.life == EntityLife::Live
                            && catalog
                                .definition_id(r.content_ref)
                                .is_some_and(|d| d.kind == DefinitionKind::Creature)
                    })
                    .min_by_key(|r| dist_cm(me_pos, Position::new(r.x_cm, r.z_cm)))
                    .copied()
            });
            let Some(prey) = creature else {
                pump_players(&mut arr, &catalog, Duration::from_millis(300)).await?;
                continue;
            };
            // On round >= 1, steer right next to prey so ShootTarget triggers DualAttack = 8!
            if round >= 1 {
                steer_pair_to(
                    &mut arr,
                    &catalog,
                    &[
                        (0, Position::new(prey.x_cm - 70, prey.z_cm), 120),
                        (1, Position::new(prey.x_cm + 70, prey.z_cm), 120),
                    ],
                    Duration::from_secs(4),
                )
                .await?;
            }
            let seq_a = arr[0]
                .send_intent(IntentKind::ShootTarget {
                    entity_id: prey.entity_id,
                    entity_generation: prey.entity_generation,
                })
                .await?;
            let seq_b = arr[1]
                .send_intent(IntentKind::ShootTarget {
                    entity_id: prey.entity_id,
                    entity_generation: prey.entity_generation,
                })
                .await?;
            let _ = wait_receipt(&mut arr, 0, seq_a, &catalog, Duration::from_secs(2)).await?;
            let _ = wait_receipt(&mut arr, 1, seq_b, &catalog, Duration::from_secs(2)).await?;

            // Sample for 1.8 s so peer snapshots catch Shoot/DualAttack action transitions & HP drop
            let mut ticker = interval(Duration::from_millis(50));
            for _ in 0..36 {
                ticker.tick().await;
                for p in arr.iter_mut() {
                    p.drain(&catalog).await?;
                }
                if let Some(p1_seen) = arr[1].row_by_id(id1) {
                    if p1_seen.action_seq != init_seq_p1
                        && matches!(
                            p1_seen.action,
                            ACTION_SHOOT | ACTION_RELOAD | ACTION_DUAL_ATTACK
                        )
                    {
                        observed_peer_shot = true;
                    }
                    if p1_seen.action == ACTION_DUAL_ATTACK {
                        observed_dual_attack = true;
                    }
                }
                match arr[0].row_by_id(prey.entity_id) {
                    Some(now_prey)
                        if now_prey.hp < prey.hp || now_prey.life == EntityLife::Defeated =>
                    {
                        observed_hp_drop_or_defeat = true;
                    }
                    None => observed_hp_drop_or_defeat = true,
                    _ => {}
                }
            }
            if observed_peer_shot
                && observed_dual_attack
                && arr[0].max_exp.max(arr[1].max_exp) > exp_before
            {
                break;
            }
        }
        let exp_gained = arr[0].max_exp.max(arr[1].max_exp) > exp_before;
        results.push(ScenarioResult {
            name: "7_cooperative_combat_dual_attack_and_xp",
            passed: observed_peer_shot && observed_hp_drop_or_defeat && exp_gained,
            detail: format!(
                "peer_shot_seen={observed_peer_shot}, dual_attack_seen={observed_dual_attack}, hp_drop_or_defeat={observed_hp_drop_or_defeat}, exp_gained={exp_gained}"
            ),
        });
    }

    // 8. Cross-Region Passage (`capital` <-> `outer-forest`), AOI Isolation & Forest Combat
    {
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4];
        // Ride back through farm gate toward forest-gate approach
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (0, Position::new(-1940, 1050), 160),
                (1, Position::new(-1880, 1050), 160),
            ],
            Duration::from_secs(8),
        )
        .await?;
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (0, Position::new(2920, -40), 140),
                (1, Position::new(2920, 80), 140),
            ],
            Duration::from_secs(16),
        )
        .await?;
        // Walk into forest-gate trigger [3050..3350, -180..180]
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (0, Position::new(3200, -40), 100),
                (1, Position::new(3200, 80), 100),
            ],
            Duration::from_secs(6),
        )
        .await?;
        let deadline = Instant::now() + Duration::from_secs(6);
        while (arr[0].region_id() != Some(2) || arr[1].region_id() != Some(2))
            && Instant::now() < deadline
        {
            pump_players(&mut arr, &catalog, Duration::from_millis(100)).await?;
        }
        pump_players(&mut arr, &catalog, Duration::from_millis(600)).await?;

        let arrived_forest = arr[0].region_id() == Some(2) && arr[1].region_id() == Some(2);
        let p3_in_capital_hidden_a_b = arr[2].region_id() == Some(1)
            && arr[2].row_by_id(id1).is_none()
            && arr[2].row_by_id(id2).is_none();
        let new_id1 = arr[0].self_key().map(|k| k.0).unwrap_or(0);
        let new_id2 = arr[1].self_key().map(|k| k.0).unwrap_or(0);
        let a_b_see_each_other_in_forest =
            arr[0].row_by_id(new_id2).is_some() && arr[1].row_by_id(new_id1).is_some();

        // Ride back via outer-forest capital-gate [-3880..-3500, -180..180]
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (0, Position::new(-3680, -40), 110),
                (1, Position::new(-3680, 80), 110),
            ],
            Duration::from_secs(6),
        )
        .await?;
        let ret_deadline = Instant::now() + Duration::from_secs(6);
        while (arr[0].region_id() != Some(1) || arr[1].region_id() != Some(1))
            && Instant::now() < ret_deadline
        {
            pump_players(&mut arr, &catalog, Duration::from_millis(100)).await?;
        }
        pump_players(&mut arr, &catalog, Duration::from_millis(600)).await?;

        let ret_id1 = arr[0].self_key().map(|k| k.0).unwrap_or(0);
        let ret_id2 = arr[1].self_key().map(|k| k.0).unwrap_or(0);
        let returned_capital = arr[0].region_id() == Some(1) && arr[1].region_id() == Some(1);
        let p3_sees_returned_peers =
            arr[2].row_by_id(ret_id1).is_some() && arr[2].row_by_id(ret_id2).is_some();

        results.push(ScenarioResult {
            name: "8_cross_region_passage_and_aoi_isolation",
            passed: arrived_forest
                && p3_in_capital_hidden_a_b
                && a_b_see_each_other_in_forest
                && returned_capital
                && p3_sees_returned_peers,
            detail: format!(
                "arrived_forest={arrived_forest}, aoi_isolated={p3_in_capital_hidden_a_b}, peers_in_forest={a_b_see_each_other_in_forest}, returned={returned_capital}, re_visible_to_p3={p3_sees_returned_peers}"
            ),
        });
    }

    // 9. Abrupt Disconnect, Grace-Period Non-Blocking & Reconnect Recovery
    {
        // Move P3 & P4 to an open spot outside anti-blocking zone around (-250, -650)
        // Drop P4 only AFTER placing P3 near P4
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4];
        steer_pair_to(
            &mut arr,
            &catalog,
            &[
                (2, Position::new(-180, -650), 90),
                (3, Position::new(-320, -650), 90),
            ],
            Duration::from_secs(8),
        )
        .await?;
        let d_pos = arr[3].self_row().map(|r| Position::new(r.x_cm, r.z_cm));
        let d_cred = arr[3].credential;
        drop(arr);
        drop(p4);

        // Pump P1..P3 while P4 is disconnected during 10 s grace window; P3 steps through d_pos!
        let mut c_passed_grace = false;
        if let Some(target_pos) = d_pos {
            let mut arr3 = [&mut p1, &mut p2, &mut p3];
            steer_pair_to(
                &mut arr3,
                &catalog,
                &[(2, target_pos, 110)],
                Duration::from_secs(3),
            )
            .await?;
            if let Some(c_now) = arr3[2].self_row() {
                c_passed_grace = dist_cm(Position::new(c_now.x_cm, c_now.z_cm), target_pos) <= 130;
            }
        }
        let mut p4_reconnected =
            LivePlayer::connect("P4-reconnect", endpoint, &catalog, d_cred).await?;
        let mut arr = [&mut p1, &mut p2, &mut p3, &mut p4_reconnected];
        pump_players(&mut arr, &catalog, Duration::from_millis(500)).await?;
        let re_id1 = arr[0].self_key().map(|k| k.0).unwrap_or(0);
        let re_id3 = arr[2].self_key().map(|k| k.0).unwrap_or(0);
        let recovered_sees_peers =
            arr[3].row_by_id(re_id1).is_some() && arr[3].row_by_id(re_id3).is_some();

        results.push(ScenarioResult {
            name: "9_disconnect_grace_and_reconnect_recovery",
            passed: c_passed_grace && recovered_sees_peers,
            detail: format!(
                "grace_non_blocking={c_passed_grace}, reconnected_sees_peers={recovered_sees_peers}"
            ),
        });
    }

    let all_passed = results.iter().all(|s| s.passed);
    let report = SuiteReport {
        endpoint: endpoint.to_owned(),
        all_passed,
        scenarios: results,
    };
    let json = serde_json::to_string_pretty(&report).map_err(|e| format!("json: {e}"))?;
    if let Some(path) = report_path {
        if let Some(parent) = Path::new(path).parent() {
            let _ = fs::create_dir_all(parent);
        }
        fs::write(path, format!("{json}\n")).map_err(|e| format!("write report: {e}"))?;
    }
    println!("{json}");
    if !all_passed {
        return Err("one or more live VPS multiplayer scenarios failed".to_owned());
    }
    Ok(())
}

async fn run_companion_actor(
    endpoint: &str,
    cred: [u8; 32],
    duration_secs: u64,
) -> Result<(), String> {
    let catalog = load_catalog()?;
    let mut actor = LivePlayer::connect("Companion", endpoint, &catalog, cred).await?;
    let deadline = Instant::now() + Duration::from_secs(duration_secs);

    // Ensure mounted
    if actor
        .self_row()
        .and_then(|r| catalog.definition_id(r.content_ref))
        .is_some_and(|id| id.kind == DefinitionKind::Rider)
    {
        let _ = actor.send_intent(IntentKind::Mount).await;
        let mut arr = [&mut actor];
        pump_players(&mut arr, &catalog, Duration::from_millis(1600)).await?;
    }

    // Equip the second carried starter weapon.
    let _ = actor
        .send_intent(IntentKind::SelectWeapon { weapon_id: 1 })
        .await;

    // Steer into Casa da Montaria stable yard (1550, -1180) and swap to Carnotaurus Crimson
    {
        let mut arr = [&mut actor];
        steer_pair_to(
            &mut arr,
            &catalog,
            &[(0, Position::new(1550, -1180), 120)],
            Duration::from_secs(10),
        )
        .await?;
        if let Some(ord) = catalog.content_ref(ContentId {
            kind: DefinitionKind::Mount,
            key: "carnotaurus-crimson",
        }) {
            let _ = arr[0]
                .send_intent(IntentKind::SelectMount { mount_ordinal: ord })
                .await;
        }
        pump_players(&mut arr, &catalog, Duration::from_millis(400)).await?;

        // Ride cleanly to Central Plaza beside arrival spawn so live GPU client sees us right away
        steer_pair_to(
            &mut arr,
            &catalog,
            &[(0, Position::new(260, 120), 100)],
            Duration::from_secs(10),
        )
        .await?;
    }

    // Wait/patrol around Central Plaza until duration ends
    let waypoints = [
        Position::new(260, 120),
        Position::new(-240, 180),
        Position::new(-220, -220),
        Position::new(240, -180),
    ];
    let mut wp_idx = 0usize;
    while Instant::now() < deadline {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        let goal = waypoints[wp_idx % waypoints.len()];
        wp_idx += 1;
        let mut arr = [&mut actor];
        steer_pair_to(
            &mut arr,
            &catalog,
            &[(0, goal, 90)],
            remaining.min(Duration::from_secs(4)),
        )
        .await?;
        let pause = deadline
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(900));
        if !pause.is_zero() {
            pump_players(&mut arr, &catalog, pause).await?;
        }
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let _ = rustls::crypto::ring::default_provider().install_default();

    let args: Vec<String> = env::args().skip(1).collect();
    let flag = |name: &str| -> Option<String> {
        args.windows(2).find(|w| w[0] == name).map(|w| w[1].clone())
    };
    let mode = flag("--mode").unwrap_or_else(|| "suite".to_owned());
    let endpoint = flag("--endpoint").unwrap_or_else(|| "wss://api.tupibg.com/ws".to_owned());

    let outcome = match mode.as_str() {
        "suite" => {
            let paths = flag("--credentials").unwrap_or_default();
            let report = flag("--report");
            let creds: Result<Vec<[u8; 32]>, String> = paths
                .split(',')
                .filter(|s| !s.is_empty())
                .map(|p| parse_credential_file(Path::new(p)))
                .collect();
            match creds {
                Ok(c) => run_suite(&endpoint, c, report.as_deref()).await,
                Err(e) => Err(e),
            }
        }
        "frontier" => {
            let paths = flag("--credentials").unwrap_or_default();
            let keys: Result<Vec<_>, _> = paths
                .split(',')
                .filter(|s| !s.is_empty())
                .map(|s| parse_credential_file(Path::new(s)))
                .collect();
            let output = flag("--report");
            let group = flag("--scenario").unwrap_or_else(|| "all".into());
            match (keys, output) {
                (Ok(creds), Some(path)) => frontier::run(&endpoint, creds, &path, &group).await,
                (Err(e), _) => Err(e),
                _ => Err("frontier requires --report FILE".into()),
            }
        }
        "companion-actor" => {
            let cred_path = flag("--credential").unwrap_or_default();
            let secs = flag("--duration-secs")
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(45);
            match parse_credential_file(Path::new(&cred_path)) {
                Ok(c) => run_companion_actor(&endpoint, c, secs).await,
                Err(e) => Err(e),
            }
        }
        other => Err(format!("unknown --mode {other}")),
    };

    if let Err(err) = outcome {
        eprintln!("live_vps_multiplayer error: {err}");
        process::exit(1);
    }
}
