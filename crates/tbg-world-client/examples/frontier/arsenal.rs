//! Observe all three frontier weapons over two independent socket views in PvP and PvE.

use super::*;

async fn carried(c: &mut Crew<'_>, slot: u8) -> Result<(), String> {
    use tbg_world_protocol::VaultAction;
    if c.actors[0]
        .vault
        .as_ref()
        .is_some_and(|v| v.carried_weapons & (1 << slot) != 0)
    {
        return Ok(());
    }
    let origin = c.position(0)?;
    let at = c
        .region(0)?
        .map_places()
        .iter()
        .find(|p| p.id == "outpost-vault")
        .ok_or("arsenal scenario must start in the Outpost")?
        .position();
    c.travel(&[(0, at)], 100, 90).await?;
    for _ in 0..4 {
        let action = match &c.actors[0].vault {
            None => (0, VaultAction::Inspect),
            Some(v) if v.carried_weapons & (1 << slot) != 0 => break,
            Some(v) if v.carried_count == 2 => (
                v.revision,
                VaultAction::DepositWeapon(v.carried_weapons.trailing_zeros() as u8),
            ),
            Some(v) => (v.revision, VaultAction::WithdrawWeapon(slot)),
        };
        if c.command(
            0,
            IntentKind::Vault {
                revision: action.0,
                action: action.1,
            },
        )
        .await?
            != ResultCode::Accepted
        {
            return Err("outpost loadout transfer rejected".into());
        }
    }
    if !c.actors[0]
        .vault
        .as_ref()
        .is_some_and(|v| v.carried_weapons & (1 << slot) != 0)
    {
        return Err("weapon unavailable after vault visit".into());
    }
    c.travel(&[(0, origin)], 40, 90).await
}

pub(super) async fn run(c: &mut Crew<'_>) -> Result<(), String> {
    let edge = c
        .region(0)?
        .safe_zones()
        .first()
        .ok_or("missing safe zone")?
        .max()
        .x_cm;
    let z = -920;
    c.travel(
        &[
            (0, Position::new(edge - 230, z)),
            (1, Position::new(edge + 1140, z)),
        ],
        55,
        35,
    )
    .await?;
    c.travel(
        &[
            (0, Position::new(edge + 130, z)),
            (1, Position::new(edge + 1040, z)),
        ],
        36,
        14,
    )
    .await?;
    let peer = c.same_actors(0, 1)?;
    for slot in 3..=5 {
        carried(c, slot).await?;
        let result = observe_shot(c, slot, peer, false).await;
        c.record(&format!("pvp_slot_{slot}"), result)?;
    }

    // The observer stays in the same interest area without firing at prey.
    c.travel(
        &[
            (0, Position::new(-1950, 1070)),
            (1, Position::new(-1850, 980)),
        ],
        90,
        68,
    )
    .await?;
    let home = c
        .region(0)?
        .spawn_pad_position("outpost-farm-home")
        .ok_or("missing farm")?;
    c.travel(
        &[
            (0, Position::new(home.x_cm - 400, home.z_cm - 400)),
            (1, Position::new(home.x_cm - 280, home.z_cm - 490)),
        ],
        110,
        36,
    )
    .await?;
    if c.command(0, IntentKind::Dismount).await? != ResultCode::Accepted {
        return Err("hunter failed to dismount".into());
    }
    c.observe(Duration::from_secs(2)).await?;
    for slot in 3..=5 {
        carried(c, slot).await?;
        let result = match approach_prey(c, slot).await {
            Ok(k) => observe_shot(c, slot, k, true).await,
            Err(e) => Err(e),
        };
        c.record(&format!("pve_slot_{slot}"), result)?;
    }
    Ok(())
}

async fn approach_prey(c: &mut Crew<'_>, slot: u8) -> Result<EntityKey, String> {
    let until = Instant::now() + Duration::from_secs(28);
    let max_range = i64::from(
        c.catalog
            .mount()
            .weapon_by_id(slot)
            .ok_or("missing weapon")?
            .range_cm(),
    );
    let mut last = None;
    loop {
        c.observe(Duration::from_millis(75)).await?;
        let own = c.own(0)?;
        let p = c.position(0)?;
        let candidate = c.actors[0]
            .rows()
            .iter()
            .filter(|r| {
                r.life == EntityLife::Live
                    && c.catalog.definition_id(r.content_ref).is_some_and(|d| {
                        d.kind == DefinitionKind::Creature && d.key == "capybara-juvenile"
                    })
            })
            .min_by_key(|r| dist_cm(p, Position::new(r.x_cm, r.z_cm)))
            .copied();
        if let Some(r) = candidate {
            let k = (r.entity_id, r.entity_generation);
            let q = Position::new(r.x_cm, r.z_cm);
            let (fx, fz) = [
                (0, 1),
                (1, 1),
                (1, 0),
                (1, -1),
                (0, -1),
                (-1, -1),
                (-1, 0),
                (-1, 1),
            ][usize::from(own.facing)];
            let ahead = fx * (q.x_cm - p.x_cm) + fz * (q.z_cm - p.z_cm) > 0;
            let peer_sees = c.actors[1]
                .rows()
                .iter()
                .any(|r| (r.entity_id, r.entity_generation) == k);
            if ahead
                && peer_sees
                && dist_cm(p, q) < max_range - 180
                && c.region(0)?.clear_attack_line(p, q)
            {
                c.command(0, IntentKind::Steer { dir_x: 0, dir_z: 0 })
                    .await?;
                return Ok(k);
            }
            let direction = c.actors[0].steer_toward(c.catalog, q).unwrap_or((
                (q.x_cm - p.x_cm).signum() as i8,
                (q.z_cm - p.z_cm).signum() as i8,
            ));
            if last != Some(direction) {
                c.actors[0]
                    .send_intent(IntentKind::Steer {
                        dir_x: direction.0,
                        dir_z: direction.1,
                    })
                    .await?;
                last = Some(direction);
            }
        }
        if Instant::now() > until {
            return Err("no visible capybara in the shot arc".into());
        }
    }
}

fn view_row(snap: &Snapshot, key: EntityKey) -> Option<&EntityRow> {
    snap.rows
        .iter()
        .find(|r| (r.entity_id, r.entity_generation) == key)
}

async fn observe_shot(c: &mut Crew<'_>, slot: u8, victim: EntityKey, on_foot: bool) -> Check {
    let rules = c.catalog.mount().weapon_by_id(slot).ok_or("missing slot")?;
    if c.command(0, IntentKind::SelectWeapon { weapon_id: slot })
        .await?
        != ResultCode::Accepted
        || c.command(
            0,
            IntentKind::Aim {
                target: Some(victim),
            },
        )
        .await?
            != ResultCode::Accepted
    {
        return Err(format!("slot {slot} selection or aim rejected"));
    }
    c.observe(Duration::from_millis(260)).await?;
    let shooter = c.actors[0].self_key().ok_or("missing shooter")?;
    let prior = c.own(0)?;
    if on_foot
        != c.catalog
            .definition_id(prior.content_ref)
            .is_some_and(|d| d.kind == DefinitionKind::Rider)
    {
        return Err("wrong hunter stance".into());
    }
    for viewer in &c.actors[..2] {
        let snap = viewer.snapshot.as_ref().ok_or("missing observer view")?;
        let row = view_row(snap, shooter).ok_or("no shooter in AOI")?;
        let target = row
            .rider
            .and_then(|r| r.aim_row.checked_sub(1))
            .and_then(|i| snap.rows.get(usize::from(i)))
            .map(|r| (r.entity_id, r.entity_generation));
        if row.weapon_id != slot || target != Some(victim) {
            return Err(format!(
                "{} saw slot {} or aim {target:?}",
                viewer.name, row.weapon_id
            ));
        }
    }
    let current = c.actors[0].snapshot.as_ref().ok_or("no baseline")?;
    let before = view_row(current, victim)
        .ok_or("missing target before shot")?
        .hp;
    let dist = view_row(current, victim)
        .map(|r| {
            dist_cm(
                Position::new(prior.x_cm, prior.z_cm),
                Position::new(r.x_cm, r.z_cm),
            )
        })
        .unwrap_or_default();
    let shoot = IntentKind::ShootTarget {
        entity_id: victim.0,
        entity_generation: victim.1,
    };
    let initial_position = Position::new(prior.x_cm, prior.z_cm);
    if !on_foot {
        // Each shot is fired while the mount is walking towards its controlled opponent.
        c.command(0, IntentKind::Steer { dir_x: 1, dir_z: 0 })
            .await?;
        c.observe(Duration::from_millis(75)).await?;
    }
    let code = c.command(0, shoot.clone()).await?;
    if code != ResultCode::Accepted {
        return Err(format!("shot rejected: {code:?}, slot {slot}, dist {dist}"));
    }
    let cooldown = c.command(0, shoot).await?;
    if !on_foot {
        c.command(0, IntentKind::Steer { dir_x: 0, dir_z: 0 })
            .await?;
    }
    if cooldown != ResultCode::RuleRejected {
        return Err(format!(
            "cooldown did not reject duplicate shot: {cooldown:?}"
        ));
    }
    let recoil_ticks = rules.cooldown_ticks().saturating_sub(rules.reload_ticks());
    c.observe(Duration::from_millis(50 * u64::from(recoil_ticks + 4)))
        .await?;
    let expected = before.saturating_sub(rules.damage_hp());
    let mut observations = vec![];
    for viewer in &c.actors[..2] {
        let seen = |action| {
            viewer.history.iter().find(|s| {
                view_row(s, shooter).is_some_and(|r| {
                    r.action_seq == prior.action_seq.wrapping_add(1)
                        && r.weapon_id == slot
                        && r.action == action
                })
            })
        };
        let fire = seen(ACTION_SHOOT)
            .or_else(|| seen(ACTION_DUAL_ATTACK))
            .ok_or_else(|| format!("{} did not see a shot", viewer.name))?;
        let reload =
            seen(ACTION_RELOAD).ok_or_else(|| format!("{} did not see reload", viewer.name))?;
        if !viewer.history.iter().any(|s| {
            s.server_tick >= fire.server_tick
                && view_row(s, victim).is_some_and(|r| r.hp == expected)
        }) {
            return Err(format!(
                "{} did not see {before}->{expected} HP",
                viewer.name
            ));
        }
        let actor = view_row(fire, shooter).ok_or("missing shooter at fire")?;
        let movement = dist_cm(initial_position, Position::new(actor.x_cm, actor.z_cm));
        if !on_foot && movement == 0 {
            return Err(format!("{} missed the mounted motion", viewer.name));
        }
        observations.push(json!({"peer":viewer.name,"shot_tick":fire.server_tick,"travel_to_shot_cm":movement,"reload_tick":reload.server_tick}));
    }
    let ready = c.actors[0]
        .snapshot
        .as_ref()
        .ok_or("no cooldown row")?
        .self_attack_ready_tick;
    let ticks = c.actors[0]
        .snapshot
        .as_ref()
        .ok_or("no world clock")?
        .server_tick;
    c.observe(Duration::from_millis(
        50 * ready.saturating_sub(ticks).min(60) + 160,
    ))
    .await?;
    Ok(
        json!({"slot":slot,"weapon":rules.key(),"on_foot":on_foot,"target":victim,"range_cm":dist,"hp_before":before,"hp_after":expected,"ready_tick":ready,"cooldown":"RuleRejected","observations":observations}),
    )
}
