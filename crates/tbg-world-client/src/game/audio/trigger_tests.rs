//! Contract tests for when the client voices combat, footfalls and defeats (native request probe).

use std::sync::{Arc, mpsc::Receiver};

use bevy::math::{Vec2, Vec3};
use tbg_world_core::content::{ContentId, DefinitionKind};
use tbg_world_protocol::EntityLife;

use super::{
    decode::AudioBank,
    emit::{Emitter, Listener},
    entity_events::{self, EntityMemory},
    mixer::SharedMixer,
    moment_events::{self, MomentLog},
    native_playback::{NativePlayback, Request},
    profile::SfxShape,
    sink::PlaySink,
    variation::Variation,
};
use crate::game::{
    GameCatalog, GameFrame, PresentedTravel, RenderEntity, RiderFrame,
    cues::{Cue, CueKind, Surface},
    sync::{ACTION_DISMOUNTING, ACTION_RELOAD, ACTION_SHOOT},
};

const MANIFEST: &str = r#"{
  "schema_version": 2,
  "assets": [
    { "id": "crossbow_shot", "path": "a.ogg", "category": "sfx", "class": "weapon", "entity_key": "besta-tupi", "event": "shot" },
    { "id": "crossbow_impact", "path": "b.ogg", "category": "sfx", "class": "impact", "entity_key": "besta-tupi", "event": "impact" },
    { "id": "crossbow_reload", "path": "c.ogg", "category": "sfx", "class": "weapon", "entity_key": "besta-tupi", "event": "reload" },
    { "id": "creature_attack", "path": "d.ogg", "category": "sfx", "class": "creature", "entity_key": "forest-creature", "event": "attack" },
    { "id": "creature_call", "path": "e.ogg", "category": "sfx", "class": "creature", "entity_key": "forest-creature", "event": "call" },
    { "id": "creature_hit", "path": "f.ogg", "category": "sfx", "class": "creature", "entity_key": "forest-creature", "event": "hit" },
    { "id": "creature_death", "path": "g.ogg", "category": "sfx", "class": "creature", "entity_key": "forest-creature", "event": "death" },
    { "id": "creature_bodyfall", "path": "h.ogg", "category": "sfx", "class": "creature", "entity_key": "forest-creature", "event": "bodyfall" },
    { "id": "raptor_step_grass", "path": "i.ogg", "category": "sfx", "class": "footstep", "entity_key": "raptor", "event": "step", "surface": "grass" },
    { "id": "raptor_step_mud", "path": "j.ogg", "category": "sfx", "class": "footstep", "entity_key": "raptor", "event": "step", "surface": "mud" },
    { "id": "human_run_dirt", "path": "k.ogg", "category": "sfx", "class": "footstep", "entity_key": "human", "event": "run_step", "surface": "dirt" }
  ]
}"#;

const HUNTER: (u64, u64) = (1, 1);
const PREY: (u64, u64) = (7, 3);
const WINDUP: u8 = 2;
const CHARGE: u8 = 3;

struct Stage {
    catalog: GameCatalog,
    bank: AudioBank,
    mixer: SharedMixer,
    playback: NativePlayback,
    heard: Receiver<Request>,
    variation: Variation,
    entities: EntityMemory,
    moments: MomentLog,
    frame: GameFrame,
    /// The voice groups the last frame asked the local character to speak.
    spoken: Vec<&'static str>,
}

impl Stage {
    fn new() -> Self {
        let catalog = GameCatalog(Arc::new(crate::game::catalog::load().expect("catalog")));
        let mut bank = AudioBank::default();
        bank.parse_manifest_str(MANIFEST).expect("manifest");
        let (playback, heard) = NativePlayback::probe();
        let mut stage = Self {
            catalog,
            bank,
            mixer: SharedMixer::default(),
            playback,
            heard,
            variation: Variation::default(),
            entities: EntityMemory::default(),
            moments: MomentLog::default(),
            frame: GameFrame::default(),
            spoken: Vec::new(),
        };
        let mount = stage.body(HUNTER, DefinitionKind::Mount, "starter-mount", Vec2::ZERO);
        let prey = stage.body(
            PREY,
            DefinitionKind::Creature,
            "forest-creature",
            Vec2::new(600.0, 0.0),
        );
        stage.frame.entities = vec![
            RenderEntity {
                local: true,
                ..mount
            },
            prey,
        ];
        stage
    }

    fn body(&self, key: (u64, u64), kind: DefinitionKind, name: &str, at_cm: Vec2) -> RenderEntity {
        let content_ref = self
            .catalog
            .0
            .content_ref(ContentId { kind, key: name })
            .expect("public definition");
        RenderEntity {
            id: key.0,
            generation: key.1,
            content_ref,
            x_cm: at_cm.x,
            z_cm: at_cm.y,
            draw_x_cm: at_cm.x,
            draw_z_cm: at_cm.y,
            travel: PresentedTravel::default(),
            facing_radians: 0.0,
            local: false,
            hp: 30,
            max_hp: 30,
            life: EntityLife::Live,
            action: 0,
            weapon_id: 0,
            action_seq: 0,
            confirmed_shot: None,
            rider: RiderFrame::default(),
            pvp_flags: 0,
            appearance: 0,
            level: 0,
            standing: 0,
        }
    }

    /// Run one frame of both event sources and return the clip ids requested, in order.
    fn run(&mut self, due: &[Cue], now: f32) -> Vec<String> {
        self.shaped(due, now)
            .into_iter()
            .map(|(id, _)| id)
            .collect()
    }

    /// The same frame with how each requested effect was shaped for the listener.
    fn shaped(&mut self, due: &[Cue], now: f32) -> Vec<(String, Option<SfxShape>)> {
        let mut sink = PlaySink::Native {
            mixer: &self.mixer,
            playback: &self.playback,
        };
        let mut emitter = Emitter {
            bank: &mut self.bank,
            sink: &mut sink,
            variation: &mut self.variation,
            listener: Some(Listener {
                at: Vec2::ZERO,
                right: Vec2::X,
            }),
        };
        let (mut barks, mut interface) = (Vec::new(), Vec::new());
        entity_events::scan(
            &self.frame,
            &self.catalog,
            &mut self.entities,
            &mut self.moments,
            &mut emitter,
            &mut barks,
            now,
        );
        moment_events::play(
            due,
            &self.frame,
            &self.catalog,
            &mut self.moments,
            &mut emitter,
            &mut barks,
            &mut interface,
            now,
        );
        self.moments
            .voice_unseen_shots(&self.frame, &mut emitter, now);
        self.spoken = barks;
        self.heard.try_iter().map(Request::heard).collect()
    }
}

fn cue(source: (u64, u64), kind: CueKind) -> Cue {
    Cue {
        source,
        at: Vec3::new(1.0, 0.0, 0.0),
        kind,
        due: 0.0,
    }
}

fn shot(seq: u16, burst: u8) -> CueKind {
    CueKind::Shot {
        weapon_id: 0,
        seq,
        burst,
    }
}

#[test]
fn a_shot_sounds_at_its_muzzle_release_once_and_never_on_the_snapshot_edge() {
    let mut stage = Stage::new();
    assert!(stage.run(&[], 0.0).is_empty());

    // The confirmed action arrives: the report waits for the visible release.
    stage.frame.entities[0].action = ACTION_SHOOT;
    stage.frame.entities[0].action_seq = 1;
    assert!(stage.run(&[], 0.1).is_empty());
    // Repeated snapshots of the same action stay silent.
    assert!(stage.run(&[], 0.12).is_empty());

    let release = cue(HUNTER, shot(1, 0));
    assert_eq!(stage.run(&[release], 0.15), ["crossbow_shot"]);
    // A replayed moment, the contact and its replay: one impact, no second report.
    let contact = cue(
        HUNTER,
        CueKind::Impact {
            weapon_id: 0,
            seq: 1,
        },
    );
    assert_eq!(
        stage.run(&[release, contact, contact], 0.3),
        ["crossbow_impact"]
    );
    // The fallback window passes without a second report.
    assert!(stage.run(&[], 1.5).is_empty());

    // Both barrels of one confirmed shot are distinct moments.
    stage.frame.entities[0].action_seq = 2;
    stage.run(&[], 2.0);
    let barrels = [cue(HUNTER, shot(2, 0)), cue(HUNTER, shot(2, 1))];
    assert_eq!(stage.run(&barrels, 2.05).len(), 2);

    // A confirmed shot whose muzzle never appears is still voiced exactly once.
    stage.frame.entities[0].action_seq = 3;
    assert!(stage.run(&[], 3.0).is_empty());
    assert!(stage.run(&[], 3.3).is_empty());
    assert_eq!(stage.run(&[], 3.7), ["crossbow_shot"]);
    assert!(
        stage
            .run(&[release, cue(HUNTER, shot(3, 0))], 3.8)
            .is_empty()
    );

    // ART-015: the crossbow's reload sounds on its step markers (drawn by the presenter), so
    // the composite reload cue no longer plays at the start of the action.
    stage.frame.entities[0].action = ACTION_RELOAD;
    assert!(stage.run(&[], 4.0).is_empty());
    assert!(stage.run(&[], 4.1).is_empty());
}

#[test]
fn first_sightings_reentries_and_scene_changes_replay_nothing() {
    let mut stage = Stage::new();
    // A creature first seen mid-charge is silent; so is every later frame of that charge.
    stage.frame.entities[1].action = CHARGE;
    assert!(stage.run(&[], 0.0).is_empty());
    assert!(stage.run(&[], 0.1).is_empty());

    // Edges it performs while visible are voiced once each.
    stage.frame.entities[1].action = 0;
    stage.run(&[], 0.2);
    stage.frame.entities[1].action = WINDUP;
    assert_eq!(stage.run(&[], 0.3), ["creature_call"]);
    stage.frame.entities[1].action = CHARGE;
    assert_eq!(stage.run(&[], 0.4), ["creature_attack"]);
    assert!(stage.run(&[], 0.5).is_empty());

    // It leaves the interest area and returns mid-charge with a newer sequence: silent.
    let prey = stage.frame.entities.pop().expect("prey");
    stage.run(&[], 0.6);
    stage.frame.entities.push(RenderEntity {
        action_seq: 9,
        ..prey
    });
    assert!(stage.run(&[], 0.7).is_empty());

    // A remote hunter first seen with an old shot has nothing to voice, even much later.
    let stranger = stage.body(
        (40, 1),
        DefinitionKind::Mount,
        "starter-mount",
        Vec2::new(300.0, 0.0),
    );
    stage.frame.entities.push(RenderEntity {
        action: ACTION_SHOOT,
        action_seq: 77,
        ..stranger
    });
    assert!(stage.run(&[], 0.8).is_empty());
    assert!(stage.run(&[], 2.0).is_empty());

    // A new region or epoch clears every memory: unchanged rows are first sightings again.
    stage.entities.clear();
    stage.moments.clear();
    assert!(stage.run(&[], 2.1).is_empty());
}

#[test]
fn hits_defeats_and_body_falls_follow_the_presented_moment() {
    let mut stage = Stage::new();
    stage.run(&[], 0.0);
    // The newest snapshot already carries the damage; nothing sounds until it is shown.
    stage.frame.entities[1].hp = 12;
    assert!(stage.run(&[], 0.1).is_empty());
    assert_eq!(stage.run(&[cue(PREY, CueKind::Hit)], 0.3), ["creature_hit"]);
    // Pellets landing together do not stack the vocal.
    assert!(stage.run(&[cue(PREY, CueKind::Hit)], 0.35).is_empty());

    // The killing blow: the defeat is voiced, the hit reaction is not.
    stage.frame.entities[1].hp = 0;
    stage.frame.entities[1].life = EntityLife::Defeated;
    assert!(stage.run(&[], 0.9).is_empty());
    let fall = [cue(PREY, CueKind::Defeat), cue(PREY, CueKind::Hit)];
    assert_eq!(stage.run(&fall, 1.2), ["creature_death"]);
    // The carcass stays visible in later snapshots without dying again.
    assert!(stage.run(&[], 1.4).is_empty());
    assert_eq!(
        stage.run(&[cue(PREY, CueKind::BodyFall)], 1.9),
        ["creature_bodyfall"]
    );
    assert!(stage.run(&[cue(PREY, CueKind::BodyFall)], 2.0).is_empty());

    // A carcass that entered the view already fallen replays its pose without a sound,
    // and a moment whose body has left the view is dropped.
    let carcass = stage.body(
        (90, 1),
        DefinitionKind::Creature,
        "forest-creature",
        Vec2::ZERO,
    );
    stage.frame.entities.push(RenderEntity {
        life: EntityLife::Defeated,
        ..carcass
    });
    assert!(
        stage
            .run(&[cue((90, 1), CueKind::BodyFall)], 2.5)
            .is_empty()
    );
    assert!(stage.run(&[cue((555, 1), CueKind::Defeat)], 2.6).is_empty());
}

#[test]
fn own_shots_stay_centered_while_other_hunters_and_contacts_are_positioned() {
    let mut stage = Stage::new();
    let other = (40, 1);
    let stranger = stage.body(
        other,
        DefinitionKind::Mount,
        "starter-mount",
        Vec2::new(900.0, 0.0),
    );
    stage.frame.entities.push(stranger);
    stage.run(&[], 0.0);
    let at = |x: f32| Vec3::new(x, 1.4, 0.0);
    let own = Cue {
        at: at(0.8),
        ..cue(HUNTER, shot(1, 0))
    };
    let theirs = Cue {
        at: at(9.0),
        ..cue(other, shot(1, 0))
    };
    let contact = Cue {
        at: at(-6.0),
        ..cue(
            HUNTER,
            CueKind::Impact {
                weapon_id: 0,
                seq: 1,
            },
        )
    };
    let heard = stage.shaped(&[own, theirs, contact], 0.1);
    let shape = |index: usize| heard[index].1.expect("effect");
    // The listener's right is +X here.
    assert_eq!((shape(0).pan, shape(0).gain > 0.85), (0.0, true));
    assert!(shape(1).pan > 0.5 && shape(1).gain < shape(0).gain);
    assert!(shape(2).pan < -0.5);
    // The shot outranks everything a crowded scene could put in its way.
    assert!(shape(0).priority > shape(2).priority);
    // Subtle variation only: within 2 % of pitch.
    assert!((shape(0).rate - 1.0).abs() <= 0.0201);
}

#[test]
fn footfalls_use_the_walker_species_gait_and_ground() {
    let mut stage = Stage::new();
    stage.run(&[], 0.0);
    let step = |run, surface| CueKind::Footfall { run, surface };
    // The mount walks as a raptor on the ground under it.
    assert_eq!(
        stage.run(&[cue(HUNTER, step(false, Surface::Mud))], 0.1),
        ["raptor_step_mud"]
    );
    // No run recording exists for it: the run falls back to its step on that ground.
    assert_eq!(
        stage.run(&[cue(HUNTER, step(true, Surface::Grass))], 0.2),
        ["raptor_step_grass"]
    );
    // A person on foot is voiced as a human, whatever their appearance.
    let walker = stage.body(
        (60, 1),
        DefinitionKind::Rider,
        "rider",
        Vec2::new(200.0, 0.0),
    );
    stage.frame.entities.push(walker);
    stage.run(&[], 0.3);
    assert_eq!(
        stage.run(&[cue((60, 1), step(true, Surface::Dirt))], 0.4),
        ["human_run_dirt"]
    );
    // The forest creature has no footstep recording and stays silent rather than borrowing one.
    assert!(
        stage
            .run(&[cue(PREY, step(false, Surface::Grass))], 0.5)
            .is_empty()
    );
}

#[test]
fn the_local_character_remarks_on_dismounting_low_health_a_near_boss_and_its_own_defeat() {
    let mut stage = Stage::new();
    stage.run(&[], 0.0);
    assert!(stage.spoken.is_empty());

    stage.frame.entities[0].action = ACTION_DISMOUNTING;
    stage.run(&[], 0.1);
    assert_eq!(stage.spoken, ["dismount"]);
    stage.frame.entities[0].action = 0;

    // A healthy character only reacts. Under a third of its health it also says so.
    stage.frame.entities[0].hp = 25;
    stage.run(&[cue(HUNTER, CueKind::Hit)], 0.2);
    assert_eq!(stage.spoken, ["hurt"]);
    stage.frame.entities[0].hp = 9;
    stage.run(&[cue(HUNTER, CueKind::Hit)], 0.3);
    assert_eq!(stage.spoken, ["low_health", "hurt"]);

    // An ordinary animal winding up is no warning. A mini-boss within earshot is, a far one is not.
    stage.frame.entities[1].action = WINDUP;
    stage.run(&[], 0.4);
    assert!(stage.spoken.is_empty());
    let near = stage.body(
        (8, 1),
        DefinitionKind::Creature,
        "megatherium-alpha",
        Vec2::new(900.0, 0.0),
    );
    let far = stage.body(
        (9, 1),
        DefinitionKind::Creature,
        "megatherium-alpha",
        Vec2::new(4000.0, 0.0),
    );
    stage.frame.entities.extend([near, far]);
    stage.run(&[], 0.5);
    stage.frame.entities[3].action = WINDUP;
    stage.run(&[], 0.6);
    assert!(stage.spoken.is_empty());
    stage.frame.entities[2].action = WINDUP;
    stage.run(&[], 0.7);
    assert_eq!(stage.spoken, ["danger"]);

    stage.frame.entities[0].life = EntityLife::Defeated;
    stage.run(&[cue(HUNTER, CueKind::Defeat)], 0.8);
    assert_eq!(stage.spoken, ["death"]);
}
