//! Persistent service metadata caching backed by [`redb`].
//!
//! Stores per-connection metadata (such as registered fields or name-to-ID mappings)
//! in a shared `redb` database partitioned by [`ServiceKind`], with a typed in-memory
//! layer for zero-deserialization repeat lookups and unnamed test connections.

use std::any::Any;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use redb::{Database, ReadOnlyDatabase, ReadableDatabase, TableDefinition};
use serde::{Serialize, de::DeserializeOwned};

use crate::Error;
use crate::service::ServiceKind;
use crate::utils::cache_dir;

/// Persistent per-connection metadata cache backed by [`redb`] and an in-memory map.
///
/// Partitions entries by [`ServiceKind`] and connection name, keeping unnamed
/// connections and default test instances purely in memory.
#[derive(Debug)]
pub struct ServiceCache {
    kind: ServiceKind,
    connection: Option<String>,
    path: Option<PathBuf>,
    /// Typed in-memory layer keyed by `sub_key` -> `Arc<T>` for zero-deserialization repeat reads.
    memory: RwLock<HashMap<String, Arc<dyn Any + Send + Sync>>>,
}

impl ServiceCache {
    /// Return the table definition for this service variant.
    fn table(&self) -> TableDefinition<'static, (&'static str, &'static str), &'static [u8]> {
        TableDefinition::new(self.kind.into())
    }

    /// Create a cache for `kind` and an optional named connection.
    ///
    /// Unnamed connections and test usage remains purely in-memory.
    pub fn new(kind: ServiceKind, connection: Option<&str>) -> crate::Result<Self> {
        let path = match connection {
            #[cfg(any(test, feature = "test"))]
            Some(_) if std::env::var_os("BUGBITE_CACHE_DIR").is_none() => None,
            Some(_) => cache_dir()?.map(|dir| dir.join("cache.redb")),
            None => None,
        };

        Ok(Self {
            kind,
            connection: connection.map(ToOwned::to_owned),
            path,
            memory: RwLock::new(HashMap::new()),
        })
    }

    /// Create a cache using an explicit database file path (useful for tests).
    pub fn with_path(kind: ServiceKind, connection: Option<&str>, path: Option<PathBuf>) -> Self {
        Self {
            kind,
            connection: connection.map(ToOwned::to_owned),
            path,
            memory: RwLock::new(HashMap::new()),
        }
    }

    /// Read a cached value by `key` from memory or the service's `redb` table.
    pub fn get<T>(&self, key: &str) -> crate::Result<Option<Arc<T>>>
    where
        T: DeserializeOwned + Send + Sync + 'static,
    {
        if let Some(entry) = self.memory.read().unwrap().get(key)
            && let Ok(value) = Arc::clone(entry).downcast::<T>()
        {
            return Ok(Some(value));
        }

        let (Some(path), Some(conn)) = (&self.path, self.connection.as_deref()) else {
            return Ok(None);
        };

        if !path.exists() {
            return Ok(None);
        }

        let db = open_db_read(path)?;
        let read_txn = db
            .begin_read()
            .map_err(|e| Error::IO(format!("failed reading cache: {e}")))?;
        let Ok(table) = read_txn.open_table(self.table()) else {
            return Ok(None);
        };

        let Some(guard) = table
            .get_owned((conn, key))
            .map_err(|e| Error::IO(format!("failed querying cache: {e}")))?
        else {
            return Ok(None);
        };

        let value: T = serde_json::from_slice(guard.value())
            .map_err(|e| Error::InvalidValue(format!("invalid cache entry: {e}")))?;
        let arc = Arc::new(value);
        self.memory.write().unwrap().insert(
            key.to_string(),
            Arc::clone(&arc) as Arc<dyn Any + Send + Sync>,
        );
        Ok(Some(arc))
    }

    /// Store a value under `key` in memory and the service's `redb` table.
    pub fn set<T>(&self, key: &str, value: T) -> crate::Result<Arc<T>>
    where
        T: Serialize + Send + Sync + 'static,
    {
        let bytes = serde_json::to_vec(&value)
            .map_err(|e| Error::InvalidValue(format!("failed serializing cache entry: {e}")))?;
        let arc = Arc::new(value);

        self.memory.write().unwrap().insert(
            key.to_string(),
            Arc::clone(&arc) as Arc<dyn Any + Send + Sync>,
        );

        let (Some(path), Some(conn)) = (&self.path, self.connection.as_deref()) else {
            return Ok(arc);
        };

        let db = open_db_write(path)?;
        let write_txn = db
            .begin_write()
            .map_err(|e| Error::IO(format!("failed writing cache: {e}")))?;
        {
            let mut table = write_txn
                .open_table(self.table())
                .map_err(|e| Error::IO(format!("failed opening cache table: {e}")))?;
            table
                .insert((conn, key), bytes.as_slice())
                .map_err(|e| Error::IO(format!("failed updating cache: {e}")))?;
        }
        write_txn
            .commit()
            .map_err(|e| Error::IO(format!("failed committing cache: {e}")))?;

        Ok(arc)
    }

    /// Return cached data for `key` or populate it asynchronously via `fetch`.
    pub async fn get_or_fetch<T, F, Fut>(&self, key: &str, fetch: F) -> crate::Result<Arc<T>>
    where
        T: Serialize + DeserializeOwned + Send + Sync + 'static,
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = crate::Result<T>>,
    {
        if let Some(cached) = self.get(key)? {
            return Ok(cached);
        }

        let fresh = fetch().await?;
        self.set(key, fresh)
    }

    /// Clear all cached keys for this connection inside the service's table.
    pub fn clear(&self) -> crate::Result<()> {
        self.memory.write().unwrap().clear();

        let (Some(path), Some(conn)) = (&self.path, self.connection.as_deref()) else {
            return Ok(());
        };

        if !path.exists() {
            return Ok(());
        }

        let db = open_db_write(path)?;
        let write_txn = db
            .begin_write()
            .map_err(|e| Error::IO(format!("failed writing cache: {e}")))?;
        {
            if let Ok(mut table) = write_txn.open_table(self.table()) {
                let range = (conn, "")..=(conn, "\u{10ffff}");
                table
                    .retain_in(range, |_, _| false)
                    .map_err(|e| Error::IO(format!("failed clearing cache: {e}")))?;
            }
        }
        write_txn
            .commit()
            .map_err(|e| Error::IO(format!("failed committing cache: {e}")))?;

        Ok(())
    }
}

/// Open an existing `redb` database at `path` in read-only mode.
///
/// # Errors
///
/// Returns [`Error::IO`] if opening the database fails.
fn open_db_read(path: &Path) -> crate::Result<ReadOnlyDatabase> {
    ReadOnlyDatabase::open(path).map_err(|e| Error::IO(format!("failed opening cache db: {e}")))
}

/// Open or create the `redb` database at `path` for writing, creating parent directories if needed.
///
/// # Errors
///
/// Returns [`Error::IO`] if creating parent directories or opening the database fails.
fn open_db_write(path: &Path) -> crate::Result<Database> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| Error::IO(format!("failed creating cache dir: {e}")))?;
    }
    Database::create(path).map_err(|e| Error::IO(format!("failed opening cache db: {e}")))
}
