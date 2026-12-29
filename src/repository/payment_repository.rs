use crate::domain::payment::{InvoiceRecord, InvoiceStatus, PaymentRecord, PaymentStatus};
use crate::domain::pricing::OkupoSplit;
use sqlx::postgres::PgRow;
use sqlx::{PgPool, Row};
use uuid::Uuid;

#[derive(Clone)]
pub struct PaymentRepository {
    pool: PgPool,
}

fn row_to_payment(row: &PgRow) -> Result<PaymentRecord, sqlx::Error> {
    let status_raw: String = row.try_get("status")?;
    let split_val: serde_json::Value = row.try_get("split_json")?;
    let split: OkupoSplit = serde_json::from_value(split_val)
        .map_err(|e| sqlx::Error::Decode(Box::new(e)))?;

    Ok(PaymentRecord {
        id: row.try_get("id")?,
        request_id: row.try_get("request_id")?,
        client_id: row.try_get("client_id")?,
        amount: row.try_get("amount")?,
        currency: row.try_get("currency")?,
        provider: row.try_get("provider")?,
        provider_ref: row.try_get("provider_ref")?,
        status: PaymentStatus::parse_str(&status_raw).unwrap_or(PaymentStatus::Pending),
        split,
        created_at: row.try_get("created_at")?,
        updated_at: row.try_get("updated_at")?,
    })
}

fn row_to_invoice(row: &PgRow) -> Result<InvoiceRecord, sqlx::Error> {
    let status_raw: String = row.try_get("status")?;
    Ok(InvoiceRecord {
        id: row.try_get("id")?,
        payment_id: row.try_get("payment_id")?,
        user_id: row.try_get("user_id")?,
        rfc: row.try_get("rfc")?,
        razon_social: row.try_get("razon_social")?,
        regimen_fiscal: row.try_get("regimen_fiscal")?,
        uso_cfdi: row.try_get("uso_cfdi")?,
        codigo_postal: row.try_get("codigo_postal")?,
        email: row.try_get("email")?,
        status: InvoiceStatus::parse_str(&status_raw).unwrap_or(InvoiceStatus::Requested),
        pdf_url: row.try_get("pdf_url")?,
        xml_url: row.try_get("xml_url")?,
        created_at: row.try_get("created_at")?,
    })
}

impl PaymentRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create_payment(&self, payment: &PaymentRecord) -> Result<(), sqlx::Error> {
        let split_json = serde_json::to_value(&payment.split)
            .map_err(|e| sqlx::Error::Encode(Box::new(e)))?;

        sqlx::query(
            r#"
            INSERT INTO payments (
                id, request_id, client_id, amount, currency, provider, provider_ref,
                status, split_json, created_at, updated_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
            "#,
        )
        .bind(payment.id)
        .bind(payment.request_id)
        .bind(payment.client_id)
        .bind(payment.amount)
        .bind(&payment.currency)
        .bind(&payment.provider)
        .bind(&payment.provider_ref)
        .bind(payment.status.as_str())
        .bind(split_json)
        .bind(payment.created_at)
        .bind(payment.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn find_payment_by_id(&self, id: Uuid) -> Result<Option<PaymentRecord>, sqlx::Error> {
        let row = sqlx::query("SELECT * FROM payments WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(row_to_payment(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_payments_for_request(
        &self,
        request_id: Uuid,
    ) -> Result<Vec<PaymentRecord>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT * FROM payments WHERE request_id = $1 ORDER BY created_at DESC",
        )
        .bind(request_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_payment).collect()
    }

    pub async fn create_invoice(&self, invoice: &InvoiceRecord) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            INSERT INTO invoices (
                id, payment_id, user_id, rfc, razon_social, regimen_fiscal,
                uso_cfdi, codigo_postal, email, status, pdf_url, xml_url, created_at
            )
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)
            "#,
        )
        .bind(invoice.id)
        .bind(invoice.payment_id)
        .bind(invoice.user_id)
        .bind(&invoice.rfc)
        .bind(&invoice.razon_social)
        .bind(&invoice.regimen_fiscal)
        .bind(&invoice.uso_cfdi)
        .bind(&invoice.codigo_postal)
        .bind(&invoice.email)
        .bind(invoice.status.as_str())
        .bind(&invoice.pdf_url)
        .bind(&invoice.xml_url)
        .bind(invoice.created_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_invoices_by_user(&self, user_id: Uuid) -> Result<Vec<InvoiceRecord>, sqlx::Error> {
        let rows = sqlx::query(
            "SELECT * FROM invoices WHERE user_id = $1 ORDER BY created_at DESC",
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(row_to_invoice).collect()
    }

    pub async fn find_invoice_by_payment(
        &self,
        payment_id: Uuid,
    ) -> Result<Option<InvoiceRecord>, sqlx::Error> {
        let row = sqlx::query("SELECT * FROM invoices WHERE payment_id = $1")
            .bind(payment_id)
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(row_to_invoice(&r)?)),
            None => Ok(None),
        }
    }
}
