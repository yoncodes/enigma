CREATE TABLE IF NOT EXISTS user_sonnet_words (
    user_id INTEGER NOT NULL,
    word_id INTEGER NOT NULL,
    status INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, word_id)
);

CREATE TABLE IF NOT EXISTS user_college_state (
    user_id INTEGER PRIMARY KEY,
    state_json TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
