//! Write a snapshot as the difference from the previous snapshot of the same ordered stream.
//!
//! ADR-0048. A WebSocket delivers frames in order and a lost frame ends the
//! connection, so the last snapshot written on a stream is the baseline the
//! peer holds, with no acknowledgment. The decoded snapshot is complete and
//! identical to the full one; only its bytes on the wire change.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{
    EntityLife, EntityRow, MAX_SNAPSHOT_FRAME, MAX_SNAPSHOT_ROWS, RiderPose, Snapshot, WireError,
    codec::{Reader, Writer},
};

/// ADR-0048 wire 1.21: a snapshot written against the stream's baseline.
pub(crate) const SNAPSHOT_DELTA: u8 = 0x94;

// Field mask of a changed row. The fields that change every few frames come
// first, so the usual mask fits one varint byte.
const X: u16 = 1 << 0;
const Z: u16 = 1 << 1;
const FACING: u16 = 1 << 2;
const ACTION: u16 = 1 << 3;
const ACTION_SEQ: u16 = 1 << 4;
const HP: u16 = 1 << 5;
const RIDER: u16 = 1 << 6;
const LIFE: u16 = 1 << 7;
const WEAPON: u16 = 1 << 8;
const CONTENT: u16 = 1 << 9;
const MAX_HP: u16 = 1 << 10;
const PVP: u16 = 1 << 11;
const APPEARANCE: u16 = 1 << 12;
const LEVEL: u16 = 1 << 13;
const STANDING: u16 = 1 << 14;
const ALL_FIELDS: u16 = (1 << 15) - 1;

/// Predictions extrapolate at most this many ticks; the bound keeps the
/// arithmetic in range without changing any realistic stream.
const MAX_PREDICTED_TICKS: u64 = 1 << 20;

/// The last snapshot a stream carried and how each of its rows moved since
/// the one before. Encoder and decoder build it by the same rules, so both
/// predict the same positions.
#[derive(Clone, Debug)]
pub(crate) struct Baseline {
    view: Arc<Snapshot>,
    /// Per row of `view`: its movement over the previous `span` ticks; zero
    /// for a row that entered and for every row of a full snapshot.
    motion: Vec<(i32, i32)>,
    span: u64,
}

impl Baseline {
    /// A full snapshot starts over: nothing is known about motion yet.
    pub(crate) fn fresh(view: Arc<Snapshot>) -> Self {
        let motion = vec![(0, 0); view.rows.len()];
        Self {
            view,
            motion,
            span: 0,
        }
    }

    /// The baseline after a delta from `self` to `view`.
    pub(crate) fn follow(&self, view: Arc<Snapshot>) -> Self {
        let mut motion = vec![(0, 0); view.rows.len()];
        for (old, new) in Pairs::new(&self.view.rows, &view.rows).kept() {
            let (before, after) = (&self.view.rows[old], &view.rows[new]);
            motion[new] = (
                after.x_cm.wrapping_sub(before.x_cm),
                after.z_cm.wrapping_sub(before.z_cm),
            );
        }
        let span = view.server_tick.wrapping_sub(self.view.server_tick);
        Self { view, motion, span }
    }

    pub(crate) fn region_epoch(&self) -> u64 {
        self.view.region_epoch
    }

    /// Where a kept row is expected at `tick` if it keeps its last motion.
    fn predict(&self, index: usize, tick: u64) -> (i32, i32) {
        let row = &self.view.rows[index];
        let (dx, dz) = self.motion[index];
        if self.span == 0 || self.span > MAX_PREDICTED_TICKS {
            return (row.x_cm, row.z_cm);
        }
        let elapsed = tick
            .wrapping_sub(self.view.server_tick)
            .min(MAX_PREDICTED_TICKS) as i64;
        let span = self.span as i64;
        let step = |motion: i32| (i64::from(motion) * elapsed / span) as i32;
        (
            row.x_cm.wrapping_add(step(dx)),
            row.z_cm.wrapping_add(step(dz)),
        )
    }
}

/// Header values relative to the baseline's; wrapping keeps every value representable.
#[derive(Serialize, Deserialize)]
struct DeltaHeader {
    /// Low byte of the baseline's view sequence: a decoder holding another
    /// baseline rejects the frame instead of building a wrong view.
    baseline: u8,
    view_seq: u64,
    server_tick: u64,
    last_applied_move_seq: u64,
    last_resolved_client_seq: u64,
    self_attack_ready_tick: u64,
    self_experience: u32,
    /// Signed, so a pool that drains or recovers a little costs one byte either way.
    self_stamina: i16,
    entered: u8,
}

/// The merge of two entity-ordered row lists. A row is kept when the same
/// entity lifetime is in both; a reused ID with a new generation leaves and enters.
struct Pairs<'a> {
    old: &'a [EntityRow],
    new: &'a [EntityRow],
}

#[derive(Clone, Copy)]
enum Pair {
    Left(usize),
    Kept(usize, usize),
    Entered(usize),
}

impl<'a> Pairs<'a> {
    fn new(old: &'a [EntityRow], new: &'a [EntityRow]) -> Self {
        Self { old, new }
    }

    fn walk(&self) -> impl Iterator<Item = Pair> + '_ {
        let (mut i, mut j) = (0, 0);
        std::iter::from_fn(move || {
            let pair = match (self.old.get(i), self.new.get(j)) {
                (None, None) => return None,
                (Some(_), None) => Pair::Left(i),
                (None, Some(_)) => Pair::Entered(j),
                (Some(old), Some(new)) if old.entity_id < new.entity_id => Pair::Left(i),
                (Some(old), Some(new)) if old.entity_id > new.entity_id => Pair::Entered(j),
                (Some(old), Some(new)) if old.entity_generation == new.entity_generation => {
                    Pair::Kept(i, j)
                }
                // Same ID, another lifetime: the old one leaves before the new one enters.
                (Some(_), Some(_)) => Pair::Left(i),
            };
            match pair {
                Pair::Left(_) => i += 1,
                Pair::Entered(_) => j += 1,
                Pair::Kept(..) => {
                    i += 1;
                    j += 1;
                }
            }
            Some(pair)
        })
    }

    fn kept(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.walk().filter_map(|pair| match pair {
            Pair::Kept(old, new) => Some((old, new)),
            _ => None,
        })
    }
}

/// Encode `view` against `base`. The caller has validated `view` and checked
/// that both share a region epoch.
pub(crate) fn encode(base: &Baseline, view: &Snapshot) -> Result<Vec<u8>, WireError> {
    let tick = view.server_tick;
    let (mut left, mut changed) = (0_u128, 0_u128);
    let (mut kept, mut entered) = (0, Vec::new());
    let mut writer = Writer::new(SNAPSHOT_DELTA, MAX_SNAPSHOT_FRAME);
    let mut changes = Writer::detached(MAX_SNAPSHOT_FRAME);
    for pair in Pairs::new(&base.view.rows, &view.rows).walk() {
        match pair {
            Pair::Left(old) => left |= 1 << old,
            Pair::Entered(new) => entered.push(new),
            Pair::Kept(old, new) => {
                let mask = write_changes(
                    &mut changes,
                    &base.view.rows[old],
                    base.predict(old, tick),
                    &view.rows[new],
                )?;
                if mask != 0 {
                    changed |= 1 << kept;
                }
                kept += 1;
            }
        }
    }
    writer.append(&DeltaHeader {
        baseline: base.view.view_seq as u8,
        view_seq: view.view_seq.wrapping_sub(base.view.view_seq),
        server_tick: tick.wrapping_sub(base.view.server_tick),
        last_applied_move_seq: view
            .last_applied_move_seq
            .wrapping_sub(base.view.last_applied_move_seq),
        last_resolved_client_seq: view
            .last_resolved_client_seq
            .wrapping_sub(base.view.last_resolved_client_seq),
        self_attack_ready_tick: view
            .self_attack_ready_tick
            .wrapping_sub(base.view.self_attack_ready_tick),
        self_experience: view.self_experience.wrapping_sub(base.view.self_experience),
        self_stamina: view.self_stamina.wrapping_sub(base.view.self_stamina) as i16,
        entered: u8::try_from(entered.len()).map_err(|_| WireError::InvalidCount)?,
    })?;
    write_set(&mut writer, left, base.view.rows.len())?;
    write_set(&mut writer, changed, kept)?;
    writer.append_bytes(&changes.finish())?;
    for new in entered {
        writer.append(&view.rows[new])?;
    }
    Ok(writer.finish())
}

/// Decode the body of a delta frame against `base`. The caller validates the result.
pub(crate) fn decode(base: &Baseline, reader: &mut Reader<'_>) -> Result<Snapshot, WireError> {
    let header: DeltaHeader = reader.take()?;
    if header.baseline != base.view.view_seq as u8 {
        return Err(WireError::StaleView);
    }
    let old_rows = &base.view.rows;
    let left = read_set(reader, old_rows.len())?;
    let kept = old_rows.len() - left.count_ones() as usize;
    let changed = read_set(reader, kept)?;
    let entered = usize::from(header.entered);
    if !(1..=MAX_SNAPSHOT_ROWS).contains(&(kept + entered)) {
        return Err(WireError::InvalidCount);
    }
    let tick = base.view.server_tick.wrapping_add(header.server_tick);
    let mut kept_rows = Vec::with_capacity(kept);
    for (old, row) in old_rows.iter().enumerate() {
        if left & (1 << old) != 0 {
            continue;
        }
        let mut next = *row;
        (next.x_cm, next.z_cm) = base.predict(old, tick);
        if changed & (1 << kept_rows.len()) != 0 {
            read_changes(reader, &mut next)?;
        }
        kept_rows.push(next);
    }
    let mut entered_rows = Vec::with_capacity(entered);
    for _ in 0..entered {
        entered_rows.push(reader.take::<EntityRow>()?);
    }
    Ok(Snapshot {
        region_epoch: base.view.region_epoch,
        view_seq: base.view.view_seq.wrapping_add(header.view_seq),
        server_tick: tick,
        last_applied_move_seq: base
            .view
            .last_applied_move_seq
            .wrapping_add(header.last_applied_move_seq),
        last_resolved_client_seq: base
            .view
            .last_resolved_client_seq
            .wrapping_add(header.last_resolved_client_seq),
        self_attack_ready_tick: base
            .view
            .self_attack_ready_tick
            .wrapping_add(header.self_attack_ready_tick),
        self_experience: base
            .view
            .self_experience
            .wrapping_add(header.self_experience),
        self_stamina: base
            .view
            .self_stamina
            .wrapping_add(header.self_stamina as u16),
        rows: merge(kept_rows, entered_rows)?,
    })
}

/// Interleave kept and entered rows by entity ID; the full snapshot is ordered the same way.
fn merge(kept: Vec<EntityRow>, entered: Vec<EntityRow>) -> Result<Vec<EntityRow>, WireError> {
    let mut rows = Vec::with_capacity(kept.len() + entered.len());
    let (mut kept, mut entered) = (kept.into_iter().peekable(), entered.into_iter().peekable());
    loop {
        let next = match (kept.peek(), entered.peek()) {
            (None, None) => return Ok(rows),
            (Some(_), None) => kept.next(),
            (None, Some(_)) => entered.next(),
            (Some(a), Some(b)) if a.entity_id < b.entity_id => kept.next(),
            (Some(a), Some(b)) if a.entity_id > b.entity_id => entered.next(),
            (Some(_), Some(_)) => return Err(WireError::UnorderedEntities),
        };
        rows.extend(next);
    }
}

/// Write the fields of `new` that differ from `old` (positions: from the
/// prediction) and return their mask; nothing is written for an unchanged row.
fn write_changes(
    writer: &mut Writer,
    old: &EntityRow,
    predicted: (i32, i32),
    new: &EntityRow,
) -> Result<u16, WireError> {
    let flags = [
        (X, new.x_cm != predicted.0),
        (Z, new.z_cm != predicted.1),
        (FACING, new.facing != old.facing),
        (ACTION, new.action != old.action),
        (ACTION_SEQ, new.action_seq != old.action_seq),
        (HP, new.hp != old.hp),
        (RIDER, new.rider != old.rider),
        (LIFE, new.life != old.life),
        (WEAPON, new.weapon_id != old.weapon_id),
        (CONTENT, new.content_ref != old.content_ref),
        (MAX_HP, new.max_hp != old.max_hp),
        (PVP, new.pvp_flags != old.pvp_flags),
        (APPEARANCE, new.appearance != old.appearance),
        (LEVEL, new.level != old.level),
        (STANDING, new.standing != old.standing),
    ];
    let mask = flags
        .iter()
        .filter(|(_, differs)| *differs)
        .fold(0, |mask, (bit, _)| mask | bit);
    if mask == 0 {
        return Ok(0);
    }
    writer.append(&mask)?;
    let has = |bit: u16| mask & bit != 0;
    if has(X) {
        writer.append(&new.x_cm.wrapping_sub(predicted.0))?;
    }
    if has(Z) {
        writer.append(&new.z_cm.wrapping_sub(predicted.1))?;
    }
    if has(FACING) {
        writer.append(&new.facing)?;
    }
    if has(ACTION) {
        writer.append(&new.action)?;
    }
    if has(ACTION_SEQ) {
        writer.append(&new.action_seq.wrapping_sub(old.action_seq))?;
    }
    if has(HP) {
        writer.append(&new.hp)?;
    }
    if has(RIDER) {
        writer.append(&new.rider)?;
    }
    write_rare(writer, mask, new)?;
    Ok(mask)
}

fn write_rare(writer: &mut Writer, mask: u16, new: &EntityRow) -> Result<(), WireError> {
    let has = |bit: u16| mask & bit != 0;
    if has(LIFE) {
        writer.append(&new.life)?;
    }
    if has(WEAPON) {
        writer.append(&new.weapon_id)?;
    }
    if has(CONTENT) {
        writer.append(&new.content_ref)?;
    }
    if has(MAX_HP) {
        writer.append(&new.max_hp)?;
    }
    if has(PVP) {
        writer.append(&new.pvp_flags)?;
    }
    if has(APPEARANCE) {
        writer.append(&new.appearance)?;
    }
    if has(LEVEL) {
        writer.append(&new.level)?;
    }
    if has(STANDING) {
        writer.append(&new.standing)?;
    }
    Ok(())
}

/// Apply one changed row's fields to its predicted copy. A flagged field must
/// change something, so each view has exactly one delta encoding.
fn read_changes(reader: &mut Reader<'_>, row: &mut EntityRow) -> Result<(), WireError> {
    let mask: u16 = reader.take()?;
    if mask == 0 || mask & !ALL_FIELDS != 0 {
        return Err(WireError::NonCanonical);
    }
    let has = |bit: u16| mask & bit != 0;
    if has(X) {
        row.x_cm = row.x_cm.wrapping_add(nonzero(reader.take::<i32>()?)?);
    }
    if has(Z) {
        row.z_cm = row.z_cm.wrapping_add(nonzero(reader.take::<i32>()?)?);
    }
    if has(FACING) {
        replace(&mut row.facing, reader.take()?)?;
    }
    if has(ACTION) {
        replace(&mut row.action, reader.take()?)?;
    }
    if has(ACTION_SEQ) {
        row.action_seq = row.action_seq.wrapping_add(nonzero(reader.take::<u16>()?)?);
    }
    if has(HP) {
        replace(&mut row.hp, reader.take()?)?;
    }
    if has(RIDER) {
        replace::<Option<RiderPose>>(&mut row.rider, reader.take()?)?;
    }
    read_rare(reader, mask, row)
}

fn read_rare(reader: &mut Reader<'_>, mask: u16, row: &mut EntityRow) -> Result<(), WireError> {
    let has = |bit: u16| mask & bit != 0;
    if has(LIFE) {
        replace::<EntityLife>(&mut row.life, reader.take()?)?;
    }
    if has(WEAPON) {
        replace(&mut row.weapon_id, reader.take()?)?;
    }
    if has(CONTENT) {
        replace(&mut row.content_ref, reader.take()?)?;
    }
    if has(MAX_HP) {
        replace(&mut row.max_hp, reader.take()?)?;
    }
    if has(PVP) {
        replace(&mut row.pvp_flags, reader.take()?)?;
    }
    if has(APPEARANCE) {
        replace(&mut row.appearance, reader.take()?)?;
    }
    if has(LEVEL) {
        replace(&mut row.level, reader.take()?)?;
    }
    if has(STANDING) {
        replace(&mut row.standing, reader.take()?)?;
    }
    Ok(())
}

fn replace<T: PartialEq>(field: &mut T, value: T) -> Result<(), WireError> {
    if *field == value {
        return Err(WireError::NonCanonical);
    }
    *field = value;
    Ok(())
}

fn nonzero<T: Default + PartialEq>(value: T) -> Result<T, WireError> {
    if value == T::default() {
        return Err(WireError::NonCanonical);
    }
    Ok(value)
}

/// How a set of row indices below `universe` (at most 128) is written:
/// member gaps when few are in it, non-member gaps when few are out, else a
/// bitmap. Each gap is one byte because no index reaches 128.
#[derive(Clone, Copy, PartialEq)]
enum Form {
    Members,
    Absentees,
    Bitmap,
}

fn form(count: usize, universe: usize) -> Form {
    let (absentees, bitmap) = (universe - count, universe.div_ceil(8));
    if count <= absentees && count <= bitmap {
        Form::Members
    } else if absentees <= bitmap {
        Form::Absentees
    } else {
        Form::Bitmap
    }
}

fn universe_mask(universe: usize) -> u128 {
    if universe >= 128 {
        u128::MAX
    } else {
        (1 << universe) - 1
    }
}

fn write_set(writer: &mut Writer, set: u128, universe: usize) -> Result<(), WireError> {
    if universe == 0 {
        return Ok(());
    }
    let count = set.count_ones() as usize;
    writer.append(&(count as u8))?;
    match form(count, universe) {
        Form::Members => write_gaps(writer, set),
        Form::Absentees => write_gaps(writer, !set & universe_mask(universe)),
        Form::Bitmap => writer.append_bytes(&set.to_le_bytes()[..universe.div_ceil(8)]),
    }
}

fn write_gaps(writer: &mut Writer, mut set: u128) -> Result<(), WireError> {
    let mut next = 0;
    while set != 0 {
        let index = set.trailing_zeros();
        writer.append_bytes(&[(index - next) as u8])?;
        next = index + 1;
        set &= set - 1;
    }
    Ok(())
}

fn read_set(reader: &mut Reader<'_>, universe: usize) -> Result<u128, WireError> {
    if universe == 0 {
        return Ok(0);
    }
    let count = usize::from(reader.take::<u8>()?);
    if count > universe {
        return Err(WireError::InvalidCount);
    }
    match form(count, universe) {
        Form::Members => read_gaps(reader, count, universe),
        Form::Absentees => {
            Ok(!read_gaps(reader, universe - count, universe)? & universe_mask(universe))
        }
        Form::Bitmap => {
            let mut bytes = [0; 16];
            bytes[..universe.div_ceil(8)].copy_from_slice(reader.take_bytes(universe.div_ceil(8))?);
            let set = u128::from_le_bytes(bytes);
            if set & !universe_mask(universe) != 0 {
                return Err(WireError::NonCanonical);
            }
            if set.count_ones() as usize != count {
                return Err(WireError::Malformed);
            }
            Ok(set)
        }
    }
}

fn read_gaps(reader: &mut Reader<'_>, count: usize, universe: usize) -> Result<u128, WireError> {
    let gaps = reader.take_bytes(count)?;
    let (mut set, mut next) = (0_u128, 0_usize);
    for &gap in gaps {
        let index = next + usize::from(gap);
        if index >= universe {
            return Err(WireError::Malformed);
        }
        set |= 1 << index;
        next = index + 1;
    }
    Ok(set)
}

#[cfg(test)]
#[path = "delta_tests.rs"]
mod tests;
