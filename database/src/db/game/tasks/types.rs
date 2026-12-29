use common::time::ServerTime;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskType {
    Daily,
    Weekly,
    Achievement,
    Novice,
    Room,
    WeekWalk,
    WeekWalkVer2,
    Activity106,
    Activity109,
    Season,
    ActivityDungeon,
    BattlePass,
    Activity119,
    ActivityShow,
    Explore,
    Tower,
    Activity125,
    Activity128,
    Activity180,
    Activity189,
    Activity194,
    AssassinOutside,
    Odyssey,
    VersionActivity,
    StoreLinkPackage,
    Activity210,
    BpOperAct,
    ActBp,
    Activity220,
    TowerCompose,
    Activity229,
    MiniParty,
    ObserverBox,
    Turnback,
    CopostCatch,
    NecrologistStory,
    Sonnet,
}

impl TaskType {
    pub const fn id(self) -> i32 {
        match self {
            Self::Daily => 1,
            Self::Weekly => 2,
            Self::Achievement => 3,
            Self::Novice => 4,
            Self::Room => 6,
            Self::WeekWalk => 7,
            Self::WeekWalkVer2 => 54,
            Self::Activity106 => 8,
            Self::Activity109 => 12,
            Self::Season => 9,
            Self::ActivityDungeon => 11,
            Self::BattlePass => 10,
            Self::Activity119 => 14,
            Self::ActivityShow => 16,
            Self::Explore => 21,
            Self::Tower => 40,
            Self::Activity125 => 45,
            Self::Activity128 => 22,
            Self::Activity180 => 44,
            Self::Activity189 => 53,
            Self::Activity194 => 58,
            Self::AssassinOutside => 59,
            Self::Odyssey => 60,
            Self::VersionActivity => 62,
            Self::StoreLinkPackage => 63,
            Self::Activity210 => 67,
            Self::BpOperAct => 70,
            Self::ActBp => 79,
            Self::Activity220 => 71,
            Self::TowerCompose => 72,
            Self::Activity229 => 76,
            Self::MiniParty => 73,
            Self::ObserverBox => 74,
            Self::Turnback => 18,
            Self::CopostCatch => 64,
            Self::NecrologistStory => 65,
            Self::Sonnet => 81,
        }
    }

    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            1 => Some(Self::Daily),
            2 => Some(Self::Weekly),
            3 => Some(Self::Achievement),
            4 => Some(Self::Novice),
            6 => Some(Self::Room),
            7 => Some(Self::WeekWalk),
            8 => Some(Self::Activity106),
            9 => Some(Self::Season),
            10 => Some(Self::BattlePass),
            11 => Some(Self::ActivityDungeon),
            12 => Some(Self::Activity109),
            14 => Some(Self::Activity119),
            16 => Some(Self::ActivityShow),
            18 => Some(Self::Turnback),
            21 => Some(Self::Explore),
            22 => Some(Self::Activity128),
            40 => Some(Self::Tower),
            44 => Some(Self::Activity180),
            45 => Some(Self::Activity125),
            53 => Some(Self::Activity189),
            54 => Some(Self::WeekWalkVer2),
            58 => Some(Self::Activity194),
            59 => Some(Self::AssassinOutside),
            60 => Some(Self::Odyssey),
            62 => Some(Self::VersionActivity),
            63 => Some(Self::StoreLinkPackage),
            64 => Some(Self::CopostCatch),
            65 => Some(Self::NecrologistStory),
            67 => Some(Self::Activity210),
            70 => Some(Self::BpOperAct),
            79 => Some(Self::ActBp),
            71 => Some(Self::Activity220),
            72 => Some(Self::TowerCompose),
            73 => Some(Self::MiniParty),
            74 => Some(Self::ObserverBox),
            76 => Some(Self::Activity229),
            81 => Some(Self::Sonnet),
            _ => None,
        }
    }

    pub const fn all() -> &'static [Self] {
        &[
            Self::Daily,
            Self::Weekly,
            Self::Achievement,
            Self::Novice,
            Self::Room,
            Self::WeekWalk,
            Self::WeekWalkVer2,
            Self::Activity106,
            Self::Activity109,
            Self::Season,
            Self::ActivityDungeon,
            Self::BattlePass,
            Self::Activity119,
            Self::ActivityShow,
            Self::Explore,
            Self::Tower,
            Self::Activity125,
            Self::Activity128,
            Self::Activity180,
            Self::Activity189,
            Self::Activity194,
            Self::AssassinOutside,
            Self::Odyssey,
            Self::VersionActivity,
            Self::StoreLinkPackage,
            Self::Activity210,
            Self::BpOperAct,
            Self::ActBp,
            Self::Activity220,
            Self::TowerCompose,
            Self::Activity229,
            Self::MiniParty,
            Self::ObserverBox,
            Self::CopostCatch,
            Self::NecrologistStory,
            Self::Sonnet,
        ]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskLoopType {
    Daily,
    Weekly,
    Permanent,
    HalfMonth,
    Appoint,
}

impl TaskLoopType {
    pub const fn id(self) -> i32 {
        match self {
            Self::Daily => 1,
            Self::Weekly => 2,
            Self::Permanent => 3,
            Self::HalfMonth => 4,
            Self::Appoint => 5,
        }
    }

    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            1 => Some(Self::Daily),
            2 => Some(Self::Weekly),
            3 => Some(Self::Permanent),
            4 => Some(Self::HalfMonth),
            5 => Some(Self::Appoint),
            _ => None,
        }
    }
}

pub(super) fn max_finish_count(type_id: i32, task_id: i32) -> i32 {
    let tables = config::configs::get();
    match TaskType::from_id(type_id) {
        Some(TaskType::Daily) => tables
            .task_daily
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Weekly) => tables
            .task_weekly
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Achievement) => tables
            .task_achievement
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Novice) => tables
            .task_guide
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Room) => tables
            .task_room
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::WeekWalk) => tables
            .task_weekwalk
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::WeekWalkVer2) => tables
            .task_weekwalk_ver2
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Season) => tables
            .task_season
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::BattlePass) => 1,
        Some(TaskType::Activity106) => tables
            .activity106_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::ActivityDungeon) => tables
            .activity113_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Activity119) => 1,
        Some(TaskType::ActivityShow) => tables
            .task_activity_show
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Activity125) => 1,
        Some(TaskType::Activity128) => tables
            .activity128_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Activity180) => 1,
        Some(TaskType::Activity189) => 1,
        Some(TaskType::Activity194) => 1,
        Some(TaskType::AssassinOutside) => tables
            .assassin_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Odyssey) => 1,
        Some(TaskType::VersionActivity) => 1,
        Some(TaskType::Activity210) => 1,
        Some(TaskType::BpOperAct) => 1,
        Some(TaskType::ActBp) => 1,
        Some(TaskType::Activity220) => 1,
        Some(TaskType::Activity229) => tables
            .activity229_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::MiniParty) => 1,
        Some(TaskType::ObserverBox) => 1,
        Some(TaskType::Turnback) => 1,
        Some(TaskType::CopostCatch) => tables
            .copost_catch_task
            .get(task_id)
            .map(|task| task.finish_num.max(1))
            .unwrap_or(1),
        Some(TaskType::NecrologistStory) => 1,
        Some(TaskType::Sonnet) => 1,
        Some(TaskType::Activity109)
        | Some(TaskType::Explore)
        | Some(TaskType::Tower)
        | Some(TaskType::StoreLinkPackage)
        | Some(TaskType::TowerCompose) => 1,
        None => 1,
    }
}

pub(super) fn parse_time(value: &str) -> i32 {
    ServerTime::config_datetime_sec(value).unwrap_or(0)
}

pub(super) struct NewTask {
    pub(super) user_id: i64,
    pub(super) task_type_id: i32,
    pub(super) task_id: i32,
    pub(super) expiry_time: i32,
    pub(super) min_type_id: i32,
    pub(super) activity_id: i32,
}

impl NewTask {
    pub(super) const fn new(
        user_id: i64,
        task_type_id: i32,
        task_id: i32,
        activity_id: i32,
        min_type_id: i32,
    ) -> Self {
        Self {
            user_id,
            task_type_id,
            task_id,
            expiry_time: 0,
            min_type_id,
            activity_id,
        }
    }
}

pub(super) struct ConfigTask {
    pub(super) task_id: i32,
    pub(super) is_online: bool,
    pub(super) activity_id: i32,
    pub(super) min_type_id: i32,
    pub(super) expiry_time: i32,
}

impl ConfigTask {
    pub(super) const fn online(task_id: i32, is_online: i32, activity_id: i32) -> Self {
        Self {
            task_id,
            is_online: is_online != 0,
            activity_id,
            min_type_id: 0,
            expiry_time: 0,
        }
    }

    pub(super) fn looped(task_id: i32, is_online: i32, activity_id: i32, loop_type: i32) -> Self {
        Self {
            task_id,
            is_online: is_online != 0,
            activity_id,
            min_type_id: TaskLoopType::from_id(loop_type)
                .map(TaskLoopType::id)
                .unwrap_or(loop_type),
            expiry_time: 0,
        }
    }

    pub(super) fn act_bp(
        task_id: i32,
        is_online: i32,
        activity_id: i32,
        loop_type: i32,
        weekly_expiry: i32,
    ) -> Self {
        let min_type_id = TaskLoopType::from_id(loop_type)
            .map(TaskLoopType::id)
            .unwrap_or(loop_type);
        Self {
            task_id,
            is_online: is_online != 0,
            activity_id,
            min_type_id,
            expiry_time: if min_type_id == TaskLoopType::Weekly.id() {
                weekly_expiry
            } else {
                0
            },
        }
    }
}
