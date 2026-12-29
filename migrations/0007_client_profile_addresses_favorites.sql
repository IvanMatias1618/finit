-- Slice 7: Perfil editable (teléfono + avatar), direcciones guardadas y expertos favoritos

ALTER TABLE users
    ADD COLUMN IF NOT EXISTS phone VARCHAR(40),
    ADD COLUMN IF NOT EXISTS avatar_path TEXT,
    ADD COLUMN IF NOT EXISTS avatar_updated_at TIMESTAMPTZ;

CREATE TABLE IF NOT EXISTS saved_addresses (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    label VARCHAR(80) NOT NULL,
    address_line VARCHAR(255) NOT NULL,
    reference VARCHAR(255),
    postal_code VARCHAR(10),
    coordinates VARCHAR(100),
    is_default BOOLEAN NOT NULL DEFAULT FALSE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_saved_addresses_user_id
    ON saved_addresses (user_id, is_default DESC, created_at DESC);

CREATE TABLE IF NOT EXISTS favorite_collaborators (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    collaborator_id UUID NOT NULL REFERENCES collaborators(id) ON DELETE CASCADE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (user_id, collaborator_id)
);

CREATE INDEX IF NOT EXISTS idx_favorite_collaborators_user_id
    ON favorite_collaborators (user_id, created_at DESC);
