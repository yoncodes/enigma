use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TargetRule {
    Logic,
    Fixed(i64),
    Emitter,
    EventSource,
    Source,
    AllActiveEntities,
    AlliedSide,
    Allies,
    AlliesPreservingSelection,
    AssistBoss,
    BossAllies,
    MainAllies,
    OtherAllies,
    BoundAlly,
    RandomAllyByRng,
    LowestHpPercentageAlly { include_source: bool },
    HighestAttackAlly,
    LowestExPointAlly,
    HighestExPointAlly,
    AllyPosition(i32),
    LivingAllyOrdinal(i32),
    AdjacentAllies,
    AdjacentAlly(i32),
    RelativeAllies { before: bool, include_source: bool },
    AlliesWithBattleTag,
    AlliesWithMonsterLabel(i32),
    AlliesWithCareer(i32),
    AttackTargets,
    Runtime,
    SynchronizationTarget,
    SingleOrRandomEnemy,
    RandomEnemyByRng,
    EnemiesIncludingSpecial,
    PriorityBossEnemy,
    LowestHpPercentageEnemy,
    HighestAttackEnemy,
    HighestHpEnemy(usize),
    EnemyMoxie { highest: bool },
    EnemyMostLayers,
    SecondaryEnemies,
    EnemyMostShell,
    EnemyMostQueuedAttacks,
    EnemyPosition(i32),
    LeftmostEnemy,
    BurnPriorityEnemy,
    RandomEnemy,
    EnemyWithSourceModelLabel,
    PriorityEnemyWithBuffType,
    Enemies,
    EnemyWithBuffAct,
    EnemiesWithMonsterLabel(i32),
    AlliesWithBuff,
    AlliesWithStatus,
    AlliesWithoutStatus,
    SelectedTarget,
    PriorityEnemyWithMonsterLabel(i32),
}

pub(crate) fn is_random_enemy_by_rng(target_code: i32) -> bool {
    matches!(target_rule(target_code), Some(TargetRule::RandomEnemyByRng))
}

pub(crate) fn is_random_ally_by_rng(target_code: i32) -> bool {
    matches!(target_rule(target_code), Some(TargetRule::RandomAllyByRng))
}

pub(crate) fn is_burn_priority_enemy(target_code: i32) -> bool {
    matches!(
        target_rule(target_code),
        Some(TargetRule::BurnPriorityEnemy)
    )
}

pub(crate) fn is_fixed_ally(code: i32) -> bool {
    matches!(
        target_rule(code),
        Some(TargetRule::Source | TargetRule::AllyPosition(_) | TargetRule::LivingAllyOrdinal(_))
    )
}

pub(crate) fn prefers_random_ai_target(code: i32) -> bool {
    target_rule(code).is_some_and(|rule| match rule {
        TargetRule::SelectedTarget
        | TargetRule::SingleOrRandomEnemy
        | TargetRule::RandomEnemyByRng
        | TargetRule::RandomEnemy
        | TargetRule::EnemiesIncludingSpecial
        | TargetRule::Enemies
        | TargetRule::EnemiesWithMonsterLabel(_)
        | TargetRule::SecondaryEnemies
        | TargetRule::Allies
        | TargetRule::AlliesPreservingSelection
        | TargetRule::MainAllies
        | TargetRule::BossAllies
        | TargetRule::OtherAllies
        | TargetRule::RandomAllyByRng
        | TargetRule::AlliesWithBattleTag
        | TargetRule::AlliesWithMonsterLabel(_)
        | TargetRule::AlliesWithCareer(_)
        | TargetRule::AlliesWithBuff
        | TargetRule::AlliesWithStatus
        | TargetRule::AlliesWithoutStatus
        | TargetRule::AllActiveEntities
        | TargetRule::AdjacentAllies
        | TargetRule::RelativeAllies { .. }
        | TargetRule::EnemyWithSourceModelLabel
        | TargetRule::EnemyWithBuffAct => true,
        TargetRule::Logic
        | TargetRule::Fixed(_)
        | TargetRule::Emitter
        | TargetRule::EventSource
        | TargetRule::Source
        | TargetRule::AlliedSide
        | TargetRule::AssistBoss
        | TargetRule::BoundAlly
        | TargetRule::LowestHpPercentageAlly { .. }
        | TargetRule::HighestAttackAlly
        | TargetRule::LowestExPointAlly
        | TargetRule::HighestExPointAlly
        | TargetRule::AllyPosition(_)
        | TargetRule::LivingAllyOrdinal(_)
        | TargetRule::AdjacentAlly(_)
        | TargetRule::AttackTargets
        | TargetRule::Runtime
        | TargetRule::SynchronizationTarget
        | TargetRule::PriorityBossEnemy
        | TargetRule::LowestHpPercentageEnemy
        | TargetRule::HighestAttackEnemy
        | TargetRule::HighestHpEnemy(_)
        | TargetRule::EnemyMoxie { .. }
        | TargetRule::EnemyMostLayers
        | TargetRule::EnemyMostShell
        | TargetRule::EnemyMostQueuedAttacks
        | TargetRule::EnemyPosition(_)
        | TargetRule::LeftmostEnemy
        | TargetRule::BurnPriorityEnemy
        | TargetRule::PriorityEnemyWithBuffType
        | TargetRule::PriorityEnemyWithMonsterLabel(_) => false,
    })
}

pub(crate) fn uses_ally_aim_roll(request: &TargetRequest) -> bool {
    request.raw.is_empty()
        && target_rule(request.code) == Some(TargetRule::AlliesPreservingSelection)
}

pub(crate) fn uses_rng(target_code: i32) -> bool {
    matches!(
        target_rule(target_code),
        Some(
            TargetRule::SingleOrRandomEnemy
                | TargetRule::RandomEnemyByRng
                | TargetRule::RandomAllyByRng
                | TargetRule::RandomEnemy
                | TargetRule::BurnPriorityEnemy
        )
    )
}

pub fn is_mapped_target_code(code: i32) -> bool {
    target_rule(code).is_some()
}

pub(crate) fn uses_active_attack_targets(code: i32) -> bool {
    target_rule(code) == Some(TargetRule::AttackTargets)
}

pub(crate) fn targets_event_source(code: i32) -> bool {
    target_rule(code) == Some(TargetRule::EventSource)
}

pub fn is_supported_target(request: &TargetRequest) -> bool {
    target_rule(request.code).is_some_and(|rule| match rule {
        TargetRule::AlliesWithBuff
        | TargetRule::PriorityEnemyWithBuffType
        | TargetRule::EnemyMostLayers => {
            matches!(request.raw.as_slice(), [buff] if *buff > 0)
        }
        TargetRule::HighestExPointAlly => request.raw.is_empty(),
        TargetRule::LowestExPointAlly => super::lowest_moxie::supports(&request.raw),
        _ => true,
    })
}

pub(crate) fn compile_logic_target(mut request: TargetRequest) -> Option<TargetRequest> {
    match target_rule(request.code)? {
        TargetRule::HighestExPointAlly => {
            return highest_moxie::supports(&request.raw).then_some(request);
        }
        TargetRule::AlliesPreservingSelection => {
            return uses_ally_aim_roll(&request).then_some(request);
        }
        TargetRule::PriorityEnemyWithBuffType | TargetRule::EnemyMostLayers => {}
        _ => request.raw.clear(),
    }
    is_supported_target(&request).then_some(request)
}

pub fn targets_enemy(code: i32) -> Option<bool> {
    match target_rule(code)? {
        TargetRule::Source
        | TargetRule::AlliedSide
        | TargetRule::Allies
        | TargetRule::AlliesPreservingSelection
        | TargetRule::AssistBoss
        | TargetRule::BossAllies
        | TargetRule::MainAllies
        | TargetRule::OtherAllies
        | TargetRule::BoundAlly
        | TargetRule::RandomAllyByRng
        | TargetRule::LowestHpPercentageAlly { .. }
        | TargetRule::HighestAttackAlly
        | TargetRule::LowestExPointAlly
        | TargetRule::HighestExPointAlly
        | TargetRule::AllyPosition(_)
        | TargetRule::LivingAllyOrdinal(_)
        | TargetRule::AdjacentAllies
        | TargetRule::AdjacentAlly(_)
        | TargetRule::RelativeAllies { .. }
        | TargetRule::AlliesWithBattleTag
        | TargetRule::AlliesWithMonsterLabel(_)
        | TargetRule::AlliesWithCareer(_)
        | TargetRule::AlliesWithBuff
        | TargetRule::AlliesWithStatus
        | TargetRule::AlliesWithoutStatus => Some(false),
        TargetRule::SingleOrRandomEnemy
        | TargetRule::RandomEnemyByRng
        | TargetRule::EnemiesIncludingSpecial
        | TargetRule::PriorityBossEnemy
        | TargetRule::LowestHpPercentageEnemy
        | TargetRule::HighestAttackEnemy
        | TargetRule::HighestHpEnemy(_)
        | TargetRule::EnemyMoxie { .. }
        | TargetRule::EnemyMostLayers
        | TargetRule::SecondaryEnemies
        | TargetRule::EnemyMostShell
        | TargetRule::EnemyMostQueuedAttacks
        | TargetRule::EnemyPosition(_)
        | TargetRule::LeftmostEnemy
        | TargetRule::BurnPriorityEnemy
        | TargetRule::RandomEnemy
        | TargetRule::EnemyWithSourceModelLabel
        | TargetRule::PriorityEnemyWithBuffType
        | TargetRule::Enemies
        | TargetRule::EnemyWithBuffAct
        | TargetRule::PriorityEnemyWithMonsterLabel(_)
        | TargetRule::EnemiesWithMonsterLabel(_) => Some(true),
        TargetRule::Logic
        | TargetRule::Fixed(_)
        | TargetRule::Emitter
        | TargetRule::EventSource
        | TargetRule::AllActiveEntities
        | TargetRule::AttackTargets
        | TargetRule::Runtime
        | TargetRule::SelectedTarget
        | TargetRule::SynchronizationTarget => None,
    }
}

pub fn uses_explicit_target(code: i32) -> bool {
    matches!(
        target_rule(code),
        Some(
            TargetRule::Logic
                | TargetRule::SingleOrRandomEnemy
                | TargetRule::SelectedTarget
                | TargetRule::Runtime
        )
    )
}

pub(super) fn target_rule(code: i32) -> Option<TargetRule> {
    use super::super::request::{ACTION_TARGET_CODE, SELECTED_TARGET_CODE};

    Some(match code {
        0 => TargetRule::Logic,
        6 => TargetRule::Emitter,
        8 => TargetRule::Fixed(crate::engine::fight::rules::ATTACKER_SIDE_UID),
        super::super::request::SOURCE_TARGET_CODE => TargetRule::Source,
        super::super::request::ALLIED_SIDE_TARGET_CODE => TargetRule::AlliedSide,
        5 | 104 | 105 => TargetRule::Allies,
        130 => TargetRule::AlliesPreservingSelection,
        1005 => TargetRule::BossAllies,
        super::super::request::MAIN_ALLIES_TARGET_CODE => TargetRule::MainAllies,
        102 => TargetRule::OtherAllies,
        309 => TargetRule::BoundAlly,
        310 => TargetRule::AlliesWithBuff,
        106 | 131 => TargetRule::RandomAllyByRng,
        107 => TargetRule::LowestHpPercentageAlly {
            include_source: false,
        },
        109 => TargetRule::LowestHpPercentageAlly {
            include_source: true,
        },
        108 => TargetRule::HighestAttackAlly,
        111 => TargetRule::LowestExPointAlly,
        112 => TargetRule::HighestExPointAlly,
        113..=116 => TargetRule::AllyPosition(code - 112),
        117 => TargetRule::AdjacentAllies,
        118 => TargetRule::AdjacentAlly(1),
        119 | 128 => TargetRule::AdjacentAlly(-1),
        129 => TargetRule::AdjacentAlly(1),
        120 => TargetRule::RelativeAllies {
            before: true,
            include_source: true,
        },
        121 => TargetRule::RelativeAllies {
            before: true,
            include_source: false,
        },
        122 => TargetRule::RelativeAllies {
            before: false,
            include_source: true,
        },
        123 => TargetRule::RelativeAllies {
            before: false,
            include_source: false,
        },
        124 => TargetRule::LivingAllyOrdinal(1),
        125 => TargetRule::LivingAllyOrdinal(2),
        126 => TargetRule::LivingAllyOrdinal(3),
        127 => TargetRule::LivingAllyOrdinal(4),
        132 => TargetRule::AlliesWithBattleTag,
        1001 => TargetRule::AlliesWithMonsterLabel(1),
        1002 => TargetRule::AlliesWithMonsterLabel(2),
        1003 => TargetRule::AlliesWithMonsterLabel(3),
        1004 => TargetRule::AlliesWithMonsterLabel(4),
        1006 => TargetRule::AlliesWithMonsterLabel(6),
        1007 => TargetRule::AlliesWithMonsterLabel(7),
        1008 => TargetRule::AlliesWithMonsterLabel(8),
        1009 => TargetRule::AlliesWithMonsterLabel(9),
        1010 => TargetRule::AlliesWithMonsterLabel(10),
        1011 => TargetRule::AlliesWithMonsterLabel(11),
        1012 => TargetRule::AlliesWithMonsterLabel(12),
        1013 => TargetRule::AlliesWithMonsterLabel(13),
        1014 => TargetRule::AlliesWithMonsterLabel(14),
        1015 => TargetRule::AlliesWithMonsterLabel(15),
        1016 => TargetRule::AlliesWithMonsterLabel(16),
        1017 => TargetRule::AlliesWithMonsterLabel(17),
        1018 => TargetRule::AlliesWithMonsterLabel(18),
        1019 => TargetRule::AlliesWithMonsterLabel(19),
        1020 => TargetRule::AlliesWithMonsterLabel(20),
        1021 => TargetRule::AlliesWithMonsterLabel(21),
        1022 => TargetRule::AlliesWithMonsterLabel(22),
        1023 => TargetRule::AlliesWithMonsterLabel(23),
        1024 => TargetRule::AlliesWithMonsterLabel(24),
        1025 => TargetRule::AlliesWithMonsterLabel(25),
        1026 => TargetRule::AlliesWithMonsterLabel(26),
        1027 => TargetRule::AlliesWithMonsterLabel(27),
        1028 => TargetRule::AlliesWithMonsterLabel(28),
        1029 => TargetRule::AlliesWithMonsterLabel(29),
        1030 => TargetRule::AlliesWithMonsterLabel(30),
        1031 => TargetRule::AlliesWithMonsterLabel(31),
        1034 => TargetRule::AlliesWithMonsterLabel(34),
        1035 => TargetRule::AlliesWithMonsterLabel(35),
        1036 => TargetRule::AlliesWithMonsterLabel(36),
        1037 => TargetRule::AlliesWithMonsterLabel(37),
        1038 => TargetRule::AlliesWithMonsterLabel(38),
        1039 => TargetRule::AlliesWithMonsterLabel(39),
        1041 => TargetRule::AlliesWithMonsterLabel(41),
        1042 => TargetRule::AlliesWithMonsterLabel(42),
        1043 => TargetRule::AlliesWithMonsterLabel(43),
        1044 => TargetRule::AlliesWithMonsterLabel(44),
        1045 => TargetRule::AlliesWithMonsterLabel(45),
        1051 => TargetRule::AlliesWithMonsterLabel(51),
        1052 => TargetRule::AlliesWithMonsterLabel(52),
        1053 => TargetRule::AlliesWithMonsterLabel(53),
        3101..=3106 => TargetRule::AlliesWithCareer(code - 3100),
        SELECTED_TARGET_CODE => TargetRule::SelectedTarget,
        203 => TargetRule::EventSource,
        204 => TargetRule::AttackTargets,
        205 | ACTION_TARGET_CODE | 303 => TargetRule::Runtime,
        7 => TargetRule::SynchronizationTarget,
        201 => TargetRule::SingleOrRandomEnemy,
        206 => TargetRule::RandomEnemyByRng,
        super::super::request::ALL_ENEMIES_TARGET_CODE => TargetRule::EnemiesIncludingSpecial,
        221 => TargetRule::PriorityBossEnemy,
        210 => TargetRule::LowestHpPercentageEnemy,
        207 => TargetRule::HighestAttackEnemy,
        208 => TargetRule::HighestHpEnemy(1),
        211 | 212 => TargetRule::EnemyMoxie {
            highest: code == 211,
        },
        213 => TargetRule::HighestHpEnemy(2),
        311 => TargetRule::EnemyMostLayers,
        216 | 252 => TargetRule::SecondaryEnemies,
        217 => TargetRule::LeftmostEnemy,
        235 => TargetRule::EnemyMostShell,
        244 => TargetRule::EnemyMostQueuedAttacks,
        222..=225 => TargetRule::EnemyPosition(code - 221),
        231 => TargetRule::BurnPriorityEnemy,
        232 => TargetRule::EnemyPosition(7),
        226..=229 => TargetRule::EnemyPosition(code - 225),
        230 => TargetRule::PriorityEnemyWithMonsterLabel(3097),
        234 => TargetRule::AssistBoss,
        236 => TargetRule::RandomEnemy,
        245 => TargetRule::EnemyWithSourceModelLabel,
        247 => TargetRule::PriorityEnemyWithBuffType,
        249 => TargetRule::AlliesWithStatus,
        250 => TargetRule::AlliesWithoutStatus,
        301 => TargetRule::AllActiveEntities,
        302 => TargetRule::Enemies,
        307 => TargetRule::EnemyWithBuffAct,
        2001 => TargetRule::EnemiesWithMonsterLabel(1),
        4101 => TargetRule::EnemiesWithMonsterLabel(101),
        4102 => TargetRule::EnemiesWithMonsterLabel(102),
        4103 => TargetRule::EnemiesWithMonsterLabel(103),
        _ => return None,
    })
}
