//! Six independent gameplay sessions with bounded, evidence-producing multiplayer scenarios.
//!
//! A disposable local cluster can be exercised with `scripts/origins-frontier-fixture.sh
//! SERVER CONTENT LIVE_EXAMPLE REPORT_DIR pvp|hunt|load`. Use the corresponding
//! `origins-frontier-staging.sh SSH_HOST ...` invocation to run the world privately
//! on a remote host with PostgreSQL 19. Both fixtures mint fresh private credentials.
//! To use six existing disposable accounts, run the example with `--mode frontier
//! --endpoint WS_URL --credentials FILE_A,FILE_B,FILE_C,FILE_D,FILE_E,FILE_F
//! --scenario pvp|hunt|load|all --report REPORT.json`. The delayed-reader case
//! pauses one observer's application reads while other players continue combat.

mod arsenal;
mod hunt;
mod pvp;

use super::*;
use serde_json::{Value, json};

type Check = Result<Value, String>;
const NAMES: [&str; 6] = ["alpha", "bravo", "charlie", "delta", "echo", "foxtrot"];

struct Crew<'a> {
    actors: Vec<LivePlayer>,
    catalog: &'a Catalog,
    endpoint: &'a str,
    report: &'a Path,
    results: Vec<Value>,
}

pub(super) async fn run(
    endpoint: &str,
    credentials: Vec<[u8; 32]>,
    output: &str,
    group: &str,
) -> Result<(), String> {
    if !matches!(group, "pvp" | "hunt" | "load" | "all" | "arsenal") {
        return Err("scenario must be all, pvp, hunt, load or arsenal".into());
    }
    if credentials.len() != 6 || credentials.iter().collect::<BTreeSet<_>>().len() != 6 {
        return Err("frontier requires six distinct temporary actor credentials".into());
    }
    let catalog = load_catalog()?;
    let mut crew = Crew {
        actors: vec![],
        catalog: &catalog,
        endpoint,
        report: Path::new(output),
        results: vec![],
    };
    for (name, key) in NAMES.into_iter().zip(credentials) {
        match LivePlayer::connect(name, endpoint, &catalog, key).await {
            Ok(actor) => crew.actors.push(actor),
            Err(e) => {
                crew.record("admission", Err(e))?;
                crew.close().await;
                return Err("admission failed; see report".into());
            }
        }
    }
    let identities: BTreeSet<_> = crew
        .actors
        .iter()
        .filter_map(|a| a.welcome.as_ref().map(|w| w.character_id))
        .collect();
    if identities.len() != 6 {
        crew.close().await;
        return Err("each temporary credential must authenticate a different character".into());
    }
    let baseline = crew
        .observe(Duration::from_secs(1))
        .await
        .and_then(|_| crew.agreement(&[0, 1, 2, 3, 4, 5]));
    crew.record("six_actor_aoi", baseline)?;
    if matches!(group, "all" | "pvp") {
        let result = pvp::run(&mut crew).await;
        if let Err(e) = result {
            crew.record("pvp_sequence", Err(e))?;
        }
    }
    if matches!(group, "all" | "hunt") {
        let result = hunt::run(&mut crew).await;
        if let Err(e) = result {
            crew.record("hunt_sequence", Err(e))?;
        }
    }
    if group == "arsenal" {
        if let Err(e) = arsenal::run(&mut crew).await {
            crew.record("arsenal_sequence", Err(e))?;
        }
    }
    if group == "load" {
        let seq = crew.actor_load().await;
        crew.record("six_actor_motion_load", seq)?;
    }
    crew.close().await;
    if crew.results.iter().all(|v| v["passed"] == true) {
        Ok(())
    } else {
        Err("one or more frontier cases failed; see report".into())
    }
}

impl Crew<'_> {
    fn record(&mut self, name: &str, result: Check) -> Result<(), String> {
        let passed = result.is_ok();
        let case = match result {
            Ok(value) => json!({"name":name,"passed":true,"evidence":value}),
            Err(why) => json!({"name":name,"passed":false,"error":why}),
        };
        self.results.push(case);
        let payload = json!({"endpoint":self.endpoint,"wire_minor":tbg_world_protocol::VERSION_MINOR,"all_passed":self.results.iter().all(|v|v["passed"]==true),"cases":self.results});
        fs::write(
            self.report,
            serde_json::to_vec_pretty(&payload).map_err(|e| e.to_string())?,
        )
        .map_err(|e| format!("write report: {e}"))?;
        println!("{name}: {}", if passed { "pass" } else { "fail" });
        Ok(())
    }
    async fn close(&mut self) {
        for actor in &mut self.actors {
            let _ =
                tokio::time::timeout(Duration::from_millis(450), actor.socket.close(None)).await;
        }
    }
    async fn observe(&mut self, d: Duration) -> Result<(), String> {
        let until = Instant::now() + d;
        loop {
            for actor in &mut self.actors {
                actor.drain(self.catalog).await?;
            }
            if Instant::now() >= until {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(16)).await;
        }
    }
    fn own(&self, i: usize) -> Result<EntityRow, String> {
        self.actors[i]
            .self_row()
            .ok_or_else(|| format!("{} has no authoritative self row", NAMES[i]))
    }
    fn position(&self, i: usize) -> Result<Position, String> {
        let r = self.own(i)?;
        Ok(Position::new(r.x_cm, r.z_cm))
    }
    fn region(&self, i: usize) -> Result<&RegionDefinition, String> {
        let key = match self.actors[i].region_id() {
            Some(1) => "capital",
            Some(2) => "outer-forest",
            _ => return Err("unknown actor region".into()),
        };
        self.catalog
            .region(key)
            .ok_or_else(|| "missing region".into())
    }
    fn same_actors(&self, viewer: usize, target: usize) -> Result<EntityKey, String> {
        if viewer == target || self.actors[viewer].region_id() != self.actors[target].region_id() {
            return Err("actor pair is not in the same region".into());
        }
        let k = self.actors[target]
            .self_key()
            .ok_or("target missing baseline")?;
        if !self.actors[viewer]
            .rows()
            .iter()
            .any(|r| (r.entity_id, r.entity_generation) == k && r.life == EntityLife::Live)
        {
            return Err(format!(
                "{} cannot see live {}",
                NAMES[viewer], NAMES[target]
            ));
        }
        Ok(k)
    }
    async fn command(&mut self, who: usize, kind: IntentKind) -> Result<ResultCode, String> {
        let seq = self.actors[who].send_intent(kind).await?;
        self.await_receipt(who, seq).await
    }
    async fn await_receipt(&mut self, who: usize, seq: u64) -> Result<ResultCode, String> {
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            self.observe(Duration::from_millis(25)).await?;
            if let Some(result) = self.actors[who].receipts.remove(&seq) {
                return Ok(result);
            }
        }
        Err(format!(
            "{} did not receive result for intention {seq}",
            NAMES[who]
        ))
    }
    async fn travel(
        &mut self,
        goals: &[(usize, Position)],
        tol: i64,
        limit: u64,
    ) -> Result<(), String> {
        let end = Instant::now() + Duration::from_secs(limit);
        let mut last = [None; 6];
        loop {
            self.observe(Duration::from_millis(45)).await?;
            let mut waiting = false;
            for &(i, goal) in goals {
                let Ok(pos) = self.position(i) else {
                    waiting = true;
                    continue;
                };
                let dir = if dist_cm(pos, goal) > tol {
                    waiting = true;
                    self.actors[i]
                        .steer_toward(self.catalog, goal)
                        .unwrap_or((0, 0))
                } else {
                    (0, 0)
                };
                if last[i] != Some(dir) {
                    self.actors[i]
                        .send_intent(IntentKind::Steer {
                            dir_x: dir.0,
                            dir_z: dir.1,
                        })
                        .await?;
                    last[i] = Some(dir);
                }
            }
            if !waiting {
                return Ok(());
            }
            if Instant::now() > end {
                for &(i, _) in goals {
                    let _ = self.actors[i]
                        .send_intent(IntentKind::Steer { dir_x: 0, dir_z: 0 })
                        .await;
                }
                return Err(format!(
                    "waypoint timeout {:?} positions {:?}",
                    goals,
                    goals
                        .iter()
                        .map(|(i, _)| self.position(*i))
                        .collect::<Vec<_>>()
                ));
            }
        }
    }
    fn agreement(&self, actors: &[usize]) -> Check {
        let agreed = self.actors[0]
            .history
            .iter()
            .rev()
            .find(|snap| {
                self.actors.iter().all(|p| {
                    p.history.iter().any(|o| {
                        o.server_tick == snap.server_tick
                            && p.region_id() == self.actors[0].region_id()
                    })
                })
            })
            .ok_or("no shared snapshot tick")?;
        let mut data = vec![];
        for &i in actors {
            let k = self.actors[i]
                .self_key()
                .ok_or("missing controlled lifetime")?;
            let signature = |s: &Snapshot| {
                s.rows
                    .iter()
                    .find(|r| (r.entity_id, r.entity_generation) == k)
                    .map(|r| (r.hp, r.action_seq, r.weapon_id, r.life as u8))
            };
            let expected = signature(agreed).ok_or("controlled actor missing in reference view")?;
            for watcher in &self.actors {
                let s = watcher
                    .history
                    .iter()
                    .find(|s| s.server_tick == agreed.server_tick)
                    .ok_or("missing matched tick")?;
                if signature(s) != Some(expected) {
                    return Err(format!(
                        "different HP/action sequence/weapon/life for {} on tick {}",
                        NAMES[i], agreed.server_tick
                    ));
                }
            }
            data.push(json!({"actor":NAMES[i],"hp":expected.0,"action_seq":expected.1,"weapon":expected.2,"life":expected.3}));
        }
        Ok(json!({"tick":agreed.server_tick,"observers":self.actors.len(),"states":data}))
    }
    async fn actor_load(&mut self) -> Check {
        let mut observed = 0;
        let start = Instant::now();
        let mut last = (0, 0);
        for n in 0..36 {
            let next = match n % 4 {
                0 => (0, 1),
                1 => (1, 0),
                2 => (0, -1),
                _ => (-1, 0),
            };
            for i in 0..self.actors.len() {
                self.actors[i]
                    .send_intent(IntentKind::Steer {
                        dir_x: next.0,
                        dir_z: next.1,
                    })
                    .await?;
            }
            self.observe(Duration::from_millis(400)).await?;
            self.agreement(&[0, 1, 2, 3, 4, 5])?;
            observed += 1;
            last = next;
        }
        for a in &mut self.actors {
            a.send_intent(IntentKind::Steer { dir_x: 0, dir_z: 0 })
                .await?;
        }
        Ok(
            json!({"windows":observed,"seconds":start.elapsed().as_secs_f32(),"sessions":6,"last_direction":last}),
        )
    }
}
