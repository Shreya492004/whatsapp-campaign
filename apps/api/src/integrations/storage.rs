//! File storage for uploads (logos, profile photos, template media).
//!
//! `STORAGE_MODE=memory` keeps files in the process (tests), `local` writes
//! them under `STORAGE_DIR` (development default), `s3` uses any S3-compatible
//! service (MinIO in development, S3 in production) through rust-s3.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use async_trait::async_trait;

#[async_trait]
pub trait Storage: Send + Sync {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> anyhow::Result<()>;
    async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>>;
    async fn delete(&self, key: &str) -> anyhow::Result<()>;
}

/// In-memory storage; `fail_next_put` lets tests simulate an outage.
#[derive(Clone, Default)]
pub struct MemoryStorage {
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    fail_next: Arc<Mutex<bool>>,
}

impl MemoryStorage {
    pub fn fail_next_put(&self) {
        *self.fail_next.lock().expect("storage") = true;
    }

    pub fn len(&self) -> usize {
        self.files.lock().expect("storage").len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[async_trait]
impl Storage for MemoryStorage {
    async fn put(&self, key: &str, bytes: Vec<u8>, _content_type: &str) -> anyhow::Result<()> {
        if std::mem::take(&mut *self.fail_next.lock().expect("storage")) {
            anyhow::bail!("storage unavailable (simulated)");
        }
        self.files
            .lock()
            .expect("storage")
            .insert(key.to_owned(), bytes);
        Ok(())
    }

    async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        Ok(self.files.lock().expect("storage").get(key).cloned())
    }

    async fn delete(&self, key: &str) -> anyhow::Result<()> {
        self.files.lock().expect("storage").remove(key);
        Ok(())
    }
}

/// Files on local disk. Keys are `{org}/{uuid}`, so they are safe path parts.
pub struct LocalStorage {
    root: PathBuf,
}

impl LocalStorage {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn path(&self, key: &str) -> anyhow::Result<PathBuf> {
        anyhow::ensure!(
            key.split('/')
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')),
            "bad storage key"
        );
        Ok(self.root.join(key))
    }
}

#[async_trait]
impl Storage for LocalStorage {
    async fn put(&self, key: &str, bytes: Vec<u8>, _content_type: &str) -> anyhow::Result<()> {
        let path = self.path(key)?;
        if let Some(dir) = path.parent() {
            tokio::fs::create_dir_all(dir)
                .await
                .context("creating the upload folder")?;
        }
        tokio::fs::write(&path, bytes)
            .await
            .context("writing the upload")?;
        Ok(())
    }

    async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match tokio::fs::read(self.path(key)?).await {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    async fn delete(&self, key: &str) -> anyhow::Result<()> {
        match tokio::fs::remove_file(self.path(key)?).await {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.into()),
        }
    }
}

#[derive(Debug, Clone)]
pub struct S3Settings {
    pub bucket: String,
    pub region: String,
    pub endpoint: String,
    pub access_key: String,
    pub secret_key: String,
    /// Path-style URLs (MinIO); virtual-hosted otherwise.
    pub path_style: bool,
}

pub struct S3Storage {
    bucket: Box<s3::Bucket>,
}

impl S3Storage {
    pub fn new(s: &S3Settings) -> anyhow::Result<Self> {
        let region = s3::Region::Custom {
            region: s.region.clone(),
            endpoint: s.endpoint.clone(),
        };
        let creds =
            s3::creds::Credentials::new(Some(&s.access_key), Some(&s.secret_key), None, None, None)
                .context("S3 credentials")?;
        let mut bucket = s3::Bucket::new(&s.bucket, region, creds).context("S3 bucket")?;
        if s.path_style {
            bucket = bucket.with_path_style();
        }
        Ok(Self { bucket })
    }
}

#[async_trait]
impl Storage for S3Storage {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> anyhow::Result<()> {
        self.bucket
            .put_object_with_content_type(key, &bytes, content_type)
            .await
            .context("S3 upload")?;
        Ok(())
    }

    async fn get(&self, key: &str) -> anyhow::Result<Option<Vec<u8>>> {
        match self.bucket.get_object(key).await {
            Ok(r) => Ok(Some(r.bytes().to_vec())),
            Err(s3::error::S3Error::HttpFailWithBody(404, _)) => Ok(None),
            Err(e) => Err(anyhow::Error::new(e).context("S3 download")),
        }
    }

    async fn delete(&self, key: &str) -> anyhow::Result<()> {
        match self.bucket.delete_object(key).await {
            Ok(_) | Err(s3::error::S3Error::HttpFailWithBody(404, _)) => Ok(()),
            Err(e) => Err(anyhow::Error::new(e).context("S3 delete")),
        }
    }
}
