-- Slice 8: Perfil de negocio estructurado (horarios, transporte, urgencias 24/7,
-- zonas de riesgo, cobertura por radio), ubicación estructurada en solicitudes
-- y tickets automáticos de sistema para baja cobertura.

ALTER TABLE businesses
    ADD COLUMN IF NOT EXISTS schedule_config JSONB,
    ADD COLUMN IF NOT EXISTS transport_type VARCHAR(40),
    ADD COLUMN IF NOT EXISTS exclude_unsafe_zones BOOLEAN NOT NULL DEFAULT FALSE,
    ADD COLUMN IF NOT EXISTS base_lat DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS base_lng DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS coverage_radius_km DOUBLE PRECISION;

ALTER TABLE service_requests
    ADD COLUMN IF NOT EXISTS neighborhood VARCHAR(120),
    ADD COLUMN IF NOT EXISTS postal_code VARCHAR(15),
    ADD COLUMN IF NOT EXISTS lat DOUBLE PRECISION,
    ADD COLUMN IF NOT EXISTS lng DOUBLE PRECISION;

ALTER TABLE support_tickets
    ADD COLUMN IF NOT EXISTS is_system BOOLEAN NOT NULL DEFAULT FALSE;

CREATE UNIQUE INDEX IF NOT EXISTS idx_support_tickets_system_request_unique
    ON support_tickets (request_id)
    WHERE is_system = TRUE AND request_id IS NOT NULL;
