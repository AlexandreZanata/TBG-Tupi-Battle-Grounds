//! Produce immutable integer payout rights with deterministic largest remainders.

use tbg_world_core::{BossSnapshot, CharacterId};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Allocation {
    pub character: CharacterId,
    pub amount: u64,
    pub rank: u16,
}

pub(super) fn eligible_damage(snapshot: &BossSnapshot) -> u32 {
    snapshot
        .contributions
        .values()
        .filter(|row| snapshot.eligible(row))
        .map(|row| row.damage)
        .sum()
}

pub(super) fn allocate(snapshot: &BossSnapshot, pool: u64) -> Vec<Allocation> {
    let entries: Vec<_> = snapshot
        .contributions
        .values()
        .filter(|row| snapshot.eligible(row))
        .map(|row| (row.character, row.damage))
        .collect();
    distribute(entries, pool)
}

fn distribute(mut entries: Vec<(CharacterId, u32)>, pool: u64) -> Vec<Allocation> {
    let total = entries
        .iter()
        .map(|(_, damage)| u128::from(*damage))
        .sum::<u128>();
    if total == 0 {
        return Vec::new();
    }
    entries.sort_unstable_by_key(|&(character, damage)| (std::cmp::Reverse(damage), character));
    let mut provisional: Vec<_> = entries
        .into_iter()
        .enumerate()
        .map(|(rank, (character, damage))| {
            let weighted = u128::from(pool) * u128::from(damage);
            (
                weighted % total,
                Allocation {
                    character,
                    amount: (weighted / total) as u64,
                    rank: rank as u16 + 1,
                },
            )
        })
        .collect();
    let remainder = pool - provisional.iter().map(|(_, row)| row.amount).sum::<u64>();
    provisional.sort_unstable_by_key(|(weight, row)| (std::cmp::Reverse(*weight), row.character));
    for (_, row) in provisional.iter_mut().take(remainder as usize) {
        row.amount += 1;
    }
    provisional.into_iter().map(|(_, row)| row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // C016: distributing the full budget is deterministic and independent of arrival order.
    #[test]
    fn distributes_largest_remainders_with_a_stable_tie_break() {
        let character = |id| CharacterId::new(id).unwrap();
        let mut rows = distribute(
            vec![(character(3), 1), (character(2), 1), (character(1), 1)],
            11,
        );
        rows.sort_unstable_by_key(|row| row.character);
        assert_eq!(
            rows.iter().map(|row| row.amount).collect::<Vec<_>>(),
            vec![4, 4, 3]
        );
        assert_eq!(
            rows.iter().map(|row| row.rank).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn maximum_pool_stays_bounded_with_wide_intermediates() {
        let mut rows = distribute(
            vec![
                (CharacterId::FIRST, u32::MAX - 1),
                (CharacterId::new(2).unwrap(), 1),
            ],
            u64::MAX,
        );
        rows.sort_unstable_by_key(|row| row.rank);
        assert_eq!(rows[0].amount + rows[1].amount, u64::MAX);
        assert_eq!(rows[1].amount, u64::MAX / u64::from(u32::MAX));
    }
}
