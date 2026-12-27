-- Per-battle hero combat statistics for Lucidscape (Weekwalk Ver2) settlement MVP calculation
CREATE TABLE user_weekwalk_v2_battle_hero_stats (
    user_id INTEGER NOT NULL,
    layer_id INTEGER NOT NULL,
    battle_id INTEGER NOT NULL,
    hero_id INTEGER NOT NULL,
    harm INTEGER NOT NULL DEFAULT 0,
    single_high_harm INTEGER NOT NULL DEFAULT 0,
    hurt INTEGER NOT NULL DEFAULT 0,
    heal INTEGER NOT NULL DEFAULT 0,
    healed INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, layer_id, battle_id, hero_id),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);
