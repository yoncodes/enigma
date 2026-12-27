CREATE TABLE IF NOT EXISTS expire_items (
    uid INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    item_id INTEGER NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 1,
    expire_time INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER DEFAULT (strftime('%s', 'now')),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_expire_items_user_expire ON expire_items(user_id, expire_time);

CREATE TABLE IF NOT EXISTS talent_items (
    uid INTEGER PRIMARY KEY AUTOINCREMENT,
    user_id INTEGER NOT NULL,
    talent_item_id INTEGER NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 1,
    expire_time INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER DEFAULT (strftime('%s', 'now')),
    FOREIGN KEY (user_id) REFERENCES users(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_talent_items_user_expire ON talent_items(user_id, expire_time);
