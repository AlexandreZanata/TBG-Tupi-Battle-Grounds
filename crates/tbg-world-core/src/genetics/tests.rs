//! Small, representative checks of the genetic core's documented contract (ADR-0035).

use super::*;

fn seed(n: u64) -> BirthSeed {
    wildlife_seed(&wildlife_key(42, 2), 7, n, 1)
}

fn profile() -> GeneticsProfile {
    let range = |min, max| GeneRange {
        min_multiplier_bps: min,
        max_multiplier_bps: max,
    };
    GeneticsProfile {
        vitality: range(8_500, 11_500),
        strength: range(9_000, 11_000),
        resistance: range(8_500, 11_500),
        agility: range(9_500, 10_500),
    }
}

fn curve(cap: Option<u32>) -> GrowthCurve {
    GrowthCurve {
        base_bps_per_level: PerStat {
            hp: 600,
            damage: 400,
            defense: 300,
            speed: 50,
        },
        gene_growth: GeneRange {
            min_multiplier_bps: 5_000,
            max_multiplier_bps: 15_000,
        },
        rarity_bonus_bps_per_level: [0, 25, 50, 100, 150],
        min_multiplier_bps: 5_000,
        max_multiplier_bps: cap,
        speed_max_multiplier_bps: 11_000,
    }
}

const BASE: BaseStats = BaseStats {
    max_hp: 60,
    damage: 8,
    defense: 4,
    step_cm: 9,
    run_step_cm: 18,
};

#[test]
fn a_sample_of_births_stays_in_bounds_and_varies() {
    let levels = LevelDistribution::Uniform {
        minimum: 2,
        maximum: 6,
    };
    let rarity = RarityThresholds {
        uncommon_bps: 6_500,
        rare_bps: 8_000,
        legendary_bps: 9_000,
        mythic_bps: 9_700,
    };
    let (curve, profile) = (curve(Some(40_000)), profile());
    let mut seen_levels = [false; 7];
    let mut distinct = std::collections::BTreeSet::new();
    let mut gene_sum = 0u64;
    for n in 0..2_000 {
        let individual = roll_individual(&seed(n), &levels);
        assert!((2..=6).contains(&individual.level));
        assert!(individual.genetics.is_valid());
        seen_levels[usize::from(individual.level)] = true;
        distinct.insert(individual.genetics);
        gene_sum += u64::from(individual.genetics.vitality);
        let quality = individual.genetics.quality_bps();
        let growth = Growth {
            level: individual.level,
            reference: 2,
            genetics: individual.genetics,
            rarity: rarity.classify(quality),
            profile: &profile,
            curve: &curve,
        };
        let stats = effective_stats(BASE, &growth);
        assert!((1..=u16::try_from(MAX_HP).unwrap()).contains(&stats.max_hp));
        assert!(stats.damage >= 1 && u32::from(stats.defense) <= MAX_DEFENSE);
        // Speed varies conservatively: at most +5% gene and +10% level here.
        assert!((8..=11).contains(&stats.step_cm), "{stats:?}");
    }
    assert!(seen_levels[2..=6].iter().all(|seen| *seen));
    assert!(distinct.len() > 1_900, "two animals of one species differ");
    // Uniform 0..=100 has mean 50; 2,000 draws land well inside ±4.
    let mean = gene_sum / 2_000;
    assert!((46..=54).contains(&mean), "mean {mean}");
}

#[test]
fn the_same_birth_always_yields_the_same_individual() {
    let levels = LevelDistribution::Weighted {
        levels: vec![(3, 1), (4, 3)],
    };
    assert_eq!(
        roll_individual(&seed(9), &levels),
        roll_individual(&seed(9), &levels)
    );
    assert_ne!(roll_genetics(&seed(9)), roll_genetics(&seed(10)));
}

#[test]
fn levels_grow_without_a_cap_and_each_costs_more() {
    let ladder = LevelLadder {
        base_experience: 60,
        growth_bps_per_level: 2_500,
    };
    assert!(ladder.to_next(2) > ladder.to_next(1));
    assert!(ladder.to_next(50) > ladder.to_next(49));
    assert_eq!(ladder.level_for(0), (1, 0));
    assert_eq!(ladder.level_for(59).0, 1);
    assert_eq!(ladder.level_for(60).0, 2);
    let (deep, _) = ladder.level_for(u32::MAX);
    assert!(
        deep > 1_000,
        "no level ceiling below the experience range: {deep}"
    );
}

#[test]
fn genes_and_rarity_raise_per_level_growth_but_stats_keep_their_limits() {
    let profile = profile();
    let curve = curve(None);
    let at = |genetics, rarity, level| {
        effective_stats(
            BASE,
            &Growth {
                level,
                reference: 1,
                genetics,
                rarity,
                profile: &profile,
                curve: &curve,
            },
        )
    };
    let weak = CreatureGenetics::new(10, 10, 10, 10).unwrap();
    let strong = CreatureGenetics::new(95, 95, 95, 95).unwrap();
    // Level 1: only the static gene multiplier differs.
    assert!(at(strong, Rarity::Legendary, 1).max_hp > at(weak, Rarity::Common, 1).max_hp);
    // Each level adds more to the strong, rarer animal.
    let gain = |g, r| at(g, r, 30).max_hp - at(g, r, 1).max_hp;
    assert!(gain(strong, Rarity::Legendary) > gain(weak, Rarity::Common));
    let deep = at(strong, Rarity::Mythic, 60_000);
    assert_eq!(u32::from(deep.max_hp), MAX_HP);
    assert_eq!(u32::from(deep.defense), MAX_DEFENSE);
    assert!(deep.step_cm <= 10, "speed keeps its own ceiling: {deep:?}");
}

#[test]
fn rewards_follow_the_level_and_armor_never_reaches_zero() {
    let rewards = RewardScaling {
        experience_bps_per_level: 800,
        experience_max_multiplier_bps: 30_000,
        drop_chance_bps_per_level: 1_000,
        drop_chance_max_multiplier_bps: 16_000,
        drop_chance_ceiling_percent: 90,
    };
    assert_eq!(rewards.experience(40, 2, 2), 40);
    assert_eq!(rewards.experience(40, 6, 2), 53);
    let at_ref = rewards.drop_multiplier_bps(2, 2);
    let high = rewards.drop_multiplier_bps(6, 2);
    assert_eq!(drop_chance_percent(25, at_ref, 90), 25);
    assert_eq!(drop_chance_percent(25, high, 90), 35);
    assert_eq!(drop_chance_percent(80, high, 90), 90);
    assert_eq!(drop_chance_percent(0, high, 90), 0);
    assert_eq!(mitigate(10, 0), 10);
    assert_eq!(mitigate(10, 100), 5);
    assert_eq!(mitigate(1, 300), 1);
}
