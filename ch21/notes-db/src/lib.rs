//! SQLite persistence for notes, with sqlx 0.9.

use serde::Serialize;
use sqlx::sqlite::{
    SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions,
};
use sqlx::{FromRow, Sqlite, Transaction};
use std::str::FromStr;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub tags: Vec<String>,
    pub created_at: String,
}

/// One row of the `notes` table (tags live in another table).
#[derive(FromRow)]
struct NoteRow {
    id: i64,
    title: String,
    body: String,
    created_at: String,
}

impl NoteRow {
    fn with_tags(self, tags: Vec<String>) -> Note {
        Note {
            id: self.id,
            title: self.title,
            body: self.body,
            tags,
            created_at: self.created_at,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RepoError {
    #[error("note {0} not found")]
    NotFound(i64),
    #[error(transparent)]
    Db(#[from] sqlx::Error),
}

/// Opens (or creates) a database file and applies pending migrations.
pub async fn connect_file(path: &str) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::from_str(&format!("sqlite://{path}"))?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(Duration::from_secs(5));
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

/// A fresh, private in-memory database: ideal for tests.
pub async fn connect_memory() -> Result<SqlitePool, sqlx::Error> {
    let options =
        SqliteConnectOptions::from_str("sqlite::memory:")?.foreign_keys(true);
    // Each in-memory connection is a separate database, so use exactly one.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(options)
        .await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

async fn insert_tags(
    tx: &mut Transaction<'_, Sqlite>,
    note_id: i64,
    tags: &[String],
) -> Result<(), sqlx::Error> {
    // De-duplicate here: a plain INSERT then fails loudly on any bad tag.
    let mut unique: Vec<&String> = tags.iter().collect();
    unique.sort();
    unique.dedup();
    for tag in unique {
        sqlx::query("INSERT INTO note_tags (note_id, tag) VALUES (?, ?)")
            .bind(note_id)
            .bind(tag)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

/// All note queries in one place. Cheap to clone (it holds a pool).
#[derive(Clone)]
pub struct NoteRepo {
    pool: SqlitePool,
}

impl NoteRepo {
    pub fn new(pool: SqlitePool) -> Self {
        NoteRepo { pool }
    }

    pub async fn create(
        &self,
        title: &str,
        body: &str,
        tags: &[String],
    ) -> Result<Note, RepoError> {
        let mut tx = self.pool.begin().await?;
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO notes (title, body) VALUES (?, ?) RETURNING id",
        )
        .bind(title)
        .bind(body)
        .fetch_one(&mut *tx)
        .await?;
        insert_tags(&mut tx, id, tags).await?;
        tx.commit().await?;
        self.get(id).await
    }

    pub async fn get(&self, id: i64) -> Result<Note, RepoError> {
        let row: Option<NoteRow> = sqlx::query_as(
            "SELECT id, title, body, created_at FROM notes WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        let row = row.ok_or(RepoError::NotFound(id))?;
        let tags = self.tags_of(id).await?;
        Ok(row.with_tags(tags))
    }

    async fn tags_of(&self, id: i64) -> Result<Vec<String>, sqlx::Error> {
        sqlx::query_scalar(
            "SELECT tag FROM note_tags WHERE note_id = ? ORDER BY tag",
        )
        .bind(id)
        .fetch_all(&self.pool)
        .await
    }

    /// Notes in id order, optionally only those with `tag`.
    pub async fn list(
        &self,
        tag: Option<&str>,
        limit: i64,
    ) -> Result<Vec<Note>, RepoError> {
        let rows: Vec<NoteRow> = sqlx::query_as(
            "SELECT id, title, body, created_at FROM notes
             WHERE ?1 IS NULL
                OR id IN (SELECT note_id FROM note_tags WHERE tag = ?1)
             ORDER BY id
             LIMIT ?2",
        )
        .bind(tag)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        let mut notes = Vec::with_capacity(rows.len());
        for row in rows {
            let tags = self.tags_of(row.id).await?;
            notes.push(row.with_tags(tags));
        }
        Ok(notes)
    }

    /// Replaces title, body and tags atomically.
    pub async fn replace(
        &self,
        id: i64,
        title: &str,
        body: &str,
        tags: &[String],
    ) -> Result<Note, RepoError> {
        let mut tx = self.pool.begin().await?;
        let updated =
            sqlx::query("UPDATE notes SET title = ?, body = ? WHERE id = ?")
                .bind(title)
                .bind(body)
                .bind(id)
                .execute(&mut *tx)
                .await?;
        if updated.rows_affected() == 0 {
            return Err(RepoError::NotFound(id)); // `tx` dropped: rolled back
        }
        sqlx::query("DELETE FROM note_tags WHERE note_id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        insert_tags(&mut tx, id, tags).await?; // may fail on a bad tag
        tx.commit().await?;
        self.get(id).await
    }

    pub async fn delete(&self, id: i64) -> Result<(), RepoError> {
        let done = sqlx::query("DELETE FROM notes WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        if done.rows_affected() == 0 {
            Err(RepoError::NotFound(id))
        } else {
            Ok(())
        }
    }

    pub async fn count_tags(&self) -> Result<i64, RepoError> {
        let n = sqlx::query_scalar("SELECT COUNT(*) FROM note_tags")
            .fetch_one(&self.pool)
            .await?;
        Ok(n)
    }
}
