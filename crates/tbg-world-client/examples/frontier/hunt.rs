//! Catalog-driven cooperative hunts through the normal movement, shooting, reward and passage paths.

use super::*;

pub(super) async fn run(c: &mut Crew<'_>) -> Result<(), String> {
    if c.actors.iter().any(|p| p.region_id() != Some(1)) {
        return Err("hunts begin with fresh characters in capital".into());
    }
    for i in 0..4 {
        let _ = c
            .command(i, IntentKind::SelectWeapon { weapon_id: 0 })
            .await?;
    }
    let farm = c
        .catalog
        .region("capital")
        .ok_or("missing capital")?
        .spawn_pad_position("outpost-farm-home")
        .ok_or("farm has no home")?;
    c.travel(
        &[
            (0, Position::new(-1970, 1070)),
            (1, Position::new(-1850, 980)),
            (2, Position::new(-2090, 950)),
            (3, Position::new(-2130, 805)),
        ],
        70,
        40,
    )
    .await?;
    stage(c, farm).await?;
    let dismount = c.command(1, IntentKind::Dismount).await?;
    c.observe(Duration::from_secs(2)).await?;
    if dismount != ResultCode::Accepted || !is_foot(c, 1)? {
        return Err("second hunter failed to dismount".into());
    }
    let result = hunt_species(c, "capybara-juvenile", "capybara-juvenile", farm, 30).await;
    c.record("outpost_farm_mounted_and_on_foot_cooperative_hunt", result)?;
    remount(c, 1).await?;
    let passage = transfer(c, 2).await;
    c.record("hunting_party_forest_passage", passage)?;
    if c.actors.iter().take(4).any(|p| p.region_id() != Some(2)) {
        return Err("hunters did not enter outer forest".into());
    }
    for i in 0..4 {
        c.command(i, IntentKind::SelectWeapon { weapon_id: 1 })
            .await?;
    }
    let forest = c.catalog.region("outer-forest").ok_or("missing forest")?;
    let mut visits = Vec::new();
    for t in forest.territories() {
        let at = forest
            .spawn_pad_position(t.home_pad_key())
            .ok_or("territory missing center")?;
        for resident in t.residents() {
            let base = resident.species_key();
            visits.push((t.key().to_owned(), base.to_owned(), base.to_owned(), at));
            if let Some(elite) = forest.species_named(base).and_then(|s| s.elite()) {
                visits.push((
                    t.key().to_owned(),
                    elite.key().to_owned(),
                    base.to_owned(),
                    at,
                ));
            }
        }
    }
    let predator = c.catalog.creature();
    visits.push((
        "predator-den".into(),
        predator.key().into(),
        predator.key().into(),
        forest
            .spawn_pad_position(predator.home_pad_key())
            .ok_or("predator missing home")?,
    ));
    for (habitat, key, base, at) in visits {
        if let Ok(filter) = std::env::var("TBG_FRONTIER_HUNT_FILTER")
            && !filter.split(',').any(|f| {
                f == key
                    || f == habitat
                    || f.split_once('/') == Some((habitat.as_str(), key.as_str()))
            })
        {
            continue;
        }
        // Approach the territorial roost from the passage side. Crossing the entire flock
        // before a single hunter may fire leaves separated riders waiting inside its aggro radius.
        let approach = if habitat == "terror-bird-roost" {
            Position::new(at.x_cm, at.z_cm + 1870)
        } else {
            at
        };
        let result = match stage(c, approach).await {
            Ok(()) => hunt_species(c, &key, &base, at, if key == base { 85 } else { 260 }).await,
            Err(err) => Err(err),
        };
        c.record(&format!("hunt_{habitat}_{key}"), result)?;
    }
    let passage = transfer(c, 1).await;
    c.record("hunting_party_return_passage", passage)?;
    Ok(())
}

fn is_foot(c: &Crew<'_>, who: usize) -> Result<bool, String> {
    Ok(c.catalog
        .definition_id(c.own(who)?.content_ref)
        .is_some_and(|d| d.kind == DefinitionKind::Rider))
}

async fn remount(c: &mut Crew<'_>, who: usize) -> Result<(), String> {
    let row = c.own(who)?;
    let slot = row
        .rider
        .and_then(|h| h.parked_row.checked_sub(1))
        .ok_or("owned mount absent")?;
    let parked = *c.actors[who]
        .rows()
        .get(usize::from(slot))
        .ok_or("parked row unavailable")?;
    if parked.life != EntityLife::Parked {
        return Err("parked reference lost".into());
    }
    c.travel(
        &[(who, Position::new(parked.x_cm + 105, parked.z_cm))],
        75,
        24,
    )
    .await?;
    if c.command(who, IntentKind::Mount).await? != ResultCode::Accepted {
        return Err("remount denied".into());
    }
    c.observe(Duration::from_secs(2)).await?;
    if is_foot(c, who)? {
        return Err("hunter stayed on foot".into());
    }
    Ok(())
}

async fn stage(c: &mut Crew<'_>, home: Position) -> Result<(), String> {
    let offsets = [(-430, -470), (-190, -570), (40, -620), (240, -470)];
    let goals = offsets
        .into_iter()
        .enumerate()
        .map(|(i, (x, z))| (i, Position::new(home.x_cm + x, home.z_cm + z)))
        .collect::<Vec<_>>();
    c.travel(&goals, 120, 80).await
}

async fn transfer(c: &mut Crew<'_>, dest: u64) -> Check {
    let trigger = c
        .region(0)?
        .passages()
        .iter()
        .find(|p| p.destination_region() == if dest == 1 { "capital" } else { "outer-forest" })
        .ok_or("no passage")?
        .trigger();
    let trigger = Position::new(
        trigger.min().x_cm.midpoint(trigger.max().x_cm),
        trigger.min().z_cm.midpoint(trigger.max().z_cm),
    );
    let before = c.actors[0].transfers.len();
    let end = Instant::now() + Duration::from_secs(110);
    let mut last = [None; 4];
    loop {
        c.observe(Duration::from_millis(50)).await?;
        let mut pending = 0;
        for i in 0..4 {
            if c.actors[i].region_id() == Some(dest) {
                continue;
            }
            pending += 1;
            if c.actors[i].transfer_pending || c.actors[i].self_row().is_none() {
                continue;
            }
            let (dx, dz) = c.actors[i]
                .steer_toward(c.catalog, trigger)
                .unwrap_or((0, 0));
            if last[i] != Some((dx, dz)) {
                c.actors[i]
                    .send_intent(IntentKind::Steer {
                        dir_x: dx,
                        dir_z: dz,
                    })
                    .await?;
                last[i] = Some((dx, dz));
            }
        }
        if pending == 0 {
            for i in 0..4 {
                c.actors[i]
                    .send_intent(IntentKind::Steer { dir_x: 0, dir_z: 0 })
                    .await?;
            }
            return Ok(
                json!({"destination":dest,"transferred_hunters":4,"first_actor_notices":c.actors[0].transfers.len()-before}),
            );
        }
        if Instant::now() > end {
            return Err(format!("passage timed out; {pending} hunters pending"));
        }
    }
}

fn animal(c: &Crew<'_>, name: &str, home: Position) -> Option<EntityRow> {
    c.actors
        .iter()
        .take(4)
        .flat_map(|p| p.rows())
        .filter(|r| {
            r.life == EntityLife::Live
                && c.catalog
                    .definition_id(r.content_ref)
                    .is_some_and(|id| id.kind == DefinitionKind::Creature && id.key == name)
        })
        .filter(|r| dist_cm(Position::new(r.x_cm, r.z_cm), home) < 1900)
        .min_by_key(|r| (r.hp, dist_cm(Position::new(r.x_cm, r.z_cm), home)))
        .copied()
}

async fn hunt_species(
    c: &mut Crew<'_>,
    wanted: &str,
    base: &str,
    home: Position,
    seconds: u64,
) -> Check {
    let until = Instant::now() + Duration::from_secs(seconds);
    let mut regulars = 0;
    loop {
        if Instant::now() >= until {
            return Err(format!(
                "no completed hunt for {wanted}; cleared {regulars} regular lifetimes"
            ));
        }
        c.observe(Duration::from_millis(110)).await?;
        if let Some(prey) = animal(c, wanted, home) {
            let keys_before = life_keys(c, base, wanted, home);
            let outcome = chase(c, prey, until, 2).await?;
            let respawn = wait_spawn(c, base, wanted, home, &keys_before).await?;
            return Ok(
                json!({"species":wanted,"regulars_before_elite":regulars,"hunt":outcome,"observed_replacement":respawn}),
            );
        }
        if wanted != base
            && let Some(regular) = animal(c, base, home)
        {
            // Clearing a regular advances the spawn cycle. The named target still
            // requires independent shots from two members of the hunting party.
            chase(c, regular, until, 1).await?;
            regulars += 1;
        }
    }
}

fn life_keys(c: &Crew<'_>, base: &str, elite: &str, home: Position) -> BTreeSet<EntityKey> {
    let elite = c
        .catalog
        .species(base)
        .and_then(|(_, species)| species.elite())
        .map_or(elite, |species| species.key());
    c.actors
        .iter()
        .take(4)
        .flat_map(|p| p.rows())
        .filter(|r| {
            r.life == EntityLife::Live
                && dist_cm(Position::new(r.x_cm, r.z_cm), home) < 1850
                && c.catalog.definition_id(r.content_ref).is_some_and(|d| {
                    d.kind == DefinitionKind::Creature && (d.key == base || d.key == elite)
                })
        })
        .map(|r| (r.entity_id, r.entity_generation))
        .collect()
}

async fn wait_spawn(
    c: &mut Crew<'_>,
    base: &str,
    wanted: &str,
    home: Position,
    previous: &BTreeSet<EntityKey>,
) -> Check {
    let deadline = Instant::now() + Duration::from_secs(58);
    while Instant::now() < deadline {
        c.observe(Duration::from_millis(150)).await?;
        if let Some(key) = life_keys(c, base, wanted, home)
            .difference(previous)
            .next()
            .copied()
        {
            return Ok(
                json!({"new_lifetime":key,"tick":c.actors[0].snapshot.as_ref().map(|s|s.server_tick)}),
            );
        }
    }
    Err(format!(
        "no newly live {base} or {wanted} lifetime observed in the territory's respawn window"
    ))
}

async fn chase(
    c: &mut Crew<'_>,
    prey: EntityRow,
    until: Instant,
    minimum_shooters: usize,
) -> Check {
    let k = (prey.entity_id, prey.entity_generation);
    let species = c
        .catalog
        .definition_id(prey.content_ref)
        .ok_or("missing definition")?;
    if species.kind != DefinitionKind::Creature {
        return Err("target is not fauna".into());
    }
    let exp_before: Vec<_> = c.actors.iter().take(4).map(|a| a.max_exp).collect();
    let wallet_before: Vec<_> = c.actors.iter().take(4).map(|a| a.rewards.len()).collect();
    let mut fired = BTreeSet::new();
    let mut last = [None; 4];
    let mut next = [Instant::now(); 4];
    let mut low = prey.hp;
    let mut charged = false;
    let mut dual = false;
    let mut fleeing = false;
    let start = Position::new(prey.x_cm, prey.z_cm);
    let mut defeated = false;
    let mut absent_since = None;
    let long_range = c.actors[0].region_id() == Some(2) && !species.key.starts_with("capybara");
    while Instant::now() < until {
        c.observe(Duration::from_millis(70)).await?;
        let observed = c
            .actors
            .iter()
            .take(4)
            .flat_map(|p| p.rows())
            .find(|r| (r.entity_id, r.entity_generation) == k && r.content_ref == prey.content_ref)
            .copied();
        let Some(row) = observed else {
            if fired.is_empty() {
                return Err("target disappeared before the first shot".into());
            }
            let missing = *absent_since.get_or_insert_with(Instant::now);
            if missing.elapsed() > Duration::from_secs(1) {
                break;
            }
            continue;
        };
        absent_since = None;
        low = low.min(row.hp);
        charged |= matches!(row.action, 2 | 3);
        if row.hp == 0 || row.life == EntityLife::Defeated {
            defeated = true;
            break;
        }
        let pos = Position::new(row.x_cm, row.z_cm);
        fleeing |= dist_cm(start, pos) > 90;
        for i in 0..4 {
            let Some(own) = c.actors[i].self_row() else {
                // A new RegionBegin precedes the first snapshot of a respawned lifetime.
                continue;
            };
            if own.life != EntityLife::Live || c.actors[i].region_id() != c.actors[0].region_id() {
                continue;
            }
            let mypos = Position::new(own.x_cm, own.z_cm);
            let distance = dist_cm(mypos, pos);
            let visible = c.actors[i].rows().iter().any(|r| {
                (r.entity_id, r.entity_generation) == k
                    && r.content_ref == prey.content_ref
                    && r.life == EntityLife::Live
            });
            let isfoot = is_foot(c, i)?;
            let axes = [
                (0, 1),
                (1, 1),
                (1, 0),
                (1, -1),
                (0, -1),
                (-1, -1),
                (-1, 0),
                (-1, 1),
            ];
            let (fx, fz) = axes[usize::from(own.facing)];
            let dx = pos.x_cm - mypos.x_cm;
            let dz = pos.z_cm - mypos.z_cm;
            let forward = dx * fx + dz * fz;
            let left = dx * fz - dz * fx;
            let rear = i32::from(c.catalog.mount().rider().mounted_aim_rear_permille());
            let behind = !isfoot && forward * 1000 < -left.abs() * rear;
            let line = c.region(i)?.clear_attack_line(mypos, pos);
            let approach_distance = if long_range {
                1220
            } else if i == 0 {
                155
            } else {
                800
            };
            let step = if distance > approach_distance || behind || !line {
                c.actors[i]
                    .steer_toward(c.catalog, pos)
                    .unwrap_or_else(|| (dx.signum() as i8, dz.signum() as i8))
            } else {
                (0, 0)
            };
            if last[i] != Some(step) {
                c.actors[i]
                    .send_intent(IntentKind::Steer {
                        dir_x: step.0,
                        dir_z: step.1,
                    })
                    .await?;
                last[i] = Some(step);
            }
            if visible
                && distance < if long_range { 1620 } else { 1150 }
                && !behind
                && line
                && Instant::now() >= next[i]
            {
                let seq = c.actors[i]
                    .send_intent(IntentKind::ShootTarget {
                        entity_id: k.0,
                        entity_generation: k.1,
                    })
                    .await?;
                let code = c.await_receipt(i, seq).await?;
                if code == ResultCode::Accepted {
                    fired.insert(i);
                    next[i] = Instant::now() + Duration::from_millis(1420);
                } else {
                    next[i] = Instant::now() + Duration::from_millis(205);
                }
            }
        }
        dual |= c
            .actors
            .iter()
            .take(4)
            .any(|a| a.self_row().is_some_and(|r| r.action == ACTION_DUAL_ATTACK));
    }
    for i in 0..4 {
        let _ = c.actors[i]
            .send_intent(IntentKind::Steer { dir_x: 0, dir_z: 0 })
            .await;
    }
    c.observe(Duration::from_millis(700)).await?;
    let xp: Vec<_> = c
        .actors
        .iter()
        .take(4)
        .enumerate()
        .map(|(i, a)| a.max_exp.saturating_sub(exp_before[i]))
        .collect();
    let commits: usize = c
        .actors
        .iter()
        .take(4)
        .enumerate()
        .map(|(i, a)| a.rewards.len().saturating_sub(wallet_before[i]))
        .sum();
    let reward_seen = commits > 0 || xp.iter().any(|n| *n > 0);
    if fired.len() < minimum_shooters || !reward_seen || !defeated || low >= prey.hp {
        return Err(format!(
            "{} lifetime {}:{}: shooters {fired:?}, HP {}->{low}, corpse={defeated}, xp={xp:?} wallet={commits}",
            species.key, k.0, k.1, prey.hp
        ));
    }
    Ok(
        json!({"species":species.key,"lifetime":k,"initial_hp":prey.hp,"lowest_observed_hp":low,"corpse":defeated,"shooters":fired,"xp":xp,"wallet_commits":commits,"charge_seen":charged,"dual_seen":dual,"moving_target":fleeing}),
    )
}
