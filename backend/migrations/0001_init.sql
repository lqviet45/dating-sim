CREATE TABLE users (
    id            UUID PRIMARY KEY,
    email         TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    display_name  TEXT NOT NULL CHECK (char_length(display_name) BETWEEN 1 AND 40),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
-- Emails are stored lowercased by the app; the unique index enforces it regardless.
CREATE UNIQUE INDEX users_email_lower_idx ON users (lower(email));

CREATE TABLE couples (
    id         UUID PRIMARY KEY,
    -- The day the couple says they started dating (optional, set later).
    started_on DATE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- user_id is the primary key, so a user can belong to at most one couple.
-- The app keeps a couple at exactly two members inside a locked transaction.
CREATE TABLE couple_members (
    user_id   UUID PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
    couple_id UUID NOT NULL REFERENCES couples(id) ON DELETE CASCADE,
    joined_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX couple_members_couple_id_idx ON couple_members (couple_id);

-- One active invite per user (inviter_id is unique).
CREATE TABLE couple_invites (
    code       TEXT PRIMARY KEY,
    inviter_id UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
    expires_at TIMESTAMPTZ NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
