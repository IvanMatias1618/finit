-- Slice 4: Solicitudes de servicio, ofertas/asignación y evidencia fotográfica.

CREATE TABLE IF NOT EXISTS service_requests (
    id UUID PRIMARY KEY,
    client_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    collaborator_id UUID REFERENCES collaborators(id) ON DELETE SET NULL,
    category VARCHAR(50) NOT NULL,
    task_json JSONB NOT NULL,
    task_label VARCHAR(255) NOT NULL,
    description TEXT NOT NULL,
    address VARCHAR(500) NOT NULL,
    coordinates VARCHAR(120),
    urgency_tier VARCHAR(20) NOT NULL,
    force_urgent BOOLEAN NOT NULL DEFAULT FALSE,
    quoted_price DOUBLE PRECISION NOT NULL,
    status VARCHAR(30) NOT NULL,
    cancelled_reason TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ
);

CREATE INDEX IF NOT EXISTS idx_service_requests_client_id
    ON service_requests (client_id);
CREATE INDEX IF NOT EXISTS idx_service_requests_collaborator_id
    ON service_requests (collaborator_id);
CREATE INDEX IF NOT EXISTS idx_service_requests_status_category
    ON service_requests (status, category);

CREATE TABLE IF NOT EXISTS service_offers (
    id UUID PRIMARY KEY,
    request_id UUID NOT NULL REFERENCES service_requests(id) ON DELETE CASCADE,
    collaborator_id UUID NOT NULL REFERENCES collaborators(id) ON DELETE CASCADE,
    proposed_price DOUBLE PRECISION NOT NULL,
    message TEXT,
    eta_minutes INTEGER,
    status VARCHAR(20) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (request_id, collaborator_id)
);

CREATE INDEX IF NOT EXISTS idx_service_offers_request_id
    ON service_offers (request_id);

CREATE TABLE IF NOT EXISTS service_evidence (
    id UUID PRIMARY KEY,
    request_id UUID NOT NULL REFERENCES service_requests(id) ON DELETE CASCADE,
    uploaded_by UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    stage VARCHAR(20) NOT NULL,
    file_path TEXT NOT NULL,
    caption TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_service_evidence_request_id
    ON service_evidence (request_id);
