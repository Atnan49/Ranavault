use laravel::db;
use laravel::time::ToSpan;

use crate::models::{Category, Registration};

#[derive(Debug, Clone)]
pub struct ReserveSeatInput {
    pub event_id: u64,
    pub category_id: u64,
    pub idempotency_key: String,
    pub nama: String,
    pub email: String,
    pub ttl_minutes: i64,
}

#[derive(Debug, Clone)]
pub struct ReserveResult {
    pub registration: Registration,
    pub created: bool,
}

#[derive(Debug)]
pub enum ReserveError {
    NotFound,
    QuotaFull,
    IdempotencyConflict,
    Database(String),
}

enum TxOutcome {
    Created(Registration),
    Existing(Registration),
    NotFound,
    QuotaFull,
    IdempotencyConflict,
}

const DUPLICATE_ROLLBACK_MARKER: &str = "__ranavault_idempotent_duplicate__";

fn check_existing(existing: Registration, category_id: u64) -> TxOutcome {
    if existing.category_id == category_id {
        TxOutcome::Existing(existing)
    } else {
        TxOutcome::IdempotencyConflict
    }
}

pub async fn reserve_seat(input: ReserveSeatInput) -> Result<ReserveResult, ReserveError> {
    let event_id = input.event_id;
    let category_id = input.category_id;
    let idempotency_key = input.idempotency_key.trim().to_owned();
    let nama = input.nama.trim().to_owned();
    let email = input.email.trim().to_ascii_lowercase();
    let now = laravel::now();
    let kedaluwarsa_pada = now.clone() + input.ttl_minutes.minutes();

    let tx_result: laravel::Result<TxOutcome> = db::transaction(async |tx| {
        if let Some(existing) = Registration::first_where(
            Registration::event_id.eq(event_id)
                & Registration::idempotency_key.eq(&idempotency_key),
        )
        .await?
        {
            return Ok(check_existing(existing, category_id));
        }

        let updated = db::query!(
            tx,
            "UPDATE categories SET terisi = terisi + 1, updated_at = {now} WHERE id = {category_id} AND event_id = {event_id} AND terisi < kuota RETURNING harga"
        )
        .select_one()
        .await?;

        let Some(row) = updated else {
            // Re-check idempotency_key after waiting on the category row lock (handles last-seat replay)...
            if let Some(existing) = Registration::first_where(
                Registration::event_id.eq(event_id)
                    & Registration::idempotency_key.eq(&idempotency_key),
            )
            .await?
            {
                return Ok(check_existing(existing, category_id));
            }

            let exists = Category::first_where(
                Category::id.eq(category_id) & Category::event_id.eq(event_id),
            )
            .await?
            .is_some();

            return Ok(if exists {
                TxOutcome::QuotaFull
            } else {
                TxOutcome::NotFound
            });
        };

        let harga: i32 = row.try_get("harga")?;

        let inserted = db::query!(
            tx,
            "INSERT INTO registrations (event_id, category_id, idempotency_key, nama, email, status, harga_saat_daftar, kedaluwarsa_pada, created_at, updated_at) VALUES ({event_id}, {category_id}, {idempotency_key}, {nama}, {email}, 'menunggu_bayar', {harga}, {kedaluwarsa_pada}, {now}, {now}) ON CONFLICT (event_id, idempotency_key) DO NOTHING RETURNING id"
        )
        .select_one()
        .await?;

        // Concurrent duplicate won the unique constraint: abort tx so terisi rolls back cleanly...
        let Some(inserted_row) = inserted else {
            return Err(laravel::Error::msg(DUPLICATE_ROLLBACK_MARKER));
        };

        let reg_id: i64 = inserted_row.try_get("id")?;
        let registration = Registration::find_or_fail(reg_id as u64).await?;

        Ok(TxOutcome::Created(registration))
    })
    .await;

    match tx_result {
        Ok(TxOutcome::Created(registration)) => {
            crate::jobs::SendRegistrationConfirmation {
                registration_id: registration.id,
            }
            .dispatch()
            .await
            .map_err(|e| ReserveError::Database(e.to_string()))?;

            Ok(ReserveResult {
                registration,
                created: true,
            })
        }
        Ok(TxOutcome::Existing(registration)) => Ok(ReserveResult {
            registration,
            created: false,
        }),
        Ok(TxOutcome::NotFound) => Err(ReserveError::NotFound),
        Ok(TxOutcome::QuotaFull) => Err(ReserveError::QuotaFull),
        Ok(TxOutcome::IdempotencyConflict) => Err(ReserveError::IdempotencyConflict),
        Err(err) if err.to_string().contains(DUPLICATE_ROLLBACK_MARKER) => {
            let existing = Registration::first_where(
                Registration::event_id.eq(event_id)
                    & Registration::idempotency_key.eq(&idempotency_key),
            )
            .await
            .map_err(|e| ReserveError::Database(e.to_string()))?
            .ok_or_else(|| ReserveError::Database("duplicate row disappeared".to_owned()))?;

            if existing.category_id != category_id {
                return Err(ReserveError::IdempotencyConflict);
            }

            Ok(ReserveResult {
                registration: existing,
                created: false,
            })
        }
        Err(err) => Err(ReserveError::Database(err.to_string())),
    }
}
