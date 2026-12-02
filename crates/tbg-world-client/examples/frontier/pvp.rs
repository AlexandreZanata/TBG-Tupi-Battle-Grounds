//! Exercise eligibility, reciprocal fire, tagging, concurrent lethality and takeover on owned actors.

use super::*;

pub(super) async fn run(c: &mut Crew<'_>) -> Result<(), String> {
    if c.actors.iter().any(|a| a.region_id() != Some(1)) {
        return Err("PvP fixture requires six fresh actors in capital".into());
    }
    let zone = c
        .region(0)?
        .safe_zones()
        .first()
        .ok_or("capital has no safe zone")?;
    let edge = zone.max().x_cm;
    let z = -920;
    // Approach one another along unobstructed parallel lanes so facing is known.
    c.travel(
        &[
            (0, Position::new(edge - 310, z)),
            (1, Position::new(edge + 650, z)),
        ],
        55,
        32,
    )
    .await?;
    c.travel(
        &[
            (0, Position::new(edge - 135, z)),
            (1, Position::new(edge + 450, z)),
        ],
        33,
        8,
    )
    .await?;
    c.observe(Duration::from_millis(250)).await?;
    let result = blocked_both_ways(c, 0, 1).await;
    c.record("base_boundary_both_directions", result)?;
    c.travel(&[(0, Position::new(edge + 130, z))], 36, 8)
        .await?;
    c.observe(Duration::from_millis(250)).await?;
    let first = landed(c, 0, 1).await;
    c.record("pvp_1v1_outside", first)?;
    let result = tagged_return(c, edge, z).await;
    c.record("tagged_border_return_then_expiry", result)?;
    c.travel(
        &[
            (0, Position::new(edge + 130, z)),
            (2, Position::new(edge - 100, z + 260)),
            (3, Position::new(edge + 720, z + 260)),
        ],
        45,
        23,
    )
    .await?;
    c.travel(
        &[
            (2, Position::new(edge + 130, z + 260)),
            (3, Position::new(edge + 450, z + 260)),
        ],
        36,
        8,
    )
    .await?;
    c.observe(Duration::from_secs(2)).await?;
    let result = crossfire(c, &[(0, 1), (1, 0), (2, 3), (3, 2)]).await;
    c.record("two_teams_crossfire_same_view", result)?;
    let result = lag_reconnect(c).await;
    c.record("delayed_observer_and_reconnect_during_combat", result)?;
    let result = escaping(c, edge, z).await;
    c.record("firing_while_a_player_flees", result)?;
    let result = rear_then_turn(c, edge, z).await;
    c.record("mounted_rear_then_turn_to_fire", result)?;
    let result = simultaneous(c, edge, z - 350).await;
    c.record("simultaneous_death_and_protected_base_respawn", result)?;
    Ok(())
}

fn shot(k: EntityKey) -> IntentKind {
    IntentKind::ShootTarget {
        entity_id: k.0,
        entity_generation: k.1,
    }
}

async fn exchange(c: &mut Crew<'_>, a: usize, b: usize) -> Result<ResultCode, String> {
    let k = c.same_actors(a, b)?;
    c.command(a, shot(k)).await
}

async fn blocked_both_ways(c: &mut Crew<'_>, a: usize, b: usize) -> Check {
    let pa = c.position(a)?;
    let pb = c.position(b)?;
    if !c.region(a)?.is_safe_zone(pa) || c.region(b)?.is_safe_zone(pb) {
        return Err("actors did not straddle boundary".into());
    }
    let before = [c.own(a)?.hp, c.own(b)?.hp];
    let first = exchange(c, a, b).await?;
    let second = exchange(c, b, a).await?;
    c.observe(Duration::from_millis(260)).await?;
    let after = [c.own(a)?.hp, c.own(b)?.hp];
    if first != ResultCode::RuleRejected || second != ResultCode::RuleRejected || before != after {
        return Err(format!(
            "boundary receipts {first:?}/{second:?}, hp {before:?} -> {after:?}"
        ));
    }
    Ok(
        json!({"inside":[pa.x_cm,pa.z_cm],"outside":[pb.x_cm,pb.z_cm],"hp":after,"receipts":["RuleRejected","RuleRejected"]}),
    )
}

async fn landed(c: &mut Crew<'_>, a: usize, b: usize) -> Check {
    crossfire(c, &[(a, b)]).await
}

async fn crossfire(c: &mut Crew<'_>, pairs: &[(usize, usize)]) -> Check {
    let mut sequences = Vec::new();
    let mut targets = BTreeMap::new();
    for &(shooter, victim) in pairs {
        let k = c.same_actors(shooter, victim)?;
        let hp = c.own(victim)?.hp;
        targets.insert(victim, hp);
        let old = c.own(shooter)?.action_seq;
        let seq = c.actors[shooter].send_intent(shot(k)).await?;
        sequences.push((shooter, seq, old));
    }
    for &(i, seq, _) in &sequences {
        let r = c.await_receipt(i, seq).await?;
        if r != ResultCode::Accepted {
            return Err(format!("{} returned {r:?}", NAMES[i]));
        }
    }
    c.observe(Duration::from_millis(240)).await?;
    for &(i, _, prior) in &sequences {
        if c.own(i)?.action_seq == prior {
            return Err(format!("{} shot sequence did not advance", NAMES[i]));
        }
    }
    for (i, hp) in targets {
        if c.own(i)?.hp >= hp {
            return Err(format!("{} HP failed to fall from {hp}", NAMES[i]));
        }
    }
    c.agreement(
        &pairs
            .iter()
            .flat_map(|(s, t)| [*s, *t])
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>(),
    )
}

async fn tagged_return(c: &mut Crew<'_>, edge: i32, z: i32) -> Check {
    if c.own(0)?.pvp_flags & 1 == 0 {
        return Err("outside attacker did not receive tag".into());
    }
    c.travel(&[(0, Position::new(edge - 65, z))], 25, 5).await?;
    if !c.region(0)?.is_safe_zone(c.position(0)?) || c.own(0)?.pvp_flags & 1 == 0 {
        return Err("tag expired before entering safe zone".into());
    }
    let during = landed(c, 1, 0).await?;
    c.observe(Duration::from_secs(4)).await?;
    let expiry = blocked_both_ways(c, 0, 1).await?;
    Ok(json!({"tagged_inside":during,"expired":expiry}))
}

async fn lag_reconnect(c: &mut Crew<'_>) -> Check {
    let who = 3;
    let before = c.own(who)?;
    let key = c.actors[who].credential;
    if before.pvp_flags & 1 == 0 {
        return Err("original actor is not combat tagged".into());
    }
    // Pause reads on one stream while the other five continue exchanging views.
    let until = Instant::now() + Duration::from_millis(550);
    while Instant::now() < until {
        for p in &mut c.actors[..who] {
            p.drain(c.catalog).await?;
        }
        for p in &mut c.actors[who + 1..] {
            p.drain(c.catalog).await?;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    c.actors[who].drain(c.catalog).await?;
    let lag = c.agreement(&[0, 1, 2, 3])?;
    let account = c.actors[who]
        .welcome
        .as_ref()
        .ok_or("no welcome")?
        .character_id;
    c.actors[who]
        .socket
        .close(None)
        .await
        .map_err(|e| e.to_string())?;
    c.actors[who] = LivePlayer::connect(NAMES[who], c.endpoint, c.catalog, key).await?;
    let after = c.own(who)?;
    if after.hp != before.hp
        || after.weapon_id != before.weapon_id
        || c.actors[who].welcome.as_ref().map(|w| w.character_id) != Some(account)
    {
        return Err("different HP, loadout or character after reconnect".into());
    }
    Ok(
        json!({"hold_ms":550,"hp":after.hp,"weapon":after.weapon_id,"tag_before":before.pvp_flags,"tag_after":after.pvp_flags,"matched_tick":lag}),
    )
}

async fn escaping(c: &mut Crew<'_>, edge: i32, z: i32) -> Check {
    c.observe(Duration::from_millis(1600)).await?;
    let from = c.position(1)?;
    c.actors[1]
        .send_intent(IntentKind::Steer { dir_x: 1, dir_z: 0 })
        .await?;
    c.observe(Duration::from_millis(360)).await?;
    let exchange_result = landed(c, 0, 1).await;
    c.actors[1]
        .send_intent(IntentKind::Steer { dir_x: 0, dir_z: 0 })
        .await?;
    c.observe(Duration::from_millis(160)).await?;
    let to = c.position(1)?;
    c.travel(&[(1, Position::new(edge + 450, z))], 32, 8)
        .await?;
    let damage = exchange_result?;
    if dist_cm(from, to) < 70 {
        return Err("defender did not flee during attack".into());
    }
    Ok(json!({"travel_cm":dist_cm(from,to),"observation":damage}))
}

async fn rear_then_turn(c: &mut Crew<'_>, edge: i32, z: i32) -> Check {
    c.observe(Duration::from_secs(2)).await?;
    c.travel(&[(0, Position::new(edge + 54, z))], 18, 5).await?;
    c.observe(Duration::from_millis(180)).await?;
    let victim = c.own(1)?;
    let actor = c.own(0)?;
    let within = |r: EntityRow| {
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
        let (x, z) = axes[usize::from(r.facing)];
        (victim.x_cm - r.x_cm) * x + (victim.z_cm - r.z_cm) * z
    };
    if within(actor) >= 0 {
        return Err(format!(
            "shooter did not turn its back, facing {}",
            actor.facing
        ));
    }
    let r = exchange(c, 0, 1).await?;
    c.observe(Duration::from_millis(180)).await?;
    if r != ResultCode::RuleRejected || c.own(1)?.hp != victim.hp {
        return Err("unobstructed rear shot did not reject".into());
    }
    c.travel(&[(0, Position::new(edge + 212, z))], 20, 6)
        .await?;
    let forward = landed(c, 0, 1).await?;
    Ok(json!({"rear_facing":actor.facing,"rear_hp":victim.hp,"after_turn":forward}))
}

async fn simultaneous(c: &mut Crew<'_>, edge: i32, z: i32) -> Check {
    c.travel(
        &[
            (4, Position::new(edge - 200, z)),
            (5, Position::new(edge + 820, z)),
        ],
        50,
        32,
    )
    .await?;
    c.travel(
        &[
            (4, Position::new(edge + 180, z)),
            (5, Position::new(edge + 520, z)),
        ],
        35,
        7,
    )
    .await?;
    let before_keys = [c.actors[4].self_key(), c.actors[5].self_key()];
    let start = [c.own(4)?.hp, c.own(5)?.hp];
    if start[0] != start[1] {
        return Err("duelists need equal initial HP".into());
    }
    let mut ticks = Vec::new();
    for _ in 0..20 {
        let a = c.same_actors(4, 5)?;
        let b = c.same_actors(5, 4)?;
        let s = c.actors[4].send_intent(shot(a)).await?;
        let t = c.actors[5].send_intent(shot(b)).await?;
        let r = c.await_receipt(4, s).await?;
        let q = c.await_receipt(5, t).await?;
        if r != ResultCode::Accepted || q != ResultCode::Accepted {
            return Err(format!(
                "reciprocal receipts {r:?}/{q:?}, hp {:?}",
                [c.own(4)?.hp, c.own(5)?.hp]
            ));
        }
        c.observe(Duration::from_millis(180)).await?;
        ticks.push(c.actors[4].snapshot.as_ref().map(|s| s.server_tick));
        if c.own(4)?.hp == 0 && c.own(5)?.hp == 0 {
            break;
        }
        if c.own(4)?.hp != c.own(5)?.hp {
            return Err("unequal reciprocal damage".into());
        }
        c.observe(Duration::from_millis(1550)).await?;
    }
    if c.own(4)?.hp != 0 || c.own(5)?.hp != 0 {
        return Err("both duelists were not simultaneously defeated".into());
    }
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        c.observe(Duration::from_millis(60)).await?;
        if [4, 5].into_iter().all(|i| {
            c.actors[i]
                .self_row()
                .is_some_and(|r| r.life == EntityLife::Live && r.pvp_flags & 2 != 0)
        }) {
            for i in [4, 5] {
                if before_keys[i - 4] == c.actors[i].self_key()
                    || !c.region(i)?.is_safe_zone(c.position(i)?)
                {
                    return Err("respawn missing new life or safe location".into());
                }
            }
            return Ok(
                json!({"start_hp":start,"salvo_observation_ticks":ticks,"protected_actors":2,"base_respawn":true}),
            );
        }
    }
    Err("timed out observing both protected respawns".into())
}
