//! Persistence: products and stock movements in SQLite.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions,
};
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct Product {
    pub sku: String,
    pub name: String,
    pub price_cents: i64,
    pub reorder_level: i64,
    pub on_hand: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct Movement {
    pub id: i64,
    pub sku: String,
    pub delta: i64,
    pub reason: String,
    pub note: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct LowStockLine {
    pub sku: String,
    pub name: String,
    pub on_hand: i64,
    pub reorder_level: i64,
    /// Enough to reach twice the reorder level.
    pub suggested_order: i64,
}

/// Request body for creating a product (validated in `routes`).
#[derive(Debug, Deserialize)]
pub struct NewProduct {
    pub sku: String,
    pub name: String,
    pub price_cents: i64,
    #[serde(default = "default_reorder_level")]
    pub reorder_level: i64,
}

fn default_reorder_level() -> i64 {
    5
}

#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("product {0} not found")]
    NotFound(String),
    #[error("product {0} already exists")]
    Duplicate(String),
    #[error("insufficient stock: {available} available")]
    InsufficientStock { available: i64 },
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

pub async fn connect_file(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// A private in-memory database for tests (one connection: see Chapter 21).
pub async fn connect_memory() -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .in_memory(true)
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

#[derive(Clone)]
pub struct Repo {
    pool: SqlitePool,
}

impl Repo {
    pub fn new(pool: SqlitePool) -> Self {
        Repo { pool }
    }

    pub async fn ping(&self) -> Result<(), RepoError> {
        sqlx::query("SELECT 1").execute(&self.pool).await?;
        Ok(())
    }

    pub async fn create_product(
        &self,
        p: &NewProduct,
    ) -> Result<Product, RepoError> {
        let result = sqlx::query_as::<_, Product>(
            "INSERT INTO products (sku, name, price_cents, reorder_level)
             VALUES (?, ?, ?, ?)
             RETURNING sku, name, price_cents, reorder_level, on_hand, created_at",
        )
        .bind(&p.sku)
        .bind(&p.name)
        .bind(p.price_cents)
        .bind(p.reorder_level)
        .fetch_one(&self.pool)
        .await;

        match result {
            Ok(product) => Ok(product),
            Err(sqlx::Error::Database(e)) if e.is_unique_violation() => {
                Err(RepoError::Duplicate(p.sku.clone()))
            }
            Err(e) => Err(e.into()),
        }
    }

    pub async fn get_product(&self, sku: &str) -> Result<Product, RepoError> {
        sqlx::query_as(
            "SELECT sku, name, price_cents, reorder_level, on_hand, created_at
             FROM products WHERE sku = ?",
        )
        .bind(sku)
        .fetch_optional(&self.pool)
        .await?
        .ok_or_else(|| RepoError::NotFound(sku.to_string()))
    }

    pub async fn list_products(
        &self,
        low_only: bool,
    ) -> Result<Vec<Product>, RepoError> {
        let products = sqlx::query_as(
            "SELECT sku, name, price_cents, reorder_level, on_hand, created_at
             FROM products
             WHERE ?1 = 0 OR on_hand <= reorder_level
             ORDER BY sku",
        )
        .bind(low_only)
        .fetch_all(&self.pool)
        .await?;
        Ok(products)
    }

    /// Applies `delta` to the stock of `sku` and records the movement,
    /// atomically. Stock never goes below zero.
    pub async fn record_movement(
        &self,
        sku: &str,
        delta: i64,
        reason: &str,
        note: &str,
    ) -> Result<(Movement, i64), RepoError> {
        let mut tx = self.pool.begin().await?;

        // One statement: check and update together, so concurrent requests
        // cannot both take the last item (no check-then-act race).
        let on_hand: Option<i64> = sqlx::query_scalar(
            "UPDATE products SET on_hand = on_hand + ?1
             WHERE sku = ?2 AND on_hand + ?1 >= 0
             RETURNING on_hand",
        )
        .bind(delta)
        .bind(sku)
        .fetch_optional(&mut *tx)
        .await?;

        let Some(on_hand) = on_hand else {
            // Nothing updated: either no such product, or not enough stock.
            let current: Option<i64> = sqlx::query_scalar(
                "SELECT on_hand FROM products WHERE sku = ?",
            )
            .bind(sku)
            .fetch_optional(&mut *tx)
            .await?;
            return Err(match current {
                None => RepoError::NotFound(sku.to_string()),
                Some(available) => RepoError::InsufficientStock { available },
            }); // `tx` is dropped here: rolled back
        };

        let movement = sqlx::query_as(
            "INSERT INTO movements (sku, delta, reason, note)
             VALUES (?, ?, ?, ?)
             RETURNING id, sku, delta, reason, note, created_at",
        )
        .bind(sku)
        .bind(delta)
        .bind(reason)
        .bind(note)
        .fetch_one(&mut *tx)
        .await?;

        tx.commit().await?;
        Ok((movement, on_hand))
    }

    pub async fn list_movements(
        &self,
        sku: &str,
        limit: i64,
    ) -> Result<Vec<Movement>, RepoError> {
        self.get_product(sku).await?; // 404 for unknown products
        let movements = sqlx::query_as(
            "SELECT id, sku, delta, reason, note, created_at
             FROM movements WHERE sku = ?
             ORDER BY id DESC
             LIMIT ?",
        )
        .bind(sku)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(movements)
    }

    pub async fn low_stock(&self) -> Result<Vec<LowStockLine>, RepoError> {
        let lines = sqlx::query_as(
            "SELECT sku, name, on_hand, reorder_level,
                    reorder_level * 2 - on_hand AS suggested_order
             FROM products
             WHERE on_hand <= reorder_level
             ORDER BY reorder_level - on_hand DESC, sku",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(lines)
    }
}
