-- Friend applications
CREATE TABLE user_friend_applies (
    user_id INTEGER NOT NULL,
    applicant_id INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, applicant_id)
);

CREATE INDEX idx_user_friend_applies ON user_friend_applies(user_id);
