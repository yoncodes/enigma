CREATE TABLE IF NOT EXISTS user_role_badges (
    user_id INTEGER NOT NULL,
    hero_uid INTEGER NOT NULL,
    badge_id INTEGER NOT NULL,
    progress INTEGER NOT NULL DEFAULT 0,
    status INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, hero_uid, badge_id)
);

CREATE TABLE IF NOT EXISTS user_role_badge_wears (
    user_id INTEGER NOT NULL,
    hero_uid INTEGER NOT NULL,
    position INTEGER NOT NULL,
    badge_id INTEGER NOT NULL,
    PRIMARY KEY (user_id, hero_uid, position)
);
