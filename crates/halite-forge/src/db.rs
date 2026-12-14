//! The database: Forge's own PostgreSQL database (D38), named by `database_url` in the
//! configuration. Migrations arrive with the first tables.

pub use halite_db::PgPool;

/// The database couldn't be opened.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    /// The URL isn't usable.
    #[error(transparent)]
    Url(#[from] halite_db::UrlError),
    /// PostgreSQL refused the connection.
    #[error("cannot connect to the database: {0}")]
    Open(#[from] sqlx::Error),
}

/// Connects to `database_url`.
///
/// # Errors
/// [`DbError`] if the URL is wrong or PostgreSQL refuses the connection.
pub async fn open(database_url: &str) -> Result<PgPool, DbError> {
    Ok(halite_db::connect(halite_db::options(database_url, "halite-forge")?).await?)
}
