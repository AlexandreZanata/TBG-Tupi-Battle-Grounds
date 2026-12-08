//! ADR-0070 arena invariants (`ARENA-I01`..`ARENA-I13`) on Explorer City with a test arena
//! laid over its plaza, so every rule is checked inside a Green sanctuary.

use std::collections::BTreeMap;

use crate::content::{ArenaDefinition, Catalog};
use crate::region::RegionImage;
use crate::{
    ArenaEvent, ArenaRefusal, ArenaRequest, AttackCandidate, AttackKind, AttackOutcome, BoutKind,
    BoutPhase, CharacterId, CharacterRevision, ClientSeq, CombatAction, ControlLease, EntityHandle,
    LifeEvent, MountHealth, MountIndividual, Position, RegionActivation, RegionId, RegionRunId,
    Reputation, RosterEntry, Standing, StepResult, Tick, WorldId, WorldState,
    genetics::CreatureGenetics,
};

const CAPITAL: RegionId = match RegionId::new(1) {
    Some(id) => id,
    None => panic!("capital is region 1"),
};

struct Arena {
    world: WorldState,
    center: Position,
    tick: u64,
    seq: u64,
    events: Vec<ArenaEvent>,
    life: Vec<LifeEvent>,
}

fn offset(p: Position, dx: i32, dz: i32) -> Position {
    Position::new(p.x_cm + dx, p.z_cm + dz)
}

fn arena_at(center: Position) -> ArenaDefinition {
    let (x, z) = (center.x_cm, center.z_cm);
    serde_json::from_value(serde_json::json!({
        "field": {"center_x_cm": x, "center_z_cm": z, "radius_x_cm": 1500, "radius_z_cm": 1200},
        "preparation": [{"x_cm": x - 2400, "z_cm": z}, {"x_cm": x + 2400, "z_cm": z}],
        "duel_marks": [
            {"a": {"x_cm": x - 500, "z_cm": z - 400}, "b": {"x_cm": x + 500, "z_cm": z - 400}},
            {"a": {"x_cm": x - 500, "z_cm": z + 400}, "b": {"x_cm": x + 500, "z_cm": z + 400}}
        ],
        "team_marks": [{"x_cm": x - 700, "z_cm": z}, {"x_cm": x + 700, "z_cm": z}],
        "tuning": {"countdown_ticks": 20, "bout_limit_ticks": 4000, "rejoin_ticks": 40,
                   "invite_ticks": 200, "clearance_ticks": 100, "entry_margin_cm": 600,
                   "max_group_side": 3}
    }))
    .unwrap()
}

impl Arena {
    fn new(seed: u64) -> Self {
        let shipped = Catalog::shipped().unwrap();
        let center = shipped.region("capital").unwrap().default_spawn_position();
        let catalog = shipped.with_test_arena("capital", arena_at(center));
        let activations: Vec<_> = catalog
            .ordered_regions()
            .iter()
            .map(|definition| {
                let region = catalog.region_id(definition.key()).unwrap();
                RegionActivation {
                    region,
                    catalog_key: definition.key(),
                    run: RegionRunId::new(u128::from(region.get())).unwrap(),
                }
            })
            .collect();
        let world = WorldState::with_regions(WorldId::FIRST, &catalog, &activations, seed).unwrap();
        Self {
            world,
            center,
            tick: 0,
            seq: 0,
            events: Vec::new(),
            life: Vec::new(),
        }
    }

    fn admit(&mut self, id: u64, at: Position) -> ControlLease {
        let roster = [RosterEntry {
            coat: "starter-mount".to_owned(),
            individual: MountIndividual {
                instance: 900 + id,
                genetics: CreatureGenetics::new(50, 50, 50, 50).unwrap(),
                generation_version: 1,
                saddled: true,
            },
            experience: 0,
            primary: true,
        }];
        let reservation = self
            .world
            .reserve_character(CAPITAL, CharacterId::new(id).unwrap())
            .unwrap();
        let handle = self
            .world
            .spawn_reserved_with_roster(reservation, CharacterRevision::FIRST, at, 0, &[], &roster)
            .unwrap();
        self.world.attach_control(handle).unwrap()
    }

    /// Ask to enter from the field's edge, then step onto the sand at `on`.
    fn walk_on(&mut self, lease: ControlLease, on: Position) {
        self.ask(lease, ArenaRequest::Enter).unwrap();
        self.world
            .region_mut_for_test(CAPITAL)
            .place_at(lease.entity(), on);
        self.idle(1);
        assert!(
            self.entrant(lease.entity()),
            "cleared explorers who step on are entrants"
        );
    }

    fn ask(
        &mut self,
        who: ControlLease,
        request: ArenaRequest,
    ) -> Result<Option<u32>, ArenaRefusal> {
        self.world.arena_request(who, request)
    }

    fn step(&mut self, actions: &[CombatAction]) -> StepResult {
        self.tick += 1;
        let step = self
            .world
            .step_with_combat(CAPITAL, Tick::new(self.tick), actions, &mut |_| true)
            .unwrap();
        self.events.extend(step.arena_events.iter().cloned());
        self.life.extend(step.life_events.iter().copied());
        step
    }

    fn idle(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.step(&[]);
        }
    }

    fn shoot(&mut self, from: ControlLease, at: EntityHandle) -> AttackOutcome {
        self.seq += 1;
        let action = CombatAction {
            candidate: AttackCandidate {
                lease: from,
                seq: ClientSeq::new(self.seq).unwrap(),
                target: at,
            },
            kind: AttackKind::Ranged,
        };
        self.step(&[action]).attack_results[0].outcome
    }

    /// Shoot until a shot lands or the target leaves the field; `false` if none landed.
    fn land(&mut self, from: ControlLease, at: EntityHandle) -> bool {
        for _ in 0..200 {
            match self.shoot(from, at) {
                AttackOutcome::Applied => return true,
                AttackOutcome::RuleRejected if !self.entrant(at) => return false,
                _ => {}
            }
        }
        false
    }

    fn knock_out(&mut self, from: ControlLease, at: EntityHandle) {
        for _ in 0..400 {
            if !self.entrant(at) {
                return;
            }
            self.land(from, at);
        }
        panic!("the target was never knocked out");
    }

    fn region(&self) -> &crate::RegionState {
        self.world.region(CAPITAL).unwrap()
    }

    fn entrant(&self, handle: EntityHandle) -> bool {
        self.region().arena_entrant(handle)
    }

    fn position(&self, handle: EntityHandle) -> Position {
        self.region().entity_view(handle).unwrap().pose.position
    }

    fn hp(&self, handle: EntityHandle) -> u16 {
        self.region().entity_view(handle).unwrap().hp
    }

    fn preparation(&self) -> [Position; 2] {
        [offset(self.center, -2400, 0), offset(self.center, 2400, 0)]
    }
}

fn wounded(arena: &mut Arena, lease: ControlLease, id: u64, hp: u16) {
    let mounts = BTreeMap::from([(
        900 + id,
        MountHealth {
            hp: Some(hp),
            incapacitated: false,
        },
    )]);
    arena.world.set_life(lease.entity(), 60, mounts, 3).unwrap();
}

#[test]
fn arena_i01_free_field_blows_land_inside_a_green_sanctuary_without_crime_or_tags() {
    let mut arena = Arena::new(0x0070_0001);
    let a = arena.admit(1, offset(arena.center, -1700, 0));
    let b = arena.admit(2, offset(arena.center, 1700, 0));
    // Outside the arena law Explorer City refuses every blow.
    assert_eq!(arena.shoot(a, b.entity()), AttackOutcome::RuleRejected);
    let (west, east) = (offset(arena.center, -300, 0), offset(arena.center, 300, 0));
    arena.walk_on(a, west);
    arena.walk_on(b, east);
    assert!(arena.land(a, b.entity()), "a free-field blow lands");
    let region = arena.region();
    assert_eq!(region.player_combat_flags(a.entity()), 0, "no combat tag");
    assert_eq!(region.standing(a.entity()).unwrap(), Standing::default());
    assert_eq!(region.standing(b.entity()).unwrap(), Standing::default());
}

#[test]
fn arena_i02_knockout_returns_held_health_and_sends_the_fighter_to_preparation() {
    let mut arena = Arena::new(0x0070_0002);
    let a = arena.admit(1, offset(arena.center, -1700, 0));
    let b = arena.admit(2, offset(arena.center, 1700, 0));
    wounded(&mut arena, b, 2, 50);
    let held = arena.region().life(b.entity()).unwrap();
    assert_eq!(arena.hp(b.entity()), 50);
    arena.walk_on(a, offset(arena.center, -300, 0));
    arena.walk_on(b, offset(arena.center, 300, 0));
    // Temporary pools start full, and the durable health stays what it was.
    assert!(arena.hp(b.entity()) > 50);
    assert_eq!(arena.region().life(b.entity()).unwrap(), held);
    arena.knock_out(a, b.entity());
    assert!(!arena.entrant(b.entity()));
    assert_eq!(
        arena.hp(b.entity()),
        50,
        "the held health comes back untouched"
    );
    assert_eq!(arena.region().life(b.entity()).unwrap(), held);
    assert!(arena.preparation().contains(&arena.position(b.entity())));
    assert!(
        arena.life.is_empty(),
        "no death, no incapacitation, no settlement"
    );
    assert!(arena.events.iter().any(|e| matches!(
        e,
        ArenaEvent::Knockout { knockout, bout: None }
            if knockout.character == CharacterId::new(2).unwrap()
                && knockout.by == Some(CharacterId::new(1).unwrap())
    )));
    assert_eq!(
        arena.region().standing(a.entity()).unwrap().reputation,
        Reputation::Citizen
    );
}

#[test]
fn arena_i03_rejoin_waits_for_the_configured_interval() {
    let mut arena = Arena::new(0x0070_0003);
    let a = arena.admit(1, offset(arena.center, -1700, 0));
    let b = arena.admit(2, offset(arena.center, 1700, 0));
    arena.walk_on(a, offset(arena.center, -300, 0));
    arena.walk_on(b, offset(arena.center, 300, 0));
    arena.knock_out(a, b.entity());
    // Back at the preparation point, near the field: the margin would clear it, the wait not.
    assert_eq!(
        arena.ask(b, ArenaRequest::Enter),
        Err(ArenaRefusal::Cooldown)
    );
    arena.idle(41);
    assert_eq!(
        arena.ask(b, ArenaRequest::Enter),
        Err(ArenaRefusal::NotHere)
    );
}

#[test]
fn arena_i04_blows_across_the_boundary_and_on_spectators_never_land() {
    let mut arena = Arena::new(0x0070_0004);
    let a = arena.admit(1, offset(arena.center, -1700, 0));
    let c = arena.admit(3, offset(arena.center, -1900, 300));
    arena.walk_on(a, offset(arena.center, -300, 0));
    assert!(!arena.entrant(c.entity()));
    assert_eq!(arena.shoot(a, c.entity()), AttackOutcome::RuleRejected);
    assert_eq!(arena.shoot(c, a.entity()), AttackOutcome::RuleRejected);
    // An explorer who stands on the field without entering is a spectator, not a target.
    let d = arena.admit(4, offset(arena.center, 1900, 0));
    let sand = offset(arena.center, 300, 300);
    arena
        .world
        .region_mut_for_test(CAPITAL)
        .place_at(d.entity(), sand);
    assert_eq!(arena.shoot(a, d.entity()), AttackOutcome::RuleRejected);
    assert_eq!(arena.shoot(d, a.entity()), AttackOutcome::RuleRejected);
    assert!(!arena.entrant(d.entity()));
}

#[test]
fn arena_i05_fugitives_and_fighters_in_combat_are_refused() {
    let mut arena = Arena::new(0x0070_0005);
    let a = arena.admit(1, offset(arena.center, -1700, 0));
    let fugitive = Standing {
        reputation: Reputation::Fugitive,
        remaining_ticks: 6000,
        ..Standing::default()
    };
    arena.world.set_standing(a.entity(), fugitive).unwrap();
    assert_eq!(
        arena.ask(a, ArenaRequest::Enter),
        Err(ArenaRefusal::Fugitive)
    );
    let b = arena.admit(2, offset(arena.center, 1700, 0));
    assert_eq!(
        arena.ask(
            b,
            ArenaRequest::Invite {
                to: CharacterId::new(1).unwrap(),
                kind: BoutKind::Duel
            }
        ),
        Err(ArenaRefusal::Fugitive)
    );
    let far = arena.admit(3, offset(arena.center, 0, 2500));
    assert_eq!(
        arena.ask(far, ArenaRequest::Enter),
        Err(ArenaRefusal::NotHere)
    );
}

#[test]
fn arena_i06_duel_runs_invite_countdown_live_and_result() {
    let mut arena = Arena::new(0x0070_0006);
    let a = arena.admit(1, offset(arena.center, -1800, 0));
    let b = arena.admit(2, offset(arena.center, 1800, 0));
    let (ca, cb) = (CharacterId::new(1).unwrap(), CharacterId::new(2).unwrap());
    let invite = arena
        .ask(
            a,
            ArenaRequest::Invite {
                to: cb,
                kind: BoutKind::Duel,
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(
        arena.ask(
            a,
            ArenaRequest::Accept {
                invite,
                rosters: None
            }
        ),
        Err(ArenaRefusal::UnknownInvite),
        "only the invited explorer accepts"
    );
    let status = arena.world.arena_status(b.entity()).unwrap();
    assert_eq!(status.incoming.len(), 1);
    let bout = arena
        .ask(
            b,
            ArenaRequest::Accept {
                invite,
                rosters: None,
            },
        )
        .unwrap()
        .unwrap();
    let status = arena.world.arena_status(a.entity()).unwrap();
    assert_eq!(status.bout, Some((bout, 0)));
    assert!(matches!(status.bouts[0].phase, BoutPhase::Countdown { .. }));
    assert!(status.incoming.is_empty() && status.outgoing.is_empty());
    assert_eq!(arena.position(a.entity()), offset(arena.center, -500, -400));
    assert_eq!(arena.position(b.entity()), offset(arena.center, 500, -400));
    // Before the gong no blow counts.
    assert_eq!(arena.shoot(a, b.entity()), AttackOutcome::RuleRejected);
    arena.idle(20);
    let status = arena.world.arena_status(a.entity()).unwrap();
    assert!(matches!(status.bouts[0].phase, BoutPhase::Live { .. }));
    arena.knock_out(a, b.entity());
    let record = arena
        .events
        .iter()
        .find_map(|e| match e {
            ArenaEvent::BoutFinished(record) => Some(record.clone()),
            _ => None,
        })
        .expect("the duel reports its result");
    assert_eq!(record.id, bout);
    assert_eq!(record.kind, BoutKind::Duel);
    assert_eq!(record.winner, Some(0));
    assert_eq!(record.sides, [vec![ca], vec![cb]]);
    assert!(!arena.entrant(a.entity()) && !arena.entrant(b.entity()));
    let [west, east] = arena.preparation();
    assert_eq!(arena.position(a.entity()), west);
    assert_eq!(arena.position(b.entity()), east);
    assert!(arena.life.is_empty());
    assert!(
        arena
            .world
            .arena_status(a.entity())
            .unwrap()
            .bouts
            .is_empty()
    );
}

#[test]
fn arena_i07_group_bout_needs_matching_rosters_and_ends_when_a_side_falls() {
    let mut arena = Arena::new(0x0070_0007);
    let a = arena.admit(1, offset(arena.center, -1800, 300));
    let c = arena.admit(3, offset(arena.center, -1800, -300));
    let b = arena.admit(2, offset(arena.center, 1800, 0));
    let id = |n| CharacterId::new(n).unwrap();
    let invite = arena
        .ask(
            a,
            ArenaRequest::Invite {
                to: id(2),
                kind: BoutKind::Group,
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(
        arena.ask(
            b,
            ArenaRequest::Accept {
                invite,
                rosters: None
            }
        ),
        Err(ArenaRefusal::InvalidSides)
    );
    assert_eq!(
        arena.ask(
            b,
            ArenaRequest::Accept {
                invite,
                rosters: Some([vec![id(2)], vec![id(1)]])
            }
        ),
        Err(ArenaRefusal::InvalidSides),
        "the inviter leads side 0"
    );
    arena
        .ask(
            b,
            ArenaRequest::Accept {
                invite,
                rosters: Some([vec![id(1), id(3)], vec![id(2)]]),
            },
        )
        .unwrap();
    assert!(arena.entrant(c.entity()));
    arena.idle(20);
    arena.knock_out(b, a.entity());
    assert!(
        arena.entrant(c.entity()),
        "side 0 still stands: {:?} at {:?}",
        arena.events,
        arena.position(c.entity())
    );
    arena.knock_out(b, c.entity());
    let record = arena
        .events
        .iter()
        .find_map(|e| match e {
            ArenaEvent::BoutFinished(record) => Some(record.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(record.winner, Some(1));
    assert_eq!(record.knockouts.len(), 2);
    assert!(!arena.entrant(b.entity()));
}

#[test]
fn arena_i08_leaving_control_or_the_field_forfeits_the_bout() {
    let mut arena = Arena::new(0x0070_0008);
    let a = arena.admit(1, offset(arena.center, -1800, 0));
    let b = arena.admit(2, offset(arena.center, 1800, 0));
    let invite = arena
        .ask(
            a,
            ArenaRequest::Invite {
                to: CharacterId::new(2).unwrap(),
                kind: BoutKind::Duel,
            },
        )
        .unwrap()
        .unwrap();
    arena
        .ask(
            b,
            ArenaRequest::Accept {
                invite,
                rosters: None,
            },
        )
        .unwrap();
    arena.idle(20);
    arena.world.detach_control(b).unwrap();
    arena.idle(1);
    let record = arena
        .events
        .iter()
        .find_map(|e| match e {
            ArenaEvent::BoutFinished(record) => Some(record.clone()),
            _ => None,
        })
        .unwrap();
    assert_eq!(record.winner, Some(0));
    assert!(!arena.entrant(b.entity()));
    assert_eq!(arena.position(b.entity()), arena.preparation()[1]);
}

#[test]
fn arena_i09_state_survives_a_checkpoint_image() {
    let mut arena = Arena::new(0x0070_0009);
    let a = arena.admit(1, offset(arena.center, -1800, 0));
    let b = arena.admit(2, offset(arena.center, 1800, 0));
    let invite = arena
        .ask(
            a,
            ArenaRequest::Invite {
                to: CharacterId::new(2).unwrap(),
                kind: BoutKind::Duel,
            },
        )
        .unwrap()
        .unwrap();
    arena
        .ask(
            b,
            ArenaRequest::Accept {
                invite,
                rosters: None,
            },
        )
        .unwrap();
    arena
        .ask(a, ArenaRequest::SetInvites { accepting: false })
        .unwrap();
    let region = arena.world.region_mut_for_test(CAPITAL);
    let before = (region.arena.clone(), region.life(b.entity()).unwrap());
    let bytes = serde_json::to_vec(&region.image()).unwrap();
    let image: RegionImage = serde_json::from_slice(&bytes).unwrap();
    region.restore_image(image);
    assert_eq!(region.arena.bouts, before.0.bouts);
    assert_eq!(region.arena.invites_off, before.0.invites_off);
    assert!(region.arena_entrant(b.entity()));
    assert_eq!(region.life(b.entity()).unwrap(), before.1);
    // An idle arena adds nothing to an image.
    let idle = Arena::new(0x0070_000a);
    let text = serde_json::to_string(&idle.region().image()).unwrap();
    assert!(!text.contains("\"arena\""));
}

#[test]
fn arena_i10_nobody_wakes_up_on_the_field() {
    let mut arena = Arena::new(0x0070_000b);
    let a = arena.admit(1, offset(arena.center, -200, 0));
    assert_eq!(arena.position(a.entity()), arena.preparation()[0]);
    assert!(!arena.entrant(a.entity()));
}

#[test]
fn arena_i11_challenges_can_be_refused_and_are_bounded() {
    let mut arena = Arena::new(0x0070_000c);
    let a = arena.admit(1, offset(arena.center, -1800, 0));
    let b = arena.admit(2, offset(arena.center, 1800, 0));
    let cb = CharacterId::new(2).unwrap();
    arena
        .ask(b, ArenaRequest::SetInvites { accepting: false })
        .unwrap();
    assert_eq!(
        arena.ask(
            a,
            ArenaRequest::Invite {
                to: cb,
                kind: BoutKind::Duel
            }
        ),
        Err(ArenaRefusal::InvitesOff)
    );
    assert!(
        !arena
            .world
            .arena_status(a.entity())
            .unwrap()
            .duelists
            .contains(&cb)
    );
    arena
        .ask(b, ArenaRequest::SetInvites { accepting: true })
        .unwrap();
    let first = arena
        .ask(
            a,
            ArenaRequest::Invite {
                to: cb,
                kind: BoutKind::Duel,
            },
        )
        .unwrap();
    let again = arena
        .ask(
            a,
            ArenaRequest::Invite {
                to: cb,
                kind: BoutKind::Duel,
            },
        )
        .unwrap();
    assert_eq!(first, again, "a repeated challenge renews the first");
    assert_eq!(
        arena.ask(
            a,
            ArenaRequest::Invite {
                to: CharacterId::new(1).unwrap(),
                kind: BoutKind::Duel
            }
        ),
        Err(ArenaRefusal::InvalidSides)
    );
    arena
        .ask(
            b,
            ArenaRequest::Dismiss {
                invite: first.unwrap(),
            },
        )
        .unwrap();
    assert!(
        arena
            .world
            .arena_status(b.entity())
            .unwrap()
            .incoming
            .is_empty()
    );
    let expiring = arena
        .ask(
            a,
            ArenaRequest::Invite {
                to: cb,
                kind: BoutKind::Duel,
            },
        )
        .unwrap();
    arena.idle(201);
    assert_eq!(
        arena.ask(
            b,
            ArenaRequest::Accept {
                invite: expiring.unwrap(),
                rosters: None
            }
        ),
        Err(ArenaRefusal::UnknownInvite)
    );
}

#[test]
fn arena_i12_walking_off_the_free_field_keeps_the_explorer_where_it_stands() {
    let mut arena = Arena::new(0x0070_000d);
    let a = arena.admit(1, offset(arena.center, -1700, 0));
    arena.walk_on(a, offset(arena.center, -300, 0));
    let outside = offset(arena.center, -1800, 300);
    arena
        .world
        .region_mut_for_test(CAPITAL)
        .place_at(a.entity(), outside);
    arena.idle(1);
    assert!(!arena.entrant(a.entity()));
    assert_eq!(arena.position(a.entity()), outside);
    arena
        .ask(a, ArenaRequest::Enter)
        .expect_err("the rejoin wait applies");
}

#[test]
fn arena_i13_guardians_walk_spectators_off_the_sand() {
    let mut arena = Arena::new(0x0070_0013);
    let spectator = arena.admit(1, offset(arena.center, -1700, 0));
    let fighter = arena.admit(2, offset(arena.center, 1700, 0));
    arena.walk_on(fighter, offset(arena.center, 300, 0));
    // Never cleared: stepping onto the sand is not entering the arena.
    arena
        .world
        .region_mut_for_test(CAPITAL)
        .place_at(spectator.entity(), offset(arena.center, -300, 0));
    arena.idle(1);
    assert!(!arena.entrant(spectator.entity()));
    assert_eq!(arena.position(spectator.entity()), arena.preparation()[0]);
    assert!(arena.entrant(fighter.entity()), "fighters keep the field");
    // A cleared explorer that cannot fight (still on its rejoin wait) is walked off too.
    arena.ask(fighter, ArenaRequest::Leave).unwrap();
    arena.idle(1);
    assert_eq!(
        arena.ask(fighter, ArenaRequest::Enter),
        Err(ArenaRefusal::Cooldown)
    );
    arena
        .world
        .region_mut_for_test(CAPITAL)
        .place_at(fighter.entity(), offset(arena.center, 300, 0));
    arena.idle(1);
    assert!(!arena.entrant(fighter.entity()));
    assert_eq!(arena.position(fighter.entity()), arena.preparation()[1]);
}
