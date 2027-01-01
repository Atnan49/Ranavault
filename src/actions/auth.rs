use laravel::db;
use laravel::hash::PasswordHash;
use laravel::model::create;

use crate::actions::organizations::create_personal_organization_tx;
use crate::models::{SocialAccount, User};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum AuthError {
    #[error("Email sudah terdaftar tetapi belum terverifikasi. Masuk dengan email dan kata sandi terlebih dahulu.")]
    UnverifiedEmailConflict,
    #[error("{0}")]
    Database(String),
}

impl From<laravel::Error> for AuthError {
    fn from(error: laravel::Error) -> Self {
        Self::Database(error.to_string())
    }
}

pub async fn link_or_create_google_user(
    email: &str,
    name: &str,
    provider_user_id: &str,
) -> Result<User, AuthError> {
    let normalized_email = email.trim().to_ascii_lowercase();

    let outcome: laravel::Result<Result<User, AuthError>> = db::transaction(async |tx| {
        if let Some(account) = SocialAccount::first_where(
            SocialAccount::provider.eq("google")
                & SocialAccount::provider_user_id.eq(provider_user_id),
        )
        .await?
        {
            return Ok(Ok(User::find_or_fail(account.user_id).await?));
        }

        if let Some(existing) = User::first_where(User::email.eq(&normalized_email)).await? {
            if existing.email_verified_at.is_none() {
                return Ok(Err(AuthError::UnverifiedEmailConflict));
            }

            create!(SocialAccount {
                user_id: existing.id,
                provider: "google",
                provider_user_id,
            })
            .await?;

            return Ok(Ok(existing));
        }

        let user = create!(User {
            name: name.trim(),
            email: &normalized_email,
            email_verified_at: Some(laravel::now()),
            password: None::<PasswordHash>,
        })
        .await?;

        create!(SocialAccount {
            user_id: user.id,
            provider: "google",
            provider_user_id,
        })
        .await?;

        create_personal_organization_tx(tx, user.id, name.trim()).await?;

        Ok(Ok(user))
    })
    .await;

    match outcome {
        Ok(inner) => inner,
        Err(err) => Err(AuthError::Database(err.to_string())),
    }
}
