//! Exercise the hosted monolith's public accounts, mail proof and game socket on disposable PostgreSQL.

#[cfg(unix)]
mod contract {
    use futures_util::{SinkExt, StreamExt};
    use serde_json::{Value, json};
    use std::{
        env, fs,
        net::TcpListener,
        os::unix::fs::PermissionsExt,
        path::PathBuf,
        process::{Child, Command, Stdio},
        time::Duration,
    };
    use tbg_world_protocol::{ClientMsg, Hello, ServerMsg, decode_server, encode_client};
    use tbg_world_server::{
        load_catalog,
        persistence::{DatabaseConfig, DatabasePurpose},
    };
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpStream,
        time::{sleep, timeout},
    };
    use tokio_postgres::{Client, NoTls};
    use tokio_tungstenite::{connect_async, tungstenite::Message};

    struct Host {
        process: Child,
        root: PathBuf,
        port: u16,
        digest: [u8; 32],
    }
    impl Drop for Host {
        fn drop(&mut self) {
            let _ = self.process.kill();
            let _ = self.process.wait();
            let _ = fs::remove_dir_all(&self.root);
        }
    }
    fn secret() -> String {
        let mut b = [0u8; 32];
        getrandom::fill(&mut b).unwrap();
        b.iter().map(|v| format!("{v:02x}")).collect()
    }
    fn token(text: &str) -> [u8; 32] {
        let mut out = [0; 32];
        for (n, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&text[2 * n..2 * n + 2], 16).unwrap()
        }
        out
    }
    impl Host {
        async fn start() -> (Self, Client) {
            let migrator =
                env::var("TBG_ORIGINS_TEST_MIGRATOR_URL").expect("disposable PostgreSQL required");
            let runtime =
                env::var("TBG_ORIGINS_TEST_RUNTIME_URL").expect("disposable PostgreSQL required");
            assert!(DatabaseConfig::parse_test(&migrator, DatabasePurpose::Migrate).is_ok());
            assert!(DatabaseConfig::parse_test(&runtime, DatabasePurpose::Runtime).is_ok());
            let (sql, connection) = tokio_postgres::connect(&migrator, NoTls).await.unwrap();
            tokio::spawn(connection);
            let content = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content");
            let digest = load_catalog(&content).unwrap().digest();
            let root = env::temp_dir().join(format!("tbg-account-test-{}", secret()));
            fs::create_dir(&root).unwrap();
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
            let relay = root.join("test-mail");
            fs::write(&relay,"#!/bin/sh\numask 077\ncat > \"$TEST_ACCOUNT_MAIL.tmp\" && mv \"$TEST_ACCOUNT_MAIL.tmp\" \"$TEST_ACCOUNT_MAIL\"\n").unwrap();
            fs::set_permissions(&relay, fs::Permissions::from_mode(0o700)).unwrap();
            let a = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = a.local_addr().unwrap().port();
            let b = TcpListener::bind("127.0.0.1:0").unwrap();
            let ops = b.local_addr().unwrap();
            drop((a, b));
            let command = || {
                let mut c = Command::new(env!("CARGO_BIN_EXE_tbg-world-server"));
                c.env("TBG_ORIGINS_DB_URL", &runtime)
                    .env("TBG_ORIGINS_MIGRATOR_URL", &migrator)
                    .env("TBG_ORIGINS_CONTENT_DIR", &content)
                    .env("TBG_ORIGINS_GAME_BIND", format!("127.0.0.1:{port}"))
                    .env("TBG_ORIGINS_OPS_BIND", ops.to_string())
                    .env(
                        "TBG_ORIGINS_ACCOUNT_ORIGIN",
                        format!("http://127.0.0.1:{port}"),
                    )
                    .env("TBG_ORIGINS_SENDMAIL", &relay)
                    .env("TEST_ACCOUNT_MAIL", root.join("mail"))
                    .stdout(Stdio::null())
                    .stderr(Stdio::null());
                c
            };
            assert!(command().arg("migrate").status().unwrap().success());
            let process = command().args(["serve", "--dev"]).spawn().unwrap();
            let host = Self {
                process,
                root,
                port,
                digest,
            };
            timeout(Duration::from_secs(8), async {
                while TcpStream::connect(("127.0.0.1", port)).await.is_err() {
                    sleep(Duration::from_millis(25)).await
                }
            })
            .await
            .unwrap();
            (host, sql)
        }
        async fn post(&self, form: Value, wanted: u16) -> Value {
            let body = form.to_string();
            let mut socket = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
            let header = format!(
                "POST /account/api HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nOrigin: http://127.0.0.1:{}\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n",
                self.port,
                self.port,
                body.len()
            );
            socket.write_all(header.as_bytes()).await.unwrap();
            socket.write_all(body.as_bytes()).await.unwrap();
            let mut data = String::new();
            timeout(Duration::from_secs(5), socket.read_to_string(&mut data))
                .await
                .unwrap()
                .unwrap();
            let (headers, body) = data.split_once("\r\n\r\n").unwrap();
            let status: u16 = headers.split_whitespace().nth(1).unwrap().parse().unwrap();
            assert_eq!(status, wanted, "account action {}", form["action"]);
            serde_json::from_str(body).unwrap_or(Value::Null)
        }
        async fn proof(&self, kind: &str) -> String {
            timeout(Duration::from_secs(4), async {
                loop {
                    if let Ok(mail) = fs::read_to_string(self.root.join("mail")) {
                        if let Some((_, value)) = mail.split_once(&format!("#{kind}=")) {
                            // The link ends its line; the message continues after it.
                            return value.split_whitespace().next().unwrap_or("").to_owned();
                        }
                    }
                    sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .unwrap()
        }
        async fn handshake(
            &self,
            session: &str,
            accepted: bool,
        ) -> tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>
        {
            let (mut ws, _) = connect_async(format!("ws://127.0.0.1:{}/ws", self.port))
                .await
                .unwrap();
            let hello = encode_client(&ClientMsg::Hello(Hello {
                catalog_digest: self.digest,
                dev_credential: token(session),
            }))
            .unwrap();
            ws.send(Message::Binary(hello.into())).await.unwrap();
            let message = timeout(Duration::from_secs(4), ws.next())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            match message {
                Message::Binary(bytes) => assert_eq!(
                    matches!(decode_server(&bytes), Ok(ServerMsg::Welcome(_))),
                    accepted
                ),
                Message::Close(_) => assert!(!accepted),
                _ => panic!("unexpected handshake response"),
            }
            ws
        }
    }
    type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<TcpStream>>;
    /// ADR-0035: an account from before onboarding existed: its explorer is complete and its
    /// coats become individuals at the next login. Saves account requests under the IP budget.
    /// With `version` 1 the explorer counts as onboarded under ADR-0035 but owns no dinosaur.
    async fn legacy(sql: &Client, character: &str, version: i16) {
        let id: i64 = character.parse().unwrap();
        sql.execute(
            "UPDATE tbg_origins.character_onboarding
             SET state='completed', completed_at=now(), config_version=$2
             WHERE character_id=$1",
            &[&id, &version],
        )
        .await
        .unwrap();
    }
    /// ADR-0035: a new explorer confirms its permanent human, starter Raptor and bow first.
    async fn onboard(host: &Host, session: &str, character: &str, appearance: &str) -> Value {
        host.post(
            json!({"action":"onboard","session":session,"character":character,
                   "appearance":appearance,"mount":"starter-mount","weapon":"arco-explorador"}),
            200,
        )
        .await
    }
    async fn next_binary(socket: &mut Socket) -> ServerMsg {
        timeout(Duration::from_secs(5), async {
            loop {
                match socket.next().await {
                    Some(Ok(Message::Binary(bytes))) => return decode_server(&bytes).unwrap(),
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => continue,
                    _ => panic!("game socket ended before replication"),
                }
            }
        })
        .await
        .unwrap()
    }
    async fn observe_skin(socket: &mut Socket, actor: u64, appearance: u8) {
        timeout(Duration::from_secs(5), async {
            loop {
                if let ServerMsg::Snapshot(view) = next_binary(socket).await
                    && view
                        .rows
                        .iter()
                        .any(|row| row.entity_id == actor && row.appearance == appearance)
                {
                    return;
                }
            }
        })
        .await
        .unwrap()
    }
    #[tokio::test]
    #[ignore = "requires scripts/origins-db-fixture.sh and disposable local mail"]
    async fn account_link_alone_confirms_and_sign_in_works_at_once() {
        let (host, sql) = Host::start().await;
        let password = secret();
        // Opening the emailed link alone confirms the account; signing in works at once, and a
        // second open of the same link confirms nothing.
        let linked_email = format!("linked-{}@example.invalid", &secret()[..10]);
        host.post(
            json!({"action":"register","email":linked_email,"password":password}),
            202,
        )
        .await;
        host.post(
            json!({"action":"login","email":linked_email,"password":password}),
            401,
        )
        .await;
        let link = host.proof("verify").await;
        host.post(json!({"action":"confirm","token":link}), 204)
            .await;
        host.post(json!({"action":"confirm","token":link}), 401)
            .await;
        host.post(
            json!({"action":"login","email":linked_email,"password":password}),
            200,
        )
        .await;
        // An expired link confirms nothing.
        let late_email = format!("late-{}@example.invalid", &secret()[..10]);
        host.post(
            json!({"action":"register","email":late_email,"password":password}),
            202,
        )
        .await;
        let late = loop {
            let late = host.proof("verify").await;
            if late != link {
                break late;
            }
            sleep(Duration::from_millis(20)).await;
        };
        sql.execute(
            "UPDATE tbg_origins.preview_pending SET expires_at=now()-interval '1 second' WHERE email=$1",
            &[&late_email],
        )
        .await
        .unwrap();
        host.post(json!({"action":"confirm","token":late}), 401)
            .await;
    }

    #[tokio::test]
    #[ignore = "requires scripts/origins-db-fixture.sh and disposable local mail"]
    async fn account_proof_key_sessions_and_real_game_admission() {
        let (host, sql) = Host::start().await;
        host.post(
            json!({"action":"key_register","key":secret(),"appearance":"unpublished"}),
            400,
        )
        .await;
        let email = format!("field-{}@example.invalid", &secret()[..12]);
        let password = secret();
        let new_password = secret();
        let registration = json!({"action":"register","email":email,"password":password,"appearance":"frontier_soldier"});
        host.post(registration.clone(), 202).await;
        let proof = host.proof("verify").await;
        host.post(registration, 202).await;
        host.post(
            json!({"action":"login","email":email,"password":password}),
            401,
        )
        .await;
        host.post(
            json!({"action":"verify","token":proof,"password":password}),
            204,
        )
        .await;
        host.post(
            json!({"action":"verify","token":proof,"password":password}),
            401,
        )
        .await;
        let unknown = host
            .post(
                json!({"action":"login","email":"unknown@example.invalid","password":password}),
                401,
            )
            .await;
        let wrong = host
            .post(
                json!({"action":"login","email":email,"password":new_password}),
                401,
            )
            .await;
        assert_eq!(unknown, wrong);
        let login = host
            .post(
                json!({"action":"login","email":email,"password":password}),
                200,
            )
            .await;
        let first = login["session"].as_str().unwrap();
        let row=sql.query_one("SELECT password_phc,session_digest FROM tbg_origins.preview_accounts WHERE email=$1",&[&email]).await.unwrap();
        assert!(
            row.get::<_, &str>(0)
                .starts_with("$argon2id$v=19$m=19456,t=2,p=1$")
        );
        assert!(row.get::<_, &[u8]>(1) != token(first));
        assert_eq!(login["appearance"], "frontier_soldier");
        legacy(&sql, login["character"].as_str().unwrap(), 0).await;
        let mut initial = host.handshake(first, true).await;
        let ServerMsg::RegionBegin(begin) = next_binary(&mut initial).await else {
            panic!("missing first login region")
        };
        observe_skin(&mut initial, begin.self_entity_id, 1).await;
        initial.close(None).await.ok();
        host.post(
            json!({"action":"forgot","email":"unknown@example.invalid"}),
            202,
        )
        .await;
        host.post(json!({"action":"forgot","email":email}), 202)
            .await;
        let reset = host.proof("reset").await;
        host.post(
            json!({"action":"reset","token":reset,"password":new_password}),
            204,
        )
        .await;
        host.post(
            json!({"action":"reset","token":reset,"password":password}),
            401,
        )
        .await;
        host.handshake(first, false).await;
        host.post(
            json!({"action":"login","email":email,"password":password}),
            401,
        )
        .await;
        host.post(
            json!({"action":"login","email":email,"password":new_password}),
            200,
        )
        .await;
        let expired_email = format!("expired-{}@example.invalid", &secret()[..10]);
        host.post(
            json!({"action":"register","email":expired_email,"password":password}),
            202,
        )
        .await;
        let expired_proof = host.proof("verify").await;
        sql.execute("UPDATE tbg_origins.preview_pending SET expires_at=now()-interval '1 second' WHERE email=$1",&[&expired_email]).await.unwrap();
        host.post(
            json!({"action":"verify","token":expired_proof,"password":password}),
            401,
        )
        .await;
        let key = secret();
        let next = secret();
        let login = host
            .post(
                json!({"action":"key_register","key":key,"appearance":"relic_scout"}),
                200,
            )
            .await;
        let session = login["session"].as_str().unwrap();
        let character = login["character"].as_str().unwrap();
        host.post(json!({"action":"appearance","session":session,"character":"999999999","appearance":"relic_scout"}),401).await;
        host.post(json!({"action":"appearance","session":session,"character":character,"appearance":"missing"}),400).await;
        assert_eq!(login["appearance"], "relic_scout");
        host.post(json!({"action":"check_session","session":session}), 204)
            .await;
        // An onboarded explorer that owns no dinosaur still enters and walks (ADR-0035).
        legacy(&sql, character, 1).await;
        let mut online = host.handshake(session, true).await;
        let ServerMsg::RegionBegin(begin) = next_binary(&mut online).await else {
            panic!("expected initial region")
        };
        observe_skin(&mut online, begin.self_entity_id, 2).await;
        let observer = host
            .post(
                json!({"action":"key_register","key":secret(),"appearance":"human_base"}),
                200,
            )
            .await;
        legacy(&sql, observer["character"].as_str().unwrap(), 0).await;
        let mut peer = host
            .handshake(observer["session"].as_str().unwrap(), true)
            .await;
        let ServerMsg::RegionBegin(peer_begin) = next_binary(&mut peer).await else {
            panic!("expected initial region for the explorer")
        };
        observe_skin(&mut peer, peer_begin.self_entity_id, 0).await;
        observe_skin(&mut peer, begin.self_entity_id, 2).await;
        let change = ClientMsg::Intent(tbg_world_protocol::Intent {
            client_seq: 1,
            region_epoch: begin.region_epoch,
            kind: tbg_world_protocol::IntentKind::SelectAppearance { ordinal: 1 },
        });
        online
            .send(Message::Binary(encode_client(&change).unwrap().into()))
            .await
            .unwrap();
        // ADR-0035: the human chosen at onboarding is permanent; the request changes nothing.
        observe_skin(&mut online, begin.self_entity_id, 2).await;
        observe_skin(&mut peer, begin.self_entity_id, 2).await;
        peer.close(None).await.ok();

        host.post(
            json!({"action":"key_rotate","session":session,"key":next}),
            204,
        )
        .await;
        timeout(Duration::from_secs(4), async {
            while let Some(Ok(message)) = online.next().await {
                if matches!(message, Message::Close(_)) {
                    break;
                }
            }
        })
        .await
        .unwrap();
        host.post(json!({"action":"key_login","key":key}), 401)
            .await;
        host.post(json!({"action":"key_register","key":key}), 401)
            .await;
        let fresh = host
            .post(json!({"action":"key_login","key":next}), 200)
            .await;
        // ADR-0035: the in-game request above left the onboarding human in place.
        assert_eq!(fresh["appearance"], "relic_scout");
        assert_eq!(fresh["character"], character);
        let session = fresh["session"].as_str().unwrap();
        sql.execute("UPDATE tbg_origins.preview_accounts SET session_expires=now()-interval '1 second' WHERE character_id=$1",&[&character.parse::<i64>().unwrap()]).await.unwrap();
        host.handshake(session, false).await;
        host.post(json!({"action":"check_session","session":session}), 401)
            .await;
        let fresh = host
            .post(json!({"action":"key_login","key":next}), 200)
            .await;
        host.post(
            json!({"action":"key_revoke","session":fresh["session"]}),
            204,
        )
        .await;
        host.post(json!({"action":"key_login","key":next}), 401)
            .await;
    }

    async fn stable_ledger(socket: &mut Socket) -> tbg_world_protocol::StableView {
        timeout(Duration::from_secs(5), async {
            loop {
                if let ServerMsg::Stable(view) = next_binary(socket).await
                    && !view.individuals.is_empty()
                {
                    return view;
                }
            }
        })
        .await
        .unwrap()
    }

    #[tokio::test]
    #[ignore = "requires scripts/origins-db-fixture.sh"]
    async fn adr0035_onboarding_grants_one_permanent_explorer_and_raptor() {
        let (host, sql) = Host::start().await;
        let login = host
            .post(
                json!({"action":"key_register","key":secret(),"appearance":"human_base"}),
                200,
            )
            .await;
        let session = login["session"].as_str().unwrap();
        let character = login["character"].as_str().unwrap();
        let status = host
            .post(
                json!({"action":"onboarding","session":session,"character":character}),
                200,
            )
            .await;
        assert_eq!(status["state"], "required");
        // The world refuses an explorer who has not chosen yet.
        host.handshake(session, false).await;
        // Only catalog starters are accepted.
        host.post(
            json!({"action":"onboard","session":session,"character":character,
                   "appearance":"relic_scout","mount":"starter-mount","weapon":"mosquete-cacador-alfa"}),
            401,
        )
        .await;
        let first = onboard(&host, session, character, "relic_scout").await;
        let receipt = &first["receipt"];
        assert_eq!(first["state"], "completed");
        assert_eq!(receipt["mount"], "starter-mount");
        assert_eq!(receipt["weapon"], "arco-explorador");
        assert_eq!(receipt["level"], 1);
        assert!(
            receipt.get("seed").is_none(),
            "the seed never leaves the server"
        );
        // A retry with other choices returns the same explorer, Raptor and genes.
        let again = host
            .post(
                json!({"action":"onboard","session":session,"character":character,
                       "appearance":"frontier_soldier","mount":"starter-mount","weapon":"arco-explorador"}),
                200,
            )
            .await;
        assert_eq!(again, first, "no reroll");
        let id: i64 = character.parse().unwrap();
        let rows = sql
            .query(
                "SELECT instance_id, vitality, strength, resistance, agility, octet_length(seed),
                        origin, saddle_item_id
                 FROM tbg_origins.mount_instances WHERE owner_character_id = $1",
                &[&id],
            )
            .await
            .unwrap();
        assert_eq!(rows.len(), 1, "exactly one starter dinosaur");
        let genes: Vec<i64> = (1..=4)
            .map(|i| i64::from(rows[0].get::<_, i16>(i)))
            .collect();
        assert_eq!(receipt["genes"], json!(genes));
        assert_eq!(rows[0].get::<_, i32>(5), 32);
        assert_eq!(rows[0].get::<_, &str>(6), "starter");
        // ECO05 (ADR-0040): the starter saddle is one bound instance installed on the dinosaur,
        // never a right on the animal.
        assert_eq!(rows[0].get::<_, Option<&str>>(7), None);
        let saddles = sql
            .query(
                "SELECT i.item_id, i.origin, i.bound, i.location_kind, e.slot
                 FROM tbg_origins.mount_equipment e
                 JOIN tbg_origins.item_instances i USING (instance_id)
                 WHERE e.mount_instance_id = $1",
                &[&rows[0].get::<_, i64>(0)],
            )
            .await
            .unwrap();
        assert_eq!(saddles.len(), 1, "exactly one starter saddle");
        assert_eq!(
            (
                saddles[0].get::<_, &str>(0),
                saddles[0].get::<_, &str>(1),
                saddles[0].get::<_, bool>(2),
                saddles[0].get::<_, &str>(3),
                saddles[0].get::<_, &str>(4),
            ),
            ("raptor_saddle", "starter", true, "Equipment", "saddle")
        );
        // ECO04 (ADR-0039): the starter bow is one bound instance on the belt; no mask grants.
        let vault = sql
            .query_one(
                "SELECT carried, entitled FROM tbg_origins.outpost_vaults WHERE character_id = $1",
                &[&id],
            )
            .await
            .unwrap();
        assert_eq!((vault.get::<_, i32>(0), vault.get::<_, i32>(1)), (0, 0));
        let weapons = sql
            .query(
                "SELECT i.item_id, i.origin, i.bound, i.durability, i.location_kind
                 FROM tbg_origins.item_instances i
                 JOIN tbg_origins.inventory_slots s USING (instance_id)
                 WHERE i.owner_character_id = $1",
                &[&id],
            )
            .await
            .unwrap();
        assert_eq!(weapons.len(), 1, "only the starter weapon");
        assert_eq!(
            (
                weapons[0].get::<_, &str>(0),
                weapons[0].get::<_, &str>(1),
                weapons[0].get::<_, bool>(2),
                weapons[0].get::<_, i32>(3),
                weapons[0].get::<_, &str>(4),
            ),
            ("arco_explorador", "starter", true, 1200, "Inventory")
        );
        // The human is permanent.
        host.post(
            json!({"action":"appearance","session":session,"character":character,"appearance":"human_base"}),
            401,
        )
        .await;
        let instance: u64 = receipt["instance"].as_str().unwrap().parse().unwrap();
        for _ in 0..2 {
            // Each login (and the reconnect) sees the same individual.
            let mut ws = host.handshake(session, true).await;
            let ServerMsg::RegionBegin(begin) = next_binary(&mut ws).await else {
                panic!("expected the first region")
            };
            let ledger = stable_ledger(&mut ws).await;
            assert_eq!(ledger.individuals.len(), 1);
            let raptor = ledger.individuals[0];
            assert_eq!(raptor.instance_id, instance);
            assert_eq!(raptor.level, 1);
            assert_eq!(raptor.genes.map(i64::from).to_vec(), genes);
            assert_eq!(
                raptor.flags,
                tbg_world_protocol::INSTANCE_ACTIVE | tbg_world_protocol::INSTANCE_SADDLED
            );
            timeout(Duration::from_secs(5), async {
                loop {
                    if let ServerMsg::Snapshot(view) = next_binary(&mut ws).await
                        && let Some(me) = view
                            .rows
                            .iter()
                            .find(|r| r.entity_id == begin.self_entity_id)
                    {
                        assert_eq!(me.level, 1, "the ridden level is public");
                        assert_eq!(me.max_hp, raptor.max_hp);
                        assert_eq!(me.appearance & 0x7f, 2, "Aventureira");
                        return;
                    }
                }
            })
            .await
            .unwrap();
            ws.close(None).await.ok();
            sleep(Duration::from_millis(300)).await;
        }

        // A second explorer sees the first one's public level and the farm's wild levels, and
        // receives only its own ledger.
        let catalog =
            load_catalog(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")).unwrap();
        let other = host
            .post(
                json!({"action":"key_register","key":secret(),"appearance":"human_base"}),
                200,
            )
            .await;
        let other_session = other["session"].as_str().unwrap();
        onboard(
            &host,
            other_session,
            other["character"].as_str().unwrap(),
            "human_base",
        )
        .await;
        let mut first_ws = host.handshake(session, true).await;
        let ServerMsg::RegionBegin(first_begin) = next_binary(&mut first_ws).await else {
            panic!("expected the first explorer's region")
        };
        let mut second_ws = host.handshake(other_session, true).await;
        let ledger = stable_ledger(&mut second_ws).await;
        assert!(
            ledger
                .individuals
                .iter()
                .all(|row| row.instance_id != instance)
        );
        let juvenile = catalog
            .genetics()
            .unwrap()
            .wildlife("capybara-juvenile")
            .unwrap()
            .levels()
            .bounds()
            .unwrap();
        timeout(Duration::from_secs(8), async {
            let (mut saw_peer, mut saw_wild) = (false, false);
            while !(saw_peer && saw_wild) {
                if let ServerMsg::Snapshot(view) = next_binary(&mut second_ws).await {
                    for row in &view.rows {
                        if row.entity_id == first_begin.self_entity_id {
                            assert_eq!(row.level, 1, "a peer's ridden level is public");
                            saw_peer = true;
                        }
                        let kind = catalog
                            .definition_id(row.content_ref)
                            .map(|id| (id.kind, id.key));
                        if let Some((
                            tbg_world_core::content::DefinitionKind::Creature,
                            "capybara-juvenile",
                        )) = kind
                        {
                            assert!(
                                (juvenile.0..=juvenile.1).contains(&row.level),
                                "wild level {}",
                                row.level
                            );
                            saw_wild = true;
                        }
                    }
                }
            }
        })
        .await
        .expect("the peer and a wild juvenile capybara are in view with their levels");
    }
    /// ADR-0047: two valid looks, one recipe outside the shipped catalog and one malformed text.
    fn looks() -> (
        tbg_world_core::CharacterAppearance,
        tbg_world_core::CharacterAppearance,
        String,
        String,
    ) {
        use tbg_world_core::{BodyFrame, CharacterAppearance};
        let first = CharacterAppearance {
            frame: BodyFrame::Feminine,
            preset: 1,
            skin_tone: 5,
            eye_color: 2,
            hair_style: 3,
            hair_color: 4,
            freckles: 30,
            ..CharacterAppearance::default()
        };
        let second = CharacterAppearance {
            skin_tone: 9,
            hair_style: 11,
            beard_style: 2,
            ..CharacterAppearance::default()
        };
        let unknown = CharacterAppearance {
            skin_tone: 16,
            ..CharacterAppearance::default()
        };
        (
            first,
            second,
            unknown.to_hex(),
            first.to_hex().to_uppercase(),
        )
    }

    /// Every row the explorer owns besides its look, as text: kit, genes, gear, inventory,
    /// wallet, experience and onboarding receipt.
    async fn holdings(sql: &Client, character: i64) -> Vec<String> {
        let mut all = Vec::new();
        for (table, filter) in [
            ("mount_instances", "owner_character_id"),
            ("item_instances", "owner_character_id"),
            ("inventory_slots", "character_id"),
            ("outpost_vaults", "character_id"),
            ("character_balances", "character_id"),
            ("wallet_accounts", "character_id"),
            ("mount_experience", "character_id"),
            ("character_mounts", "character_id"),
            ("character_progression", "character_id"),
            ("character_onboarding", "character_id"),
            ("characters", "character_id"),
        ] {
            let query =
                format!("SELECT to_jsonb(t)::text FROM tbg_origins.{table} t WHERE {filter} = $1");
            let mut rows: Vec<String> = sql
                .query(&query, &[&character])
                .await
                .unwrap()
                .iter()
                .map(|row| format!("{table}: {}", row.get::<_, String>(0)))
                .collect();
            rows.sort();
            all.extend(rows);
        }
        let gear = sql
            .query(
                "SELECT to_jsonb(e)::text FROM tbg_origins.mount_equipment e
                 JOIN tbg_origins.mount_instances m ON m.instance_id = e.mount_instance_id
                 WHERE m.owner_character_id = $1 ORDER BY 1",
                &[&character],
            )
            .await
            .unwrap();
        all.extend(gear.iter().map(|row| row.get::<_, String>(0)));
        let legacy = sql
            .query_one(
                "SELECT appearance_id FROM tbg_origins.preview_accounts WHERE character_id = $1",
                &[&character],
            )
            .await
            .unwrap();
        all.push(legacy.get::<_, String>(0));
        all
    }

    /// The stored identity rows: recipe, revision and origin.
    async fn identity_rows(sql: &Client, character: i64) -> Vec<(Vec<u8>, i32, String)> {
        sql.query(
            "SELECT recipe, revision, origin FROM tbg_origins.character_appearance
             WHERE world_id = 1 AND character_id = $1",
            &[&character],
        )
        .await
        .unwrap()
        .iter()
        .map(|row| (row.get(0), row.get(1), row.get(2)))
        .collect()
    }

    /// Reads the socket for `window` and returns every appearance notice for `actor`, after
    /// asserting its row showed the custom ordinal at least once.
    async fn custom_look(
        socket: &mut Socket,
        actor: u64,
        window: Duration,
    ) -> Vec<tbg_world_protocol::AppearanceNotice> {
        let deadline = tokio::time::Instant::now() + window;
        let (mut notices, mut shown) = (Vec::new(), false);
        while let Ok(message) = tokio::time::timeout_at(deadline, next_binary(socket)).await {
            match message {
                ServerMsg::Appearance(notice) if notice.entity_id == actor => notices.push(notice),
                ServerMsg::Snapshot(view) => {
                    shown |= view.rows.iter().any(|row| {
                        row.entity_id == actor
                            && row.appearance & 0x7f == tbg_world_protocol::APPEARANCE_CUSTOM
                    })
                }
                _ => {}
            }
        }
        assert!(shown, "the custom ordinal never reached a row");
        notices
    }

    /// Sends one SelectAppearance and returns its receipt.
    async fn select_appearance(
        socket: &mut Socket,
        epoch: u64,
        ordinal: u8,
    ) -> tbg_world_protocol::ResultCode {
        let change = ClientMsg::Intent(tbg_world_protocol::Intent {
            client_seq: 1,
            region_epoch: epoch,
            kind: tbg_world_protocol::IntentKind::SelectAppearance { ordinal },
        });
        socket
            .send(Message::Binary(encode_client(&change).unwrap().into()))
            .await
            .unwrap();
        timeout(Duration::from_secs(5), async {
            loop {
                if let ServerMsg::IntentResult(result) = next_binary(socket).await
                    && result.client_seq == 1
                {
                    return result.result_code;
                }
            }
        })
        .await
        .unwrap()
    }

    #[tokio::test]
    #[ignore = "requires scripts/origins-db-fixture.sh"]
    async fn adr0049_every_starter_pair_grants_its_fitted_saddle_and_weapon() {
        let (host, sql) = Host::start().await;
        let mounts = [
            ("starter-mount", "raptor_saddle"),
            ("parasaurolophus", "parasaurolophus_saddle"),
            ("triceratops", "triceratops_saddle"),
        ];
        let weapons = [
            ("arco-explorador", "arco_explorador"),
            ("besta-aprendiz", "besta_aprendiz"),
            ("bacamarte-aprendiz", "bacamarte_aprendiz"),
        ];
        for (mount, saddle) in mounts {
            let mut last = String::new();
            for (weapon, item) in weapons {
                let login = host
                    .post(
                        json!({"action":"key_register","key":secret(),"appearance":"human_base"}),
                        200,
                    )
                    .await;
                let session = login["session"].as_str().unwrap();
                let character = login["character"].as_str().unwrap();
                let done = host
                    .post(
                        json!({"action":"onboard","session":session,"character":character,
                               "appearance":"human_base","mount":mount,"weapon":weapon}),
                        200,
                    )
                    .await;
                last = session.to_owned();
                let pair = format!("{mount} + {weapon}");
                assert_eq!(done["state"], "completed", "{pair}");
                assert_eq!(
                    (
                        done["receipt"]["mount"].as_str(),
                        done["receipt"]["weapon"].as_str()
                    ),
                    (Some(mount), Some(weapon)),
                    "{pair}"
                );
                assert_eq!(done["receipt"]["level"], 1, "{pair}");
                let id: i64 = character.parse().unwrap();
                let gear = sql
                    .query(
                        "SELECT i.item_id, i.bound FROM tbg_origins.mount_instances m
                         JOIN tbg_origins.mount_equipment e ON e.mount_instance_id = m.instance_id
                         JOIN tbg_origins.item_instances i ON i.instance_id = e.instance_id
                         WHERE m.owner_character_id = $1 AND m.mount_content_id = $2",
                        &[&id, &mount],
                    )
                    .await
                    .unwrap();
                assert_eq!(gear.len(), 1, "{pair}: one dinosaur wearing one saddle");
                assert_eq!(
                    (gear[0].get::<_, &str>(0), gear[0].get::<_, bool>(1)),
                    (saddle, true),
                    "{pair}"
                );
                let bag = sql
                    .query(
                        "SELECT i.item_id, i.bound, i.durability, i.max_durability
                         FROM tbg_origins.item_instances i
                         JOIN tbg_origins.inventory_slots s USING (instance_id)
                         WHERE i.owner_character_id = $1",
                        &[&id],
                    )
                    .await
                    .unwrap();
                assert_eq!(bag.len(), 1, "{pair}: only the starter weapon");
                assert_eq!(
                    (
                        bag[0].get::<_, &str>(0),
                        bag[0].get::<_, bool>(1),
                        bag[0].get::<_, i32>(2),
                        bag[0].get::<_, i32>(3),
                    ),
                    (item, true, 1200, 1200),
                    "{pair}"
                );
            }
            // The world admits the explorer on its own saddled dinosaur at level 1.
            let mut ws = host.handshake(&last, true).await;
            let ledger = stable_ledger(&mut ws).await;
            assert_eq!(ledger.individuals.len(), 1, "{mount}");
            assert_eq!(ledger.individuals[0].level, 1, "{mount}");
            assert_eq!(
                ledger.individuals[0].flags,
                tbg_world_protocol::INSTANCE_ACTIVE | tbg_world_protocol::INSTANCE_SADDLED,
                "{mount}"
            );
            ws.close(None).await.ok();
        }
    }

    #[tokio::test]
    #[ignore = "requires scripts/origins-db-fixture.sh"]
    async fn adr0047_onboarding_records_the_identity_and_peers_receive_it_once() {
        let (host, sql) = Host::start().await;
        let (look, other_look, unknown, malformed) = looks();
        let login = host
            .post(
                json!({"action":"key_register","key":secret(),"appearance":"human_base"}),
                200,
            )
            .await;
        let session = login["session"].as_str().unwrap();
        let character = login["character"].as_str().unwrap();
        let id: i64 = character.parse().unwrap();
        assert_eq!(login["custom_look"], false);
        let status = host
            .post(
                json!({"action":"onboarding","session":session,"character":character}),
                200,
            )
            .await;
        assert_eq!(status["identity"], Value::Null);
        assert_eq!(status["identity_setup"], "required");
        // A new explorer chooses its look with its starters, never through the legacy action.
        host.post(
            json!({"action":"identity","session":session,"identity":look.to_hex()}),
            401,
        )
        .await;
        let onboard_with = |identity: &str| {
            json!({"action":"onboard","session":session,"character":character,
                   "appearance":"relic_scout","mount":"starter-mount","weapon":"arco-explorador",
                   "identity":identity})
        };
        host.post(onboard_with(&malformed), 400).await;
        host.post(onboard_with(&unknown), 401).await;
        assert_eq!(identity_rows(&sql, id).await, []);
        let first = host.post(onboard_with(&look.to_hex()), 200).await;
        assert_eq!(first["state"], "completed");
        assert_eq!(first["identity"]["recipe"], look.to_hex());
        assert_eq!(first["identity"]["revision"], 1);
        assert_eq!(first["identity_setup"], "done");
        assert_eq!(first["receipt"]["mount"], "starter-mount");
        // One transaction recorded the explorer and its look; a retry with another look
        // returns the stored one.
        let again = host.post(onboard_with(&other_look.to_hex()), 200).await;
        assert_eq!(again, first, "no second look");
        let rows = identity_rows(&sql, id).await;
        assert_eq!(rows, [(look.encode().to_vec(), 1, "onboarding".to_owned())]);
        let later = host
            .post(
                json!({"action":"identity","session":session,"identity":other_look.to_hex()}),
                200,
            )
            .await;
        assert_eq!(later, first, "the identity is permanent");
        assert_eq!(identity_rows(&sql, id).await, rows);
        host.post(
            json!({"action":"appearance","session":session,"character":character,"appearance":"human_base"}),
            401,
        )
        .await;

        // The explorer's own client and a peer receive the recipe once, beside the custom row.
        let mut own = host.handshake(session, true).await;
        let ServerMsg::RegionBegin(begin) = next_binary(&mut own).await else {
            panic!("expected the first region")
        };
        let observer = host
            .post(
                json!({"action":"key_register","key":secret(),"appearance":"human_base"}),
                200,
            )
            .await;
        let observer_id = observer["character"].as_str().unwrap();
        legacy(&sql, observer_id, 0).await;
        let mut peer = host
            .handshake(observer["session"].as_str().unwrap(), true)
            .await;
        let ServerMsg::RegionBegin(peer_begin) = next_binary(&mut peer).await else {
            panic!("expected the observer's region")
        };
        let window = Duration::from_millis(1500);
        let mine = custom_look(&mut own, begin.self_entity_id, window).await;
        let seen = custom_look(&mut peer, begin.self_entity_id, window).await;
        for notices in [&mine, &seen] {
            assert_eq!(notices.len(), 1, "one notice per entity and revision");
            assert_eq!(notices[0].entity_generation, begin.self_entity_generation);
            assert_eq!(notices[0].revision, 1);
            assert_eq!(notices[0].recipe, look.encode());
        }
        // The observer keeps its legacy look and has no recipe to send.
        observe_skin(&mut own, peer_begin.self_entity_id, 0).await;
        // ADR-0047: the in-game picker cannot replace a custom look.
        assert_eq!(
            select_appearance(&mut own, begin.region_epoch, 1).await,
            tbg_world_protocol::ResultCode::RuleRejected
        );
        let after = custom_look(&mut peer, begin.self_entity_id, window).await;
        assert_eq!(after, [], "the look did not change, so nothing is resent");
        own.close(None).await.ok();
        peer.close(None).await.ok();
    }

    #[tokio::test]
    #[ignore = "requires scripts/origins-db-fixture.sh"]
    async fn adr0047_existing_explorers_customize_once_and_keep_everything_else() {
        let (host, sql) = Host::start().await;
        let (look, other_look, unknown, malformed) = looks();
        // An explorer onboarded before ADR-0047 owns a Raptor, a saddle and a bow.
        let login = host
            .post(
                json!({"action":"key_register","key":secret(),"appearance":"human_base"}),
                200,
            )
            .await;
        let session = login["session"].as_str().unwrap();
        let character = login["character"].as_str().unwrap();
        let id: i64 = character.parse().unwrap();
        let onboarded = onboard(&host, session, character, "relic_scout").await;
        assert_eq!(onboarded["identity"], Value::Null);
        assert_eq!(onboarded["identity_setup"], "available");
        let before = holdings(&sql, id).await;
        assert!(before.iter().any(|row| row.starts_with("mount_instances:")));
        assert!(before.iter().any(|row| row.starts_with("item_instances:")));
        let customize = |identity: &str| json!({"action":"identity","session":session,"character":character,"identity":identity});
        host.post(customize(&malformed), 400).await;
        host.post(customize(&unknown), 401).await;
        let first = host.post(customize(&look.to_hex()), 200).await;
        assert_eq!(first["identity"]["recipe"], look.to_hex());
        assert_eq!(first["identity"]["revision"], 1);
        assert_eq!(first["identity_setup"], "done");
        assert_eq!(first["receipt"], onboarded["receipt"]);
        // A retry, or a second look, returns the stored one.
        assert_eq!(host.post(customize(&look.to_hex()), 200).await, first);
        assert_eq!(host.post(customize(&other_look.to_hex()), 200).await, first);
        assert_eq!(
            identity_rows(&sql, id).await,
            [(look.encode().to_vec(), 1, "first_customization".to_owned())]
        );
        assert_eq!(
            holdings(&sql, id).await,
            before,
            "only the look was written"
        );

        // A pre-ADR-0035 explorer may still use the legacy picker until it customizes.
        let older_key = secret();
        let older = host
            .post(
                json!({"action":"key_register","key":older_key,"appearance":"human_base"}),
                200,
            )
            .await;
        let older_session = older["session"].as_str().unwrap();
        let older_character = older["character"].as_str().unwrap();
        legacy(&sql, older_character, 0).await;
        let picker = json!({"action":"appearance","session":older_session,
                            "character":older_character,"appearance":"frontier_soldier"});
        host.post(picker.clone(), 204).await;
        host.post(
            json!({"action":"identity","session":older_session,"identity":look.to_hex()}),
            200,
        )
        .await;
        host.post(picker, 401).await;
        // Sign-in tells the portal to show the custom look instead of the preset picker.
        let signed_in = host
            .post(json!({"action":"key_login","key":older_key}), 200)
            .await;
        assert_eq!(signed_in["custom_look"], true);
        assert_eq!(signed_in["appearance"], "frontier_soldier");
        // The world shows the custom ordinal and refuses the in-game picker.
        let mut ws = host
            .handshake(signed_in["session"].as_str().unwrap(), true)
            .await;
        let ServerMsg::RegionBegin(begin) = next_binary(&mut ws).await else {
            panic!("expected the first region")
        };
        let notices = custom_look(&mut ws, begin.self_entity_id, Duration::from_millis(800)).await;
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].recipe, look.encode());
        assert_eq!(
            select_appearance(&mut ws, begin.region_epoch, 2).await,
            tbg_world_protocol::ResultCode::RuleRejected
        );
        ws.close(None).await.ok();
        let older_id: i64 = older_character.parse().unwrap();
        let legacy_id = sql
            .query_one(
                "SELECT appearance_id FROM tbg_origins.preview_accounts WHERE character_id = $1",
                &[&older_id],
            )
            .await
            .unwrap();
        assert_eq!(legacy_id.get::<_, &str>(0), "frontier_soldier");
    }
}
