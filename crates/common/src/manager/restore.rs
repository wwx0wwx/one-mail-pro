/*
 * SPDX-FileCopyrightText: 2020 OnemailPro
 *
 * SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-SEL
 */

use super::backup::{BackupFamily, BackupManifest, MAGIC_MARKER, MANIFEST_FILE, sha256_file};
use crate::{Core, DATABASE_SCHEMA_VERSION};
use lz4_flex::frame::FrameDecoder;
use registry::schema::{
    enums::TaskStoreMaintenanceType,
    structs::{Task, TaskStatus, TaskStoreMaintenance},
};
use std::{
    fs::File,
    io::{BufReader, ErrorKind, Read},
    path::{Path, PathBuf},
};
use store::write::blob_codec::BlobOpts;
use store::write::now;
use store::{
    BlobStore, IterateParams, Shape, Store, Subspace, U32_LEN,
    write::{
        AnyClass, AnyKey, BatchBuilder, ValueClass,
        key::{DeserializeBigEndian, is_node_id_key},
    },
};
use types::{collection::Collection, field::Field};
use utils::{UnwrapFailure, exit_failed, failed};

impl Core {
    pub async fn restore(&self, src: PathBuf, allow_legacy: bool) {
        // Backup the core
        let manifest = if src.is_dir() {
            match std::fs::read(src.join(MANIFEST_FILE)) {
                Ok(contents) => Some(
                    serde_json::from_slice::<BackupManifest>(&contents)
                        .failed("Failed to parse backup manifest"),
                ),
                Err(err) if err.kind() == ErrorKind::NotFound => None,
                Err(err) => failed(&format!(
                    "Failed to read backup manifest {}: {err}",
                    src.join(MANIFEST_FILE).display()
                )),
            }
        } else {
            None
        };
        if let Some(manifest) = &manifest {
            validate_manifest(&src, manifest).unwrap_or_else(|message| failed(&message));
        } else if src.is_dir() {
            if !allow_legacy {
                failed(&format!(
                    "Backup manifest {} is missing. Re-export with this version or pass \
                     --allow-legacy-import to import a legacy backup.",
                    MANIFEST_FILE
                ));
            }
            let missing = missing_legacy_files(&src);
            if !missing.is_empty() {
                eprintln!("Legacy backup is incomplete; missing required data files:");
                for name in missing {
                    eprintln!("  {name}");
                }
                exit_failed();
            }
            eprintln!(
                "Legacy backup without {}, using explicit compatibility mode.",
                MANIFEST_FILE
            );
        } else if !allow_legacy {
            failed(
                "A single store dump requires --allow-legacy-import. Prefer a directory backup \
                 containing backup_manifest.json.",
            );
        }

        let paths = if let Some(manifest) = manifest {
            manifest
                .files
                .into_iter()
                .map(|file| src.join(file.name))
                .collect()
        } else if src.is_dir() {
            let mut paths = Vec::new();
            for entry in std::fs::read_dir(&src).failed("Failed to read directory") {
                let entry = entry.failed("Failed to read entry");
                let path = entry.path();
                if path.is_file() && path.file_name() != Some(MANIFEST_FILE.as_ref()) {
                    paths.push(path);
                }
            }
            paths
        } else {
            vec![src]
        };

        let mut conflicts = Vec::new();
        for path in &paths {
            let subspace = KeyValueReader::new(path).subspace;
            if subspace_has_data(&self.storage.data, subspace).await {
                conflicts.push(path.clone());
            }
        }

        if !conflicts.is_empty() {
            eprintln!(
                "Cannot import: the target database already contains data in the key ranges being \
                 imported. This usually means OnemailPro was started before the import ran, which \
                 can create duplicate entries. Import into a fresh, empty database and do not \
                 start OnemailPro before importing. Conflicting dumps:"
            );
            for path in conflicts {
                eprintln!("  {}", path.display());
            }
            exit_failed();
        }

        let mut tasks = Vec::new();
        for path in paths {
            let storage = self.storage.clone();
            let blob_store = self.storage.blob.clone();
            let blob_opts = self.blob.email.clone();
            tasks.push(tokio::spawn(async move {
                restore_file(storage.data, blob_store, blob_opts, &path).await;
            }));
        }

        for task in tasks {
            task.await.failed("Failed to wait for task");
        }

        let mut batch = BatchBuilder::new();
        batch.schedule_task(Task::StoreMaintenance(TaskStoreMaintenance {
            maintenance_type: TaskStoreMaintenanceType::ReindexAccounts,
            status: TaskStatus::at(now() as i64),
            shard_index: None,
        }));
        self.storage
            .data
            .write_batch(&mut batch)
            .await
            .failed("Failed to schedule search index rebuild");
    }
}

fn missing_legacy_files(root: &Path) -> Vec<String> {
    Subspace::ALL
        .iter()
        .filter(|subspace| subspace.family().is_some())
        .map(|subspace| format!("subspace_{}", subspace.name()))
        .filter(|name| !root.join(name).is_file())
        .collect()
}

fn validate_manifest(root: &Path, manifest: &BackupManifest) -> Result<(), String> {
    if manifest.version != 1 {
        return Err(format!(
            "Unsupported backup manifest version: {}",
            manifest.version
        ));
    }
    if manifest.schema_version != DATABASE_SCHEMA_VERSION {
        return Err(format!(
            "Invalid database schema version in backup manifest: Expected {}, found {}",
            DATABASE_SCHEMA_VERSION, manifest.schema_version
        ));
    }

    let mut listed = std::collections::HashSet::new();
    for file in &manifest.files {
        let path = Path::new(&file.name);
        if path.file_name() != Some(file.name.as_ref()) || !listed.insert(file.name.as_str()) {
            return Err(format!(
                "Invalid or duplicate backup file name: {}",
                file.name
            ));
        }
        let path = root.join(path);
        let (size, checksum) = sha256_file(&path)
            .map_err(|err| format!("Backup is incomplete: missing {} ({err})", path.display()))?;
        if size != file.size {
            return Err(format!(
                "Backup file size mismatch for {}: expected {}, found {}",
                file.name, file.size, size
            ));
        }
        if checksum != file.sha256 {
            return Err(format!(
                "Backup file checksum mismatch for {}: expected {}, found {}",
                file.name, file.sha256, checksum
            ));
        }
    }
    if manifest.complete {
        for subspace in Subspace::ALL
            .iter()
            .filter(|subspace| subspace.family().is_some())
        {
            let name = format!("subspace_{}", subspace.name());
            if !listed.contains(name.as_str()) {
                return Err(format!(
                    "Backup is incomplete: manifest does not list {name}"
                ));
            }
        }
    }
    Ok(())
}

async fn subspace_has_data(store: &Store, subspace: Subspace) -> bool {
    let mut has_data = false;
    store
        .iterate(
            IterateParams::new(
                AnyKey {
                    subspace,
                    key: vec![0u8],
                },
                AnyKey {
                    subspace,
                    key: vec![u8::MAX; 32],
                },
            )
            .no_values()
            .expect_rows(2),
            |key, _| {
                if subspace == Subspace::System && is_node_id_key(key) {
                    Ok(true)
                } else {
                    has_data = true;
                    Ok(false)
                }
            },
        )
        .await
        .failed("Failed to inspect target database");
    has_data
}

async fn restore_file(store: Store, blob_store: BlobStore, blob_opts: BlobOpts, path: &Path) {
    println!("Importing database dump from {}.", path.to_str().unwrap());

    let mut reader = KeyValueReader::new(path);
    let mut batch = BatchBuilder::new();

    match reader.subspace {
        Subspace::Blobs => {
            while let Some((key, value)) = reader.next() {
                blob_store
                    .put_blob(&key, &value, &blob_opts)
                    .await
                    .failed("Failed to write blob");
            }
        }
        subspace if matches!(subspace.shape(), Shape::Counter) => {
            while let Some((key, value)) = reader.next() {
                batch.add(
                    ValueClass::Any(AnyClass {
                        subspace: reader.subspace,
                        key,
                    }),
                    u64::from_le_bytes(
                        value
                            .try_into()
                            .expect("Failed to deserialize counter/quota"),
                    ) as i64,
                );
                if batch.is_large_batch() {
                    store
                        .write_batch(&mut batch)
                        .await
                        .failed("Failed to write batch");
                    batch = BatchBuilder::new();
                }
            }
        }
        Subspace::Indexes => {
            while let Some((key, _)) = reader.next() {
                let account_id = key
                    .as_slice()
                    .deserialize_be_u32(0)
                    .failed("Failed to deserialize account ID");
                let collection = *key.get(U32_LEN).failed("Missing collection byte");
                let field = *key.get(U32_LEN + 1).failed("Missing field byte");
                let value = key
                    .get(U32_LEN + 2..key.len() - U32_LEN)
                    .failed("Missing index key")
                    .to_vec();
                let document_id = key
                    .as_slice()
                    .deserialize_be_u32(key.len() - U32_LEN)
                    .failed("Failed to deserialize document ID");

                batch
                    .with_account_id(account_id)
                    .with_collection(Collection::from(collection))
                    .with_document(document_id)
                    .index(Field::new(field), value);

                if batch.is_large_batch() {
                    store
                        .write_batch(&mut batch)
                        .await
                        .failed("Failed to write batch");
                    batch = BatchBuilder::new();
                }
            }
        }
        _ => {
            while let Some((key, value)) = reader.next() {
                batch.set(
                    ValueClass::Any(AnyClass {
                        subspace: reader.subspace,
                        key,
                    }),
                    value,
                );
                if batch.is_large_batch() {
                    store
                        .write_batch(&mut batch)
                        .await
                        .failed("Failed to write batch");
                    batch = BatchBuilder::new();
                }
            }
        }
    }

    if !batch.is_empty() {
        store
            .write_batch(&mut batch)
            .await
            .failed("Failed to write batch");
    }
}

struct KeyValueReader {
    subspace: Subspace,
    file: FrameDecoder<BufReader<File>>,
}

impl KeyValueReader {
    fn new(path: &Path) -> Self {
        let mut file = FrameDecoder::new(BufReader::new(
            File::open(path).failed("Failed to open file"),
        ));
        let mut buf = [0u8; 1];
        file.read_exact(&mut buf)
            .failed(&format!("Failed to read magic marker from {path:?}"));

        if buf[0] != MAGIC_MARKER {
            failed(&format!("Invalid magic marker in {path:?}"));
        }

        file.read_exact(&mut buf)
            .failed(&format!("Failed to read subspace from {path:?}"));
        let subspace = Subspace::try_from_byte(buf[0])
            .unwrap_or_else(|| failed(&format!("Unknown subspace in {path:?}")));

        let mut buf = [0u8; 4];
        file.read_exact(&mut buf)
            .failed(&format!("Failed to read version from {path:?}"));
        let version = u32::from_le_bytes(buf);

        if version != DATABASE_SCHEMA_VERSION {
            failed(&format!(
                "Invalid database schema version in {path:?}: Expected {DATABASE_SCHEMA_VERSION}, found {version}"
            ));
        }

        Self { file, subspace }
    }

    fn next(&mut self) -> Option<(Vec<u8>, Vec<u8>)> {
        let size = self.read_size()?;

        let mut key = vec![0; size as usize];
        self.file
            .read_exact(&mut key)
            .failed("Failed to read bytes");
        let value = self.expect_sized_bytes();

        Some((key, value))
    }

    fn read_size(&mut self) -> Option<u32> {
        let mut result = 0;
        let mut buf = [0u8; 1];

        for shift in [0, 7, 14, 21, 28] {
            if let Err(err) = self.file.read_exact(&mut buf) {
                if err.kind() == ErrorKind::UnexpectedEof {
                    return None;
                } else {
                    failed(&format!("Failed to read file: {err:?}"));
                }
            }

            let byte = buf[0];
            if (byte & 0x80) == 0 {
                result |= (byte as u32) << shift;
                return Some(result);
            } else {
                result |= ((byte & 0x7F) as u32) << shift;
            }
        }

        failed("Invalid leb128 sequence")
    }

    fn expect_sized_bytes(&mut self) -> Vec<u8> {
        let len = self.read_size().failed("Missing leb128 value sequence") as usize;
        let mut bytes = vec![0; len];
        self.file
            .read_exact(&mut bytes)
            .failed("Failed to read bytes");
        bytes
    }
}

#[cfg(test)]
mod manifest_tests {
    use super::{missing_legacy_files, validate_manifest};
    use crate::{
        DATABASE_SCHEMA_VERSION,
        manager::backup::{BackupFamily, BackupManifest, BackupManifestFile, sha256_hex},
    };
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQUENCE: AtomicU64 = AtomicU64::new(0);

    fn manifest(contents: &[u8]) -> BackupManifest {
        BackupManifest {
            version: 1,
            schema_version: DATABASE_SCHEMA_VERSION,
            complete: false,
            files: vec![BackupManifestFile {
                name: "subspace_t".into(),
                size: contents.len() as u64,
                sha256: sha256_hex(contents),
            }],
            rebuild_indexes: Vec::new(),
        }
    }

    #[test]
    fn rejects_a_missing_or_changed_file() {
        let directory = std::env::temp_dir().join(format!(
            "onemailpro-manifest-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("subspace_t");
        std::fs::write(&path, b"blob").unwrap();
        let manifest = manifest(b"blob");
        assert!(validate_manifest(&directory, &manifest).is_ok());

        std::fs::remove_file(&path).unwrap();
        assert!(
            validate_manifest(&directory, &manifest)
                .unwrap_err()
                .contains("incomplete")
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn legacy_preflight_detects_a_missing_blob_subspace() {
        let directory = std::env::temp_dir().join(format!(
            "onemailpro-restore-legacy-{}-{}",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&directory).unwrap();
        for subspace in store::Subspace::ALL
            .iter()
            .filter(|subspace| subspace.family().is_some())
        {
            if *subspace != store::Subspace::Blobs {
                std::fs::write(directory.join(format!("subspace_{}", subspace.name())), [])
                    .unwrap();
            }
        }
        let missing = missing_legacy_files(&directory);
        assert_eq!(
            missing,
            vec![format!("subspace_{}", store::Subspace::Blobs.name())]
        );
        std::fs::remove_dir_all(directory).unwrap();
    }
}
