use crate::engine::event::kind::EventKind;
use crate::engine::skill::{
    action::SkillPhase,
    behavior::registry::{ConditionRouteOverride, arguments},
    rule::{DefinitionKey, SetupStage, route::ConditionTrigger},
};

behavior_definitions! {
    MECHANICS;
    [60295] "UnnamedStrengthen" => crate::engine::skill::behavior::sovereign_enhancement::Handler, SovereignEnhancement, SourceOpening, destination;
    [50019 as ADD_MAGIC_CIRCLE_KEY] "AddMagicCircle" => crate::engine::skill::behavior::magic_circle::Handler, AddMagicCircle, Immediate, destination;
    [50021] "RemoveMagicCircleById" => crate::engine::skill::behavior::magic_circle::Handler, RemoveMagicCircleById, Immediate, destination;
    [60076] "MagicCircleAttr" => crate::engine::skill::behavior::magic_circle::Handler, MagicCircleAttr, Immediate, destination;
    [60270] "UpdateWangQiMagicCircle" => crate::engine::skill::behavior::magic_circle::Handler, UpdateWangQiMagicCircle, Immediate, destination;
    [60195] "ElectricTransform" => crate::engine::skill::behavior::electric::Handler, ElectricTransform, Immediate, destination, crate::engine::skill::behavior::electric::supports;
    [100000] "EzioProps" => crate::engine::skill::behavior::synchronization::Handler, EzioProps, Immediate, owner_destination, @route(ConditionRouteOverride::Setup { key: DefinitionKey::new(0, "None"), stage: SetupStage::Unconditional, priority: 0 }), crate::engine::skill::behavior::synchronization::supports_props;
    [100001 as EZIO_BIG_SKILL_TYPE1_KEY] "EzioBigSkillTyp1" => crate::engine::skill::behavior::synchronization::Handler, EzioBigSkillType1, AfterHit, destination, crate::engine::skill::behavior::synchronization::supports_big_skill_rate;
    [100002 as EZIO_BIG_SKILL_TYPE2_KEY] "EzioBigSkillTyp2" => crate::engine::skill::behavior::synchronization::Handler, EzioBigSkillType2, AfterHit, destination, crate::engine::skill::behavior::synchronization::supports_big_skill_rate;
    [100003 as EZIO_BIG_SKILL_END_KEY] "EzioBigSkillEnd" => crate::engine::skill::behavior::synchronization::Handler, EzioBigSkillEnd, AfterHit, destination, crate::engine::skill::behavior::synchronization::supports_big_skill_end;
    [100022] "EzioBigSkillCheckTimes" => crate::engine::skill::behavior::synchronization::Handler, EzioBigSkillCheckTimes, HitPassives, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(214, "None"), event: EventKind::SkillAction, phase: Some(SkillPhase::HitPassives) }), arguments::none;
    [100008] "EzioOrigin" => crate::engine::damage::handler::ezio::Handler, EzioOrigin, Immediate, destination, crate::engine::damage::handler::ezio::supports;
    [100012] "EzioBigSkillWeapon2" => crate::engine::skill::behavior::ultimate_kind::Handler, UltimateExtraAction, Immediate, destination;
    [100013] "EzioBigSkillWeapon3" => crate::engine::skill::behavior::ultimate_kind::Handler, UltimateWeapon3, Immediate, destination;
    [40009] "AddSummoned" => crate::engine::skill::behavior::summon::Handler, AddSummoned, Immediate, destination, crate::engine::skill::behavior::summon::supports_add_summoned;
    [40010] "ChangeSummonedLevel" => crate::engine::skill::behavior::summon::Handler, ChangeSummonedLevel, Immediate, destination, crate::engine::skill::behavior::summon::supports_change_summoned_level;
    [40011] "AddSummonedLevel" => crate::engine::skill::behavior::summon::Handler, AddSummonedLevel, Immediate, destination, crate::engine::skill::behavior::summon::supports_add_summoned_level;
    [40012] "RemoveSummoned" => crate::engine::skill::behavior::summon::Handler, RemoveSummoned, Immediate, destination, crate::engine::skill::behavior::summon::supports_remove_summoned;
    [60008 as SUMMON_KEY] "Summon" => crate::engine::skill::behavior::summon::Handler, Summon, Immediate, destination, @route(ConditionRouteOverride::Triggers(&[
        ConditionTrigger { key: DefinitionKey::new(57201, "NoBuffId"), event: EventKind::SkillAction, phase: Some(SkillPhase::SourceOpening) },
        ConditionTrigger { key: DefinitionKey::new(19201, "HasBuffId"), event: EventKind::SkillAction, phase: Some(SkillPhase::SourceOpening) },
    ])), crate::engine::skill::behavior::summon::supports_combatant;
    [60056] "SummonSp2" => crate::engine::skill::behavior::summon::Handler, SummonSp2, AfterDamage, destination, crate::engine::skill::behavior::summon::supports_special;
    [60061] "MoveFront" => crate::engine::skill::behavior::position::Handler, MoveFront, AfterDamage, destination;
    [60062] "MoveBack" => crate::engine::skill::behavior::position::MoveBackHandler, MoveBack, AfterDamage, destination;
    [60346] "AddClue" => crate::engine::skill::behavior::clue::Handler, AddClue, Immediate, destination;
    [60347] "ClueToPower" => crate::engine::skill::behavior::clue::Handler, ClueToPower, Immediate, destination;
    [60348] "AddClueExPoint" => crate::engine::skill::behavior::clue::Handler, AddClueExPoint, Immediate, destination;
    [60349] "DelClueExPoint" => crate::engine::skill::behavior::clue::Handler, DelClueExPoint, Immediate, destination;
    [60178] "ClearMonsterSub" => crate::engine::skill::behavior::clear_reserves::Handler, ClearMonsterSub, Immediate, destination;
    [40006] "MonsterChange" => crate::engine::skill::behavior::monster_change::Handler, MonsterChange, Immediate, destination, @flags[AllowsTrailingEmptyArgument], crate::engine::skill::behavior::monster_change::supports;
    [40008] "MonsterChangeClearSelfCard" => crate::engine::skill::behavior::monster_change::Handler, MonsterChangeClearSelfCard, Immediate, destination, crate::engine::skill::behavior::monster_change::supports_clear_self_card;
    [40020] "ImmediatelyMonster" => crate::engine::skill::behavior::general::ImmediatelyMonsterHandler, ImmediatelyMonster, Immediate, once_destination, arguments::none;
    [100005] "Assassinate" => crate::engine::skill::behavior::general::AssassinateHandler, Assassinate, Immediate, destination, arguments::none;
    [60037] "NotifyUpgradeHero" => crate::engine::skill::behavior::general::Handler, NotifyUpgradeHero, Immediate, destination, crate::engine::skill::behavior::general::supports_notify_upgrade;
    [60092] "NotifyHeroContract" => crate::engine::skill::behavior::contract::Handler, NotifyHeroContract, Immediate, destination;
    [60093] "ContractEndClearBuff" => crate::engine::skill::behavior::contract::EndHandler, ContractEndClearBuff, Immediate, destination;
    [60198] "ClientEffect" => crate::engine::skill::behavior::client_effect::Handler, ClientEffect, Immediate, destination, arguments::at_least_one;
    [60304] "UnnamedClientEffect" => crate::engine::skill::behavior::strengthen::Handler, UnnamedClientEffect, Immediate, destination;
    [60249] "AddMaxRound" => crate::engine::skill::behavior::general::AddMaxRoundHandler, AddMaxRound, Immediate, destination;
    [60016] "AddIndicator" => crate::engine::skill::behavior::general::AddIndicatorHandler, AddIndicator, Immediate, destination;
    [60017] "DelIndicator" => crate::engine::skill::behavior::general::DelIndicatorHandler, DelIndicator, Immediate, destination;
    [60268] "ChangeScene" => crate::engine::skill::behavior::scene::Handler, ChangeScene, Immediate, destination;
    [60331] "ClearHedoneCounter" => crate::engine::skill::behavior::hedone::ClearHandler, ClearHedoneCounter, Immediate, destination;
    [60332] "HedoneHurt" => crate::engine::skill::behavior::hedone::Handler, HedoneHurt, AfterDamage, destination;
    [60333] "HedoneAddCard" => crate::engine::skill::behavior::hedone_card::Handler, HedoneAddCard, Immediate, destination;
    [60334 as HEDONE_ADD_DEVICE_POWER_KEY] "HedoneAddDevicePower" => crate::engine::skill::behavior::hedone_device_power::Handler, HedoneAddDevicePower, Immediate, destination;
    [60133] "ShellAssign" => crate::engine::skill::behavior::shell::Handler, ShellAssign, AfterDamage, destination, crate::engine::skill::behavior::shell::supports_assign;
    [60134] "ShellRecycle" => crate::engine::skill::behavior::shell::Handler, ShellRecycle, AfterDamage, destination, crate::engine::skill::behavior::shell::supports_recycle;
    [60135] "ShellUseSkill" => crate::engine::skill::behavior::shell::Handler, ShellUseSkill, Immediate, destination, crate::engine::skill::behavior::shell::supports_use_skill;
    [60122 as ASSIST_BOSS_CHANGE_SELF_KEY] "AssistBossChangeSelf" => crate::engine::skill::behavior::assist_boss_change::Handler, AssistBossChangeSelf, Immediate, destination;
    [60123] "AddAssistBossActiveSkill" => crate::engine::skill::behavior::assist_boss_skill::Handler, AddAssistBossActiveSkill, Immediate, destination;
}
