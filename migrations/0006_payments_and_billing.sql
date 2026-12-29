-- Slice 6: Base técnica de pagos, split financiero y solicitudes de facturación CFDI.

CREATE TABLE IF NOT EXISTS payments (
    id UUID PRIMARY KEY,
    request_id UUID NOT NULL REFERENCES service_requests(id) ON DELETE CASCADE,
    client_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    amount DOUBLE PRECISION NOT NULL,
    currency VARCHAR(10) NOT NULL DEFAULT 'MXN',
    provider VARCHAR(30) NOT NULL,
    provider_ref VARCHAR(120),
    status VARCHAR(20) NOT NULL,
    split_json JSONB NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_payments_request_id
    ON payments (request_id);
CREATE INDEX IF NOT EXISTS idx_payments_client_id
    ON payments (client_id);

CREATE TABLE IF NOT EXISTS invoices (
    id UUID PRIMARY KEY,
    payment_id UUID NOT NULL UNIQUE REFERENCES payments(id) ON DELETE CASCADE,
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    rfc VARCHAR(13) NOT NULL,
    razon_social VARCHAR(255) NOT NULL,
    regimen_fiscal VARCHAR(10) NOT NULL,
    uso_cfdi VARCHAR(10) NOT NULL,
    codigo_postal VARCHAR(5) NOT NULL,
    email VARCHAR(255) NOT NULL,
    status VARCHAR(20) NOT NULL,
    pdf_url TEXT,
    xml_url TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_invoices_user_id
    ON invoices (user_id);
