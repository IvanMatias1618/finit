CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY,
    name VARCHAR(255) NOT NULL,
    rol VARCHAR(50) NOT NULL,
    hash TEXT NOT NULL,
    email VARCHAR(255) NOT NULL UNIQUE,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS collaborators (
    id UUID PRIMARY KEY,
    user_id UUID NOT NULL UNIQUE REFERENCES users(id) ON DELETE CASCADE,
    registrated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    state VARCHAR(50) NOT NULL
);

CREATE TABLE IF NOT EXISTS businesses (
    id UUID PRIMARY KEY,
    colaborator_id UUID NOT NULL UNIQUE REFERENCES collaborators(id) ON DELETE CASCADE,
    name VARCHAR(255) NOT NULL,
    address VARCHAR(255) NOT NULL,
    category VARCHAR(50) NOT NULL,
    status VARCHAR(50) NOT NULL,
    services JSONB NOT NULL DEFAULT '[]',
    inventory TEXT,
    schedule TEXT,
    transport TEXT,
    coverage TEXT,
    coordinates TEXT
);
