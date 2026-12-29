/*
 * SPDX-FileCopyrightText: 2020 OnemailPro
 *
 * SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-SEL
 */

use crate::{RegistryStore, RegistryStoreInner, Store};
use registry::schema::structs::{DataStore, FoundationDbCluster, FoundationDbClusterFile};
use serde::{Deserialize, de::IgnoredAny};
use std::{
    io,
    net::IpAddr,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use tokio::{fs::OpenOptions, io::AsyncWriteExt};
use utils::snowflake::SnowflakeIdGenerator;

#[cfg(unix)]
use std::{fs::Permissions, os::unix::fs::PermissionsExt};

#[cfg(unix)]
const DATA_STORE_FILE_MODE: u32 = 0o600;

#[derive(Deserialize)]
struct LegacyFoundationDbStore {
    #[serde(rename = "clusterFile")]
    cluster_file: Option<String>,
    cluster: Option<IgnoredAny>,
}

pub(crate) enum RegistryInit {
    Ok(Box<DataStore>),
    Err(String),
    Bootstrap,
}

impl RegistryStoreInner {
    pub(crate) fn new(local_path: PathBuf) -> Self {
        let env_hostname = std::env::var("ONEMAILPRO_HOSTNAME")
            .ok()
            .filter(|h| !h.is_empty())
            .unwrap_or_else(|| {
                let host = gethostname::gethostname();
                let host = host.to_string_lossy();
                if host.parse::<IpAddr>().is_err() {
                    host.to_lowercase()
                } else {
                    "localhost".to_string()
                }
            });

        Self {
            local_path,
            store: Store::None,
            id_generator: SnowflakeIdGenerator::new(),
            process_nonce: rand::random(),
            node_id: 0,
            env_recovery_mode: std::env::var("ONEMAILPRO_RECOVERY_MODE")
                .ok()
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            env_update_role_permissions: std::env::var("ONEMAILPRO_UPDATE_ROLE_PERMISSIONS")
                .ok()
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(false),
            env_recovery_admin: std::env::var("ONEMAILPRO_RECOVERY_ADMIN")
                .ok()
                .and_then(|v| {
                    v.split_once(':')
                        .map(|(a, p)| (a.trim().to_string(), p.trim().to_string()))
                })
                .filter(|(a, p)| !a.is_empty() && !p.is_empty()),
            env_cluster_role: std::env::var("ONEMAILPRO_ROLE")
                .ok()
                .filter(|r| !r.is_empty()),
            env_push_shard_id: std::env::var("ONEMAILPRO_PUSH_SHARD")
                .ok()
                .and_then(|id| id.parse::<u32>().ok().and_then(|v| v.checked_sub(1)))
                .unwrap_or(0),
            env_public_url: std::env::var("ONEMAILPRO_PUBLIC_URL")
                .ok()
                .map(|v| v.trim().trim_end_matches('/').to_string())
                .filter(|u| !u.is_empty())
                .or_else(|| {
                    std::env::var("ONEMAILPRO_HTTPS_PORT").ok().and_then(|p| {
                        p.parse::<u16>()
                            .ok()
                            .map(|port| format!("https://{}:{}", env_hostname, port))
                    })
                }),
            env_hostname,
        }
    }

    pub(crate) async fn read_data_store(&self) -> RegistryInit {
        let primary = read_data_store_file(&self.local_path).await;
        if matches!(primary, RegistryInit::Ok(_)) {
            return primary;
        }
        match read_data_store_file(&backup_path(&self.local_path)).await {
            RegistryInit::Ok(data_store) => RegistryInit::Ok(data_store),
            RegistryInit::Bootstrap => primary,
            RegistryInit::Err(_) => primary,
        }
    }
}

async fn read_data_store_file(path: &Path) -> RegistryInit {
    match tokio::fs::read_to_string(path).await {
        Ok(contents) => match parse_data_store(&contents) {
            Ok(data_store) => RegistryInit::Ok(Box::new(data_store)),
            Err(err) => RegistryInit::Err(format!(
                "Failed to parse data store settings at {}: {}",
                path.display(),
                err
            )),
        },
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => RegistryInit::Bootstrap,
        Err(err) => RegistryInit::Err(format!(
            "Failed to read data store settings at {}: {}",
            path.display(),
            err
        )),
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let mut backup = path.as_os_str().to_owned();
    backup.push(".bak");
    PathBuf::from(backup)
}

static TEMP_FILE_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn temp_path_for(path: &Path) -> PathBuf {
    let sequence = TEMP_FILE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let file_name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(
        ".{file_name}.tmp.{}.{sequence}",
        std::process::id()
    ))
}

async fn sync_parent(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    if let Some(parent) = path.parent() {
        OpenOptions::new()
            .read(true)
            .open(parent)
            .await?
            .sync_all()
            .await?;
    }
    Ok(())
}

async fn write_file_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let temp_path = temp_path_for(path);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(DATA_STORE_FILE_MODE);
    let result = async {
        let mut file = options.open(&temp_path).await?;
        #[cfg(unix)]
        file.set_permissions(Permissions::from_mode(DATA_STORE_FILE_MODE))
            .await?;
        file.write_all(contents).await?;
        file.sync_all().await?;
        drop(file);
        tokio::fs::rename(&temp_path, path).await?;
        sync_parent(path).await
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&temp_path).await;
    }
    result
}

async fn write_data_store_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let temp_path = temp_path_for(path);
    let backup_path = backup_path(path);

    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    options.mode(DATA_STORE_FILE_MODE);
    let result = async {
        let mut file = options.open(&temp_path).await?;
        #[cfg(unix)]
        file.set_permissions(Permissions::from_mode(DATA_STORE_FILE_MODE))
            .await?;
        file.write_all(contents).await?;
        file.sync_all().await?;
        drop(file);

        if tokio::fs::try_exists(path).await? {
            let current = tokio::fs::read(path).await?;
            if std::str::from_utf8(&current)
                .ok()
                .and_then(|contents| parse_data_store(contents).ok())
                .is_some()
            {
                write_file_atomic(&backup_path, &current).await?;
            }
        }

        tokio::fs::rename(&temp_path, path).await?;
        sync_parent(path).await?;
        Ok(())
    }
    .await;
    if result.is_err() {
        let _ = tokio::fs::remove_file(&temp_path).await;
    }
    result
}

fn parse_data_store(contents: &str) -> Result<DataStore, String> {
    let mut data_store =
        serde_json::from_str::<DataStore>(contents).map_err(|err| err.to_string())?;
    if let DataStore::FoundationDb(store) = &mut data_store
        && let Ok(LegacyFoundationDbStore {
            cluster_file: Some(path),
            cluster: None,
        }) = serde_json::from_str(contents)
        && !path.trim().is_empty()
    {
        store.cluster = FoundationDbCluster::File(FoundationDbClusterFile { path: Some(path) });
    }
    Ok(data_store)
}

impl RegistryStore {
    pub async fn write_data_store(&self, data_store: &DataStore) -> trc::Result<()> {
        let json_text = serde_json::to_string(data_store).map_err(|err| {
            trc::EventType::Registry(trc::RegistryEvent::LocalWriteError)
                .into_err()
                .caused_by(trc::location!())
                .reason(err)
        })?;
        let write_error = |err: io::Error| {
            trc::EventType::Registry(trc::RegistryEvent::LocalWriteError)
                .into_err()
                .caused_by(trc::location!())
                .reason(err)
        };
        write_data_store_atomic(&self.0.local_path, json_text.as_bytes())
            .await
            .map_err(write_error)
    }
}

#[cfg(test)]
mod atomic_write_tests {
    use super::{
        DataStore, RegistryInit, RegistryStoreInner, backup_path, write_data_store_atomic,
    };

    #[tokio::test]
    async fn atomically_replaces_and_keeps_the_previous_settings() {
        let directory = std::env::temp_dir().join(format!(
            "onemailpro-config-{}-{}",
            std::process::id(),
            super::TEMP_FILE_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        tokio::fs::create_dir_all(&directory).await.unwrap();
        let path = directory.join("data_store.json");
        let first = serde_json::to_vec(&DataStore::default()).unwrap();
        let second = serde_json::to_vec_pretty(&DataStore::default()).unwrap();
        tokio::fs::write(&path, &first).await.unwrap();

        write_data_store_atomic(&path, &second).await.unwrap();

        assert_eq!(tokio::fs::read(&path).await.unwrap(), second);
        assert_eq!(tokio::fs::read(backup_path(&path)).await.unwrap(), first);
        tokio::fs::remove_dir_all(directory).await.unwrap();
    }

    #[tokio::test]
    async fn falls_back_to_the_previous_valid_settings() {
        let directory = std::env::temp_dir().join(format!(
            "onemailpro-config-{}-{}",
            std::process::id(),
            super::TEMP_FILE_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        tokio::fs::create_dir_all(&directory).await.unwrap();
        let path = directory.join("data_store.json");
        let previous = path.with_extension("json.bak");
        tokio::fs::write(&path, b"{broken").await.unwrap();
        tokio::fs::write(
            &previous,
            serde_json::to_vec(&DataStore::default()).unwrap(),
        )
        .await
        .unwrap();

        let inner = RegistryStoreInner::new(path);
        assert!(matches!(inner.read_data_store().await, RegistryInit::Ok(_)));
        tokio::fs::remove_dir_all(directory).await.unwrap();
    }

    #[tokio::test]
    async fn saving_after_fallback_keeps_the_last_valid_backup() {
        let directory = std::env::temp_dir().join(format!(
            "onemailpro-config-{}-{}",
            std::process::id(),
            super::TEMP_FILE_SEQUENCE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        tokio::fs::create_dir_all(&directory).await.unwrap();
        let path = directory.join("data_store.json");
        let previous = backup_path(&path);
        let old_valid = serde_json::to_vec(&DataStore::default()).unwrap();
        let new_valid = serde_json::to_vec_pretty(&DataStore::default()).unwrap();
        tokio::fs::write(&path, b"{broken").await.unwrap();
        tokio::fs::write(&previous, &old_valid).await.unwrap();

        let inner = RegistryStoreInner::new(path.clone());
        assert!(matches!(inner.read_data_store().await, RegistryInit::Ok(_)));

        write_data_store_atomic(&path, &new_valid).await.unwrap();
        assert_eq!(tokio::fs::read(&previous).await.unwrap(), old_valid);

        tokio::fs::write(&path, b"{broken again").await.unwrap();
        assert!(matches!(inner.read_data_store().await, RegistryInit::Ok(_)));

        write_data_store_atomic(&path, &old_valid).await.unwrap();
        assert_eq!(tokio::fs::read(&previous).await.unwrap(), old_valid);
        tokio::fs::remove_dir_all(directory).await.unwrap();
    }
}

#[cfg(all(test, onemailpro_tests))]
#[rustfmt::skip]
#[path = "../../../../../onemailpro-tests/unit/store/src/registry/local/tests.rs"]
mod tests;
