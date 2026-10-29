//! The search space (P16-C step 8): every tunable number of a `Ruleset` as
//! a named knob with a step and bounds. `all` destructures `Ruleset`,
//! `UnitDef`, and `FormDef` without `..`, so a new field fails to compile
//! until it is registered here or marked untunable with a reason (C5).
//! A zero stays zero: the search never adds an ability a unit lacks.

use tbg_core::content::{FormDef, KindDef, StrongholdForm, UnitDef, ENERGY_SCALE, MIN_INTERVAL};
use tbg_core::{Archetype, Ruleset, FACTIONS, UNIT_KINDS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnitField {
    Cost,
    Hp,
    Damage,
    Interval,
    Range,
    Speed,
    Splash,
    Heal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FormField {
    HpBp,
    DmgBp,
    AtkBp,
    SpeedBp,
    RangeAdd,
    SplashAdd,
    HealBp,
    DmgAdd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KindField {
    HpBp,
    DmgBp,
    Tithe,
    AuraBp,
    AuraRange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrongholdFormField {
    HpBp,
    DmgBp,
    RangeAdd,
    Interval,
    SplashAdd,
    TitheAdd,
    AuraBpAdd,
    AuraRangeAdd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Knob {
    EnergyStart,
    EnergyCap,
    RegenRunning,
    RegenOvertime,
    EvolveCost(usize),
    StrongholdHp,
    StrongholdDamage,
    StrongholdInterval,
    StrongholdRange,
    /// Faction index, level index.
    Synergy(usize, usize),
    HatchEvery,
    HatchEveryHive,
    BeetleLifetime,
    /// `ALL_KINDS` index.
    Unit(usize, UnitField),
    /// `ALL_KINDS` index, form index `[A1, A2, B1, B2]`.
    Form(usize, usize, FormField),
    /// Arcana node index (bp per rank, GAME-DESIGN §9).
    Arcana(usize),
    /// Stronghold evolution cost, tier index 0..1.
    StrongholdEvolveCost(usize),
    /// Stronghold kind index, field.
    Kind(usize, KindField),
    /// Stronghold kind index, form index `[A1, A2, B1, B2]`, field.
    StrongholdForm(usize, usize, StrongholdFormField),
}

/// Arcana node names in serialization order (GAME-DESIGN §9).
const ARCANA_NAMES: [&str; 6] = [
    "guard",
    "assault",
    "piercing",
    "endurance",
    "resilience",
    "renewal",
];

/// Every knob whose canonical value is non-zero.
pub fn all(r: &Ruleset) -> Vec<Knob> {
    let Ruleset {
        energy_start,
        energy_cap,
        regen_running,
        regen_overtime,
        evolve_cost,
        stronghold_evolve_cost,
        stronghold_hp,
        stronghold_damage,
        stronghold_interval,
        stronghold_range,
        // Untunable: P16-B asks for evidence before touching thresholds.
        synergy_thresholds: _,
        synergies,
        hatch_every,
        hatch_every_hive,
        // Untunable: the Hatch ability's own limits (BR-U08), not balance.
        beetles_per_nester: _,
        beetle_lifetime,
        units,
        kinds,
        arcana_bp,
    } = r;
    let mut v = Vec::new();
    let mut add = |k: Knob, value: i64| {
        if value != 0 {
            v.push(k);
        }
    };
    add(Knob::EnergyStart, i64::from(*energy_start));
    add(Knob::EnergyCap, i64::from(*energy_cap));
    add(Knob::RegenRunning, i64::from(*regen_running));
    add(Knob::RegenOvertime, i64::from(*regen_overtime));
    for (i, c) in evolve_cost.iter().enumerate() {
        add(Knob::EvolveCost(i), i64::from(*c));
    }
    for (i, c) in stronghold_evolve_cost.iter().enumerate() {
        add(Knob::StrongholdEvolveCost(i), i64::from(*c));
    }
    add(Knob::StrongholdHp, i64::from(*stronghold_hp));
    add(Knob::StrongholdDamage, i64::from(*stronghold_damage));
    add(Knob::StrongholdInterval, i64::from(*stronghold_interval));
    add(Knob::StrongholdRange, i64::from(*stronghold_range));
    for (f, (_, bps)) in synergies.iter().enumerate() {
        for (l, bp) in bps.iter().enumerate() {
            add(Knob::Synergy(f, l), i64::from(*bp));
        }
    }
    add(Knob::HatchEvery, i64::from(*hatch_every));
    add(Knob::HatchEveryHive, i64::from(*hatch_every_hive));
    add(Knob::BeetleLifetime, i64::from(*beetle_lifetime));
    for (i, bp) in arcana_bp.iter().enumerate() {
        add(Knob::Arcana(i), i64::from(*bp));
    }
    for (i, k) in kinds.iter().enumerate() {
        let KindDef {
            // Identity, never tuned.
            kind: _,
            name: _,
            hp_bp,
            dmg_bp,
            tithe,
            aura_bp,
            aura_range,
            forms,
        } = k;
        for (field, value) in [
            (KindField::HpBp, i64::from(*hp_bp)),
            (KindField::DmgBp, i64::from(*dmg_bp)),
            (KindField::Tithe, i64::from(*tithe)),
            (KindField::AuraBp, i64::from(*aura_bp)),
            (KindField::AuraRange, i64::from(*aura_range)),
        ] {
            add(Knob::Kind(i, field), value);
        }
        for (j, f) in forms.iter().enumerate() {
            let StrongholdForm {
                name: _,
                hp_bp,
                dmg_bp,
                range_add,
                interval,
                splash_add,
                tithe_add,
                aura_bp_add,
                aura_range_add,
            } = f;
            for (field, value) in [
                (StrongholdFormField::HpBp, i64::from(*hp_bp)),
                (StrongholdFormField::DmgBp, i64::from(*dmg_bp)),
                (StrongholdFormField::RangeAdd, i64::from(*range_add)),
                (StrongholdFormField::Interval, i64::from(*interval)),
                (StrongholdFormField::SplashAdd, i64::from(*splash_add)),
                (StrongholdFormField::TitheAdd, i64::from(*tithe_add)),
                (StrongholdFormField::AuraBpAdd, i64::from(*aura_bp_add)),
                (
                    StrongholdFormField::AuraRangeAdd,
                    i64::from(*aura_range_add),
                ),
            ] {
                add(Knob::StrongholdForm(i, j, field), value);
            }
        }
    }
    for (k, u) in units.iter().enumerate() {
        let UnitDef {
            // Identity, never tuned.
            kind: _,
            name: _,
            faction: _,
            archetype: _,
            cost,
            hp,
            damage,
            interval,
            range,
            speed,
            splash,
            heal,
            // Untunable: slow/root rules are under review (P32).
            on_hit: _,
            forms,
        } = u;
        // Summons are tuned through their Nester's forms only.
        let shop = UNIT_KINDS.iter().any(|s| *s as usize == k);
        for (field, value) in [
            (UnitField::Cost, i64::from(*cost)),
            (UnitField::Hp, i64::from(*hp)),
            (UnitField::Damage, i64::from(*damage)),
            (UnitField::Interval, i64::from(*interval)),
            (UnitField::Range, i64::from(*range)),
            (UnitField::Speed, i64::from(*speed)),
            (UnitField::Splash, i64::from(*splash)),
            (UnitField::Heal, i64::from(*heal)),
        ] {
            if shop || field != UnitField::Cost {
                add(Knob::Unit(k, field), value);
            }
        }
        for (i, f) in forms.iter().enumerate() {
            let FormDef {
                name: _,
                hp_bp,
                dmg_bp,
                atk_bp,
                speed_bp,
                range_add,
                splash_add,
                heal_bp,
                dmg_add,
                on_hit: _,
            } = f;
            for (field, value) in [
                (FormField::HpBp, hp_bp),
                (FormField::DmgBp, dmg_bp),
                (FormField::AtkBp, atk_bp),
                (FormField::SpeedBp, speed_bp),
                (FormField::RangeAdd, range_add),
                (FormField::SplashAdd, splash_add),
                (FormField::HealBp, heal_bp),
                (FormField::DmgAdd, dmg_add),
            ] {
                add(Knob::Form(k, i, field), i64::from(*value));
            }
        }
    }
    v
}

fn unit_field(u: &mut UnitDef, f: UnitField) -> &mut dyn Field {
    match f {
        UnitField::Cost => &mut u.cost,
        UnitField::Hp => &mut u.hp,
        UnitField::Damage => &mut u.damage,
        UnitField::Interval => &mut u.interval,
        UnitField::Range => &mut u.range,
        UnitField::Speed => &mut u.speed,
        UnitField::Splash => &mut u.splash,
        UnitField::Heal => &mut u.heal,
    }
}

fn kind_field(k: &mut KindDef, f: KindField) -> &mut dyn Field {
    match f {
        KindField::HpBp => &mut k.hp_bp,
        KindField::DmgBp => &mut k.dmg_bp,
        KindField::Tithe => &mut k.tithe,
        KindField::AuraBp => &mut k.aura_bp,
        KindField::AuraRange => &mut k.aura_range,
    }
}

fn stronghold_form_field(d: &mut StrongholdForm, f: StrongholdFormField) -> &mut dyn Field {
    match f {
        StrongholdFormField::HpBp => &mut d.hp_bp,
        StrongholdFormField::DmgBp => &mut d.dmg_bp,
        StrongholdFormField::RangeAdd => &mut d.range_add,
        StrongholdFormField::Interval => &mut d.interval,
        StrongholdFormField::SplashAdd => &mut d.splash_add,
        StrongholdFormField::TitheAdd => &mut d.tithe_add,
        StrongholdFormField::AuraBpAdd => &mut d.aura_bp_add,
        StrongholdFormField::AuraRangeAdd => &mut d.aura_range_add,
    }
}

fn form_field(d: &mut FormDef, f: FormField) -> &mut dyn Field {
    match f {
        FormField::HpBp => &mut d.hp_bp,
        FormField::DmgBp => &mut d.dmg_bp,
        FormField::AtkBp => &mut d.atk_bp,
        FormField::SpeedBp => &mut d.speed_bp,
        FormField::RangeAdd => &mut d.range_add,
        FormField::SplashAdd => &mut d.splash_add,
        FormField::HealBp => &mut d.heal_bp,
        FormField::DmgAdd => &mut d.dmg_add,
    }
}

/// An integer field of any width, read and written as `i64`.
trait Field {
    fn get(&self) -> i64;
    fn set(&mut self, v: i64);
}

macro_rules! field {
    ($($t:ty),*) => {$(
        impl Field for $t {
            fn get(&self) -> i64 { i64::from(*self) }
            fn set(&mut self, v: i64) { *self = v.clamp(<$t>::MIN as i64, <$t>::MAX as i64) as $t; }
        }
    )*};
}
field!(u16, u32, i32);

fn slot(r: &mut Ruleset, k: Knob) -> &mut dyn Field {
    match k {
        Knob::EnergyStart => &mut r.energy_start,
        Knob::EnergyCap => &mut r.energy_cap,
        Knob::RegenRunning => &mut r.regen_running,
        Knob::RegenOvertime => &mut r.regen_overtime,
        Knob::EvolveCost(i) => &mut r.evolve_cost[i],
        Knob::StrongholdHp => &mut r.stronghold_hp,
        Knob::StrongholdDamage => &mut r.stronghold_damage,
        Knob::StrongholdInterval => &mut r.stronghold_interval,
        Knob::StrongholdRange => &mut r.stronghold_range,
        Knob::Synergy(f, l) => &mut r.synergies[f].1[l],
        Knob::HatchEvery => &mut r.hatch_every,
        Knob::HatchEveryHive => &mut r.hatch_every_hive,
        Knob::BeetleLifetime => &mut r.beetle_lifetime,
        Knob::Unit(k, f) => unit_field(&mut r.units[k], f),
        Knob::Form(k, i, f) => form_field(&mut r.units[k].forms[i], f),
        Knob::Arcana(i) => &mut r.arcana_bp[i],
        Knob::StrongholdEvolveCost(i) => &mut r.stronghold_evolve_cost[i],
        Knob::Kind(i, f) => kind_field(&mut r.kinds[i], f),
        Knob::StrongholdForm(i, j, f) => stronghold_form_field(&mut r.kinds[i].forms[j], f),
    }
}

pub fn get(r: &Ruleset, k: Knob) -> i64 {
    let mut copy = r.clone();
    slot(&mut copy, k).get()
}

pub fn set(r: &mut Ruleset, k: Knob, v: i64) {
    slot(r, k).set(v);
}

/// Step size and how many steps away from canon the search may go.
pub fn step(k: Knob, canon: i64) -> (i64, i64) {
    let five_percent = (canon.abs() / 20).max(1);
    match k {
        Knob::EnergyStart
        | Knob::EnergyCap
        | Knob::EvolveCost(_)
        // Whole Energy, at most ±25 % (one step for every current cost).
        | Knob::Unit(_, UnitField::Cost) => {
            let e = i64::from(ENERGY_SCALE);
            (e, (canon / 4 / e).max(1))
        }
        // P17-A: ±1 Energy per step, one step either way.
        Knob::StrongholdEvolveCost(_) => (i64::from(ENERGY_SCALE), 1),
        // P17-A: one percentage point, at most ±10 pp around canon.
        Knob::Kind(_, KindField::HpBp | KindField::DmgBp | KindField::AuraBp)
        | Knob::StrongholdForm(_, _, StrongholdFormField::HpBp | StrongholdFormField::DmgBp | StrongholdFormField::AuraBpAdd) => {
            (100, 10)
        }
        // P17-A: Tithe 0–3, at most three steps.
        Knob::Kind(_, KindField::Tithe)
        | Knob::StrongholdForm(_, _, StrongholdFormField::TitheAdd) => (1, 3),
        // P17-A: radius in half tiles.
        Knob::Kind(_, KindField::AuraRange)
        | Knob::StrongholdForm(_, _, StrongholdFormField::AuraRangeAdd) => (500, 10),
        // P17-A: interval in ticks, at most ±3.
        Knob::StrongholdForm(_, _, StrongholdFormField::Interval) => (1, 3),
        // P17-A: splash in tenths of a tile.
        Knob::StrongholdForm(_, _, StrongholdFormField::SplashAdd) => (100, 5),
        Knob::Form(_, _, FormField::RangeAdd | FormField::SplashAdd | FormField::DmgAdd) => {
            (five_percent, 5)
        }
        Knob::Form(..) => (500, 4),
        // One percentage point per rank, at most ±2 (P34 sensitivity).
        Knob::Arcana(_) => (100, 2),
        _ => (five_percent, 5),
    }
}

/// Smallest value a knob may take (a positive value stays positive).
fn floor(k: Knob) -> i64 {
    match k {
        Knob::EnergyStart
        | Knob::EnergyCap
        | Knob::EvolveCost(_)
        | Knob::StrongholdEvolveCost(_)
        | Knob::Unit(_, UnitField::Cost) => i64::from(ENERGY_SCALE),
        Knob::Unit(_, UnitField::Interval)
        | Knob::StrongholdInterval
        | Knob::StrongholdForm(_, _, StrongholdFormField::Interval) => i64::from(MIN_INTERVAL),
        _ => 1,
    }
}

/// `canon` moved by `steps` steps, clamped to the knob's bounds.
pub fn moved(k: Knob, canon: i64, steps: i64) -> i64 {
    let (size, max) = step(k, canon);
    (canon + size * steps.clamp(-max, max)).max(floor(k))
}

/// Display and `--apply` name: `Rampart.cost`, `Archer.Longbow.dmg_bp`.
pub fn name(r: &Ruleset, k: Knob) -> String {
    let unit = |i: usize| format!("{:?}", r.units[i].kind);
    match k {
        Knob::EvolveCost(i) => format!("evolve_cost.{i}"),
        Knob::StrongholdEvolveCost(i) => format!("stronghold_evolve_cost.{i}"),
        Knob::Arcana(i) => format!("arcana.{}", ARCANA_NAMES[i]),
        Knob::Synergy(f, l) => format!("synergy.{:?}.{}", FACTIONS[f], l + 1).to_lowercase(),
        Knob::Unit(i, f) => format!("{}.{}", unit(i), snake(&format!("{f:?}"))),
        Knob::Form(i, j, f) => format!(
            "{}.{}.{}",
            unit(i),
            r.units[i].forms[j].name.replace(' ', ""),
            snake(&format!("{f:?}"))
        ),
        Knob::Kind(i, f) => format!(
            "{}.{}",
            r.kinds[i].name.replace(' ', ""),
            snake(&format!("{f:?}"))
        ),
        Knob::StrongholdForm(i, j, f) => format!(
            "{}.{}.{}",
            r.kinds[i].name.replace(' ', ""),
            r.kinds[i].forms[j].name.replace(' ', ""),
            snake(&format!("{f:?}"))
        ),
        other => snake(&format!("{other:?}")),
    }
}

fn snake(s: &str) -> String {
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if c.is_uppercase() && i > 0 {
            out.push('_');
        }
        out.extend(c.to_lowercase());
    }
    out
}

/// Parse `name=value,name=value` against the knobs of `r` and apply it.
pub fn apply(r: &mut Ruleset, spec: &str) -> Result<(), String> {
    let knobs = all(r);
    for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (n, v) = part
            .split_once('=')
            .ok_or(format!("`{part}`: expected name=value"))?;
        let k = knobs
            .iter()
            .copied()
            .find(|&k| name(r, k).eq_ignore_ascii_case(n.trim()))
            .ok_or(format!("unknown knob `{n}`"))?;
        let v: i64 = v
            .trim()
            .parse()
            .map_err(|_| format!("`{part}`: value is not an integer"))?;
        set(r, k, v);
    }
    valid(r)
}

/// Role invariants (Proposed, GAME-DESIGN §5 note). A candidate breaking
/// one is discarded before any match is played.
pub fn valid(r: &Ruleset) -> Result<(), String> {
    for k in UNIT_KINDS {
        let d = r.def(k);
        if d.range > r.stronghold_range {
            return Err(format!("{:?}: base range above the Stronghold's", k));
        }
        if d.cost < ENERGY_SCALE || d.cost > r.energy_cap {
            return Err(format!("{:?}: cost outside 1..=cap Energy", k));
        }
        if d.interval < MIN_INTERVAL {
            return Err(format!("{:?}: interval below the minimum", k));
        }
    }
    if r.synergies.iter().any(|(_, bp)| bp[0] > bp[1]) {
        return Err("a level-1 Synergy bonus above its level-2 bonus".into());
    }
    if r.evolve_cost.iter().any(|&c| c > r.energy_cap) || r.energy_start > r.energy_cap {
        return Err("Evolution cost or start Energy above the cap".into());
    }
    for f in FACTIONS {
        let units: Vec<&UnitDef> = UNIT_KINDS
            .iter()
            .map(|&k| r.def(k))
            .filter(|d| d.faction == f)
            .collect();
        // The faction's best unit by `key` belongs to the Archetype, if any.
        let leads = |a: Archetype, key: &dyn Fn(&UnitDef) -> i64| {
            let top = units.iter().map(|d| key(d)).max().unwrap_or(0);
            !units.iter().any(|d| d.archetype == a)
                || units.iter().any(|d| d.archetype == a && key(d) == top)
        };
        if !leads(Archetype::Tank, &|d| {
            i64::from(d.hp) * 1_000 / i64::from(d.cost.max(1))
        }) {
            return Err(format!(
                "{f:?}: a Tank no longer has the most HP per Energy"
            ));
        }
        if !leads(Archetype::Ranged, &|d| i64::from(d.range)) {
            return Err(format!(
                "{f:?}: a Ranged unit no longer has the longest range"
            ));
        }
    }
    Ok(())
}
