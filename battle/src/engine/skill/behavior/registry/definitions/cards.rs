use crate::engine::event::kind::EventKind;
use crate::engine::skill::{
    behavior::registry::{ConditionRouteOverride, arguments},
    rule::DefinitionKey,
};

behavior_definitions! {
    CARDS;
    [100035] "ProcessStoreClearTempCard" => crate::engine::skill::behavior::card::Handler, ReleaseStoredPrecasts, Immediate, once_destination, arguments::none;
    [60296] "UnnamedMoveCard" => crate::engine::skill::behavior::sovereign_boost::Handler, InitialSovereignBoost, Immediate, destination;
    [60189] "AddEnergyToCard" => crate::engine::skill::behavior::card::Handler, AddEnergyToCard, Immediate, destination, crate::engine::skill::behavior::card::supports_basic_card_energy;
    [60041] "Enchant" => crate::engine::skill::behavior::card::Handler, EnchantHand, Immediate, once_destination, crate::engine::skill::behavior::card::supports_enchant_hand;
    [60285] "RemoveBuffToEnchant" => crate::engine::skill::behavior::card::Handler, RemoveBuffToEnchant, Immediate, once_destination, crate::engine::skill::behavior::card::supports_remove_buff_to_enchant;
    [50023] "ChangeToTempCards" => crate::engine::skill::behavior::card::Handler, ChangeHandToTemporary, Immediate, once_destination, crate::engine::skill::behavior::card::supports_mark_hand_temporary;
    [60075] "AroundChangeRank" => crate::engine::skill::behavior::card::Handler, AroundChangeRank, Immediate, queue_preparation, crate::engine::skill::behavior::card::supports_around_change_rank;
    [50011] "CardLevelChange" => crate::engine::skill::behavior::card::Handler, CardLevelChange, Immediate, destination, crate::engine::skill::behavior::card::supports_card_level_change;
    [60097] "CardDeckExtract" => crate::engine::skill::behavior::card::Handler, CardDeckExtract, Immediate, once_destination, crate::engine::skill::behavior::card::supports_deck_selection;
    [60130] "CardDeckExtractSkillId" => crate::engine::skill::behavior::card::Handler, CardDeckExtractSkillId, Immediate, once_destination, crate::engine::skill::behavior::card::supports_deck_selection;
    [60098] "CardDeckDelete" => crate::engine::skill::behavior::card::Handler, CardDeckDelete, Immediate, once_destination, crate::engine::skill::behavior::card::supports_deck_selection;
    [60116] "CardDeckTopRankCorrect" => crate::engine::skill::behavior::card::Handler, CardDeckTopRankCorrect, Immediate, destination, crate::engine::skill::behavior::card::supports_deck_top_rank_correct;
    [50034] "ConsumePowerUpgradeSkillCard" => crate::engine::skill::behavior::card::Handler, ConsumePowerUpgradeSkillCard, Immediate, destination, crate::engine::skill::behavior::card::supports_power_card_upgrade;
    [60265] "ConsumePowerUpdateActorCard" => crate::engine::skill::behavior::power_queue_rank::Handler, ConsumePowerUpdateActorCard, Immediate, parent_destination, crate::engine::skill::behavior::power_queue_rank::supports_arguments;
    [60002] "AddUniversalCard" => crate::engine::skill::behavior::card::Handler, AddUniversalCard, Immediate, destination, crate::engine::skill::behavior::card::supports_universal_card;
    [60026] "MasterAddPower" => crate::engine::skill::behavior::tuning_power::Handler, MasterAddPower, Immediate, destination;
    [100032] "MasterAddMaxPower" => crate::engine::skill::behavior::tuning_power_cap::Handler, MasterAddMaxPower, Immediate, destination;
    [60031] "RemoveRightCard" => crate::engine::skill::behavior::tuning_remove::Handler, RemoveRightCard, Immediate, once_destination;
    [60032] "AddSkillCard" => crate::engine::skill::behavior::tuning_precast::Handler, AddSkillCard, Immediate, once_destination;
    [60012] "RedealCardKeepStar2" => crate::engine::skill::behavior::card::Handler, RedealCardKeepStar2, Immediate, destination, crate::engine::skill::behavior::card::supports_redeal;
    [60070] "AddUseSkillCard" => crate::engine::skill::behavior::card::Handler, AddQueuedSkillCard, Immediate, destination, crate::engine::skill::behavior::card::supports_queued_skill_card;
    [50031] "AddSpTempCard" => crate::engine::skill::behavior::card::Handler, AddSpTempCard, Immediate, destination, crate::engine::skill::behavior::card::supports_temporary_skill_card;
    [60300] "AddSpTempCard2" => crate::engine::skill::behavior::card::Handler, AddSpTempCard2, Immediate, destination, crate::engine::skill::behavior::card::supports_temporary_skill_card;
    [100024] "UseCardCopy" => crate::engine::skill::behavior::card_copy::Handler, UseCardCopy, Immediate, destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(1061, "None"), event: EventKind::ActionQueueSubmitted, phase: None }), crate::engine::skill::behavior::card_copy::supports_arguments;
    [100018] "ConsumeBuffCreateTempCardOrder" => crate::engine::skill::behavior::precast::Handler, ConsumeBuffCreatePrecast, Immediate, destination, crate::engine::skill::behavior::precast::supports_arguments;
    [50036] "ConsumePowerDirectUseSkill" => crate::engine::skill::behavior::use_skill::Handler, ConsumePowerDirectUseSkill, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_consume_power_direct_skill;
    [60262] "PerConsumeExPointDirectUseSkill" => crate::engine::skill::behavior::use_skill::Handler, PerConsumeExPointDirectUseSkill, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_per_consume_ex_point_direct_use_skill;
    [60188] "ConsumePowerUseSkill" => crate::engine::skill::behavior::use_skill::Handler, ConsumePowerUseSkill, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_consume_power_skill;
    [60121] "ConsumeBuffUseSkill" => crate::engine::skill::behavior::use_skill::Handler, ConsumeBuffUseSkill, Immediate, once_destination, crate::engine::skill::behavior::use_skill::supports_consume_buff_use_skill;
    [60128] "ConsumeBuffUseSkill2" => crate::engine::skill::behavior::use_skill::Handler, ConsumeBuffUseSkill2, Immediate, once_destination, crate::engine::skill::behavior::use_skill::supports_consume_buff_use_skill2;
    [60311] "ConsumeBuffUseSkill3" => crate::engine::skill::behavior::use_skill::Handler, ConsumeBuffUseSkill3, Immediate, once_destination, crate::engine::skill::behavior::use_skill::supports_consume_buff_use_skill3;
    [60136] "ConsumeDiamondBuffUseSkill" => crate::engine::skill::behavior::use_skill::diamond_bullet::Handler, ConsumeDiamondBuffUseSkill, Immediate, once_destination, crate::engine::skill::behavior::use_skill::diamond_bullet::supports;
    [100007] "EzioReuse" => crate::engine::skill::behavior::use_skill::Handler, ConsumeTargetBuffUseSkill, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_consume_target_buff_use_skill;
    [50018] "RemoveBuffUseSkill" => crate::engine::skill::behavior::use_skill::Handler, RemoveBuffUseSkill, AfterDamage, destination, crate::engine::skill::behavior::use_skill::supports_remove_buff_use_skill;
    [60087] "ReboundBefore" => crate::engine::skill::behavior::use_skill::Handler, ReboundBefore, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_direct_skill_card;
    [50008 as DIRECT_USE_SKILL_KEY] "DirectUseSkill" => crate::engine::skill::behavior::use_skill::Handler, DirectUseSkill, Immediate, destination, @route(ConditionRouteOverride::OwnerFrame(DefinitionKey::new(19307, "HasBuffId"))), @flags[AfterHitCast], arguments::at_least_one;
    [60156] "DirectUseSkillByBuff" => crate::engine::skill::behavior::use_skill::direct_by_buff::Handler, DirectUseSkillByBuff, AfterDamage, destination, crate::engine::skill::behavior::use_skill::direct_by_buff::supports;
    [60053] "DirectUseSkill2" => crate::engine::skill::behavior::use_skill::Handler, DirectUseSkill2, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_direct_use_skill_two;
    [60014] "DirectUseSkillPrev" => crate::engine::skill::behavior::use_skill::Handler, DirectUseSkillPrev, Immediate, destination, arguments::none;
    [50039] "DirectUseSkillCard" => crate::engine::skill::behavior::use_skill::Handler, DirectUseSkillCard, Immediate, plain, crate::engine::skill::behavior::use_skill::supports_direct_skill_card;
    [50012 as DIRECT_USE_SKILL_NO_ACT_KEY] "DirectUseSkillNoAct" => crate::engine::skill::behavior::use_skill::no_action::Handler, DirectUseSkillNoAct, Immediate, once_destination, @route(ConditionRouteOverride::OwnerFrame(DefinitionKey::new(10, "BuffIdAdd"))), crate::engine::skill::behavior::use_skill::supports_direct_no_action_skill;
    [50038] "DirectUseSkillNoAct2" => crate::engine::skill::behavior::use_skill::Handler, DirectUseSkillNoAct2, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_nested_skill;
    [60223] "DirectUseSkillNotExtra" => crate::engine::skill::behavior::use_skill::Handler, DirectUseSkillNotExtra, Immediate, parent_destination, @flags[AfterHitCast], crate::engine::skill::behavior::use_skill::supports_not_extra_skill;
    [60225] "RandomUseSkill" => crate::engine::skill::behavior::use_skill::Handler, RandomUseSkill, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_random_skill;
    [60172] "Drive" => crate::engine::skill::behavior::use_skill::Handler, Drive, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_drive;
    [60175] "DirectUseBigSkill" => crate::engine::skill::behavior::use_skill::delegated_ultimate::Handler, DirectUseBigSkill, Immediate, parent_destination, arguments::none;
    [60196 as FREE_ULTIMATE_KEY] "DirectUseExSkillNoConsumeExPoint" => crate::engine::skill::behavior::use_skill::Handler, FreeUltimate, Immediate, destination, arguments::none;
    [50010] "DirectUseGroupAndStarSkill" => crate::engine::skill::behavior::use_skill::Handler, DirectUseGroupAndStarSkill, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_group_and_star_skill;
    [50015] "UseExtraSkill" => crate::engine::skill::behavior::prepare_skill::Handler, UseExtraSkill, Immediate, destination;
    [60242] "CrystalReuse" => crate::engine::skill::behavior::use_skill::Handler, CrystalReuse, Immediate, destination, crate::engine::skill::behavior::use_skill::supports_crystal_reuse;
    [60236] "DirectUseSkillByCardRank" => crate::engine::skill::behavior::use_skill::direct_by_card_rank::Handler, DirectUseSkillByCardRank, Immediate, destination, crate::engine::skill::behavior::use_skill::direct_by_card_rank::supports;
    [60030] "ConvertAndUseCard" => crate::engine::skill::behavior::convert_and_use::Handler, ConvertAndUseCard, AfterHit, destination;
    [40003] "AddAct" => crate::engine::skill::behavior::action_point::Handler, AddAct, Immediate, round_modifier_only;
    [50006] "AddActHero" => crate::engine::skill::behavior::action_point::Handler, AddActHero, Immediate, round_modifier_only;
    [40007 as ADD_ACT_AND_CARD_LIMIT_KEY] "AddActAndCardLimit" => crate::engine::skill::behavior::card_limit::Handler, AddActAndCardLimit, AfterDamage, round_modifier_with_output;
    [60245] "CrystalAddCard" => crate::engine::skill::behavior::crystal_card::Handler, CrystalAddCard, Immediate, destination, crate::engine::skill::behavior::crystal_card::supports_arguments;
    [60247] "AddCardRankNext" => crate::engine::skill::behavior::queue_rank_next::Handler, AddCardRankNext, Immediate, queue_preparation, crate::engine::skill::behavior::queue_rank_next::supports;
    [60281] "AddCardRankByEffectTag" => crate::engine::skill::behavior::queue_rank_by_tag::Handler, AddCardRankByEffectTag, Immediate, parent_destination, @route(ConditionRouteOverride::Trigger { key: DefinitionKey::new(1061, "None"), event: EventKind::ActionQueueSubmitted, phase: None }), crate::engine::skill::behavior::queue_rank_by_tag::supports_arguments;
    [60283] "BufferflyRecordSkill" => crate::engine::skill::behavior::card::Handler, BufferflyRecordSkill, Immediate, destination, arguments::none;
}
