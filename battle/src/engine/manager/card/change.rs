use sonettobuf::CardInfo;

use super::SovereignChargeTarget;

#[derive(Debug, Clone, PartialEq)]
pub enum CardChange {
    ConvertRefilled {
        index: usize,
        card: CardInfo,
        team_type: i32,
    },
    SovereignCharged {
        card: CardInfo,
        target: SovereignChargeTarget,
        team_type: i32,
    },
    SovereignUnlocked {
        card: CardInfo,
        team_type: i32,
    },
    HedoneUnlocked {
        card: CardInfo,
        index: usize,
        team_type: i32,
    },
    InsertHand {
        target_uid: i64,
        card: CardInfo,
        index: usize,
        team_type: i32,
    },
    DeckDeleted {
        cards: Vec<CardInfo>,
    },
    DeckCount {
        deck_num: i32,
        team_type: i32,
    },
    CardsPush {
        cards: Vec<CardInfo>,
        team_type: i32,
    },
    AddHand {
        target_uid: i64,
        card: CardInfo,
    },
    PrecastPrinted {
        card: CardInfo,
    },
    TuningRemove {
        index: usize,
        team_type: i32,
    },
    DeviceCardRemove {
        index: usize,
        team_type: i32,
    },
    DeviceDiscardAddHand {
        card: CardInfo,
        skill_id: i32,
        team_type: i32,
    },
    UnreadyUltimateRemove {
        owner_uid: i64,
        index: usize,
        team_type: i32,
    },
    TuningPrecast {
        card: CardInfo,
        team_type: i32,
    },
    OwnedAddHand {
        card: CardInfo,
        team_type: i32,
    },
    HedoneAdd {
        card: CardInfo,
        index: usize,
        team_type: i32,
    },
    SpCardAdd {
        target_uid: i64,
        skill_id: i32,
        reserve_id: i64,
        team_type: i32,
    },
    SpHandCardAdd {
        target_uid: i64,
        skill_id: i32,
        config_effect: i32,
        source_skill_id: i32,
        reserve_id: i64,
        card: CardInfo,
        team_type: i32,
    },
    ChangeToTemp {
        target_uid: i64,
        reserve_str: String,
        team_type: i32,
    },
    Enchant {
        cards: Vec<CardInfo>,
        indices: Vec<usize>,
        team_type: i32,
    },
    MarkTemporary {
        indices: Vec<usize>,
        team_type: i32,
        config_effect: i32,
    },
    CardsCompose {
        cards: Vec<CardInfo>,
        team_type: i32,
    },
}
