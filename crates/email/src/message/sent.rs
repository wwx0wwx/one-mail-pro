/*
 * SPDX-FileCopyrightText: 2020 OnemailPro
 *
 * SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-SEL
 */

use crate::{
    cache::{MessageCacheFetch, email::MessageCacheAccess},
    message::{
        ingest::{EmailIngest, IngestEmail, IngestSource, IngestedEmail},
        messagedata::{EmailMessageData, MessageData},
    },
};
use common::{
    KV_LOCK_SENT_COPY, KV_PENDING_SENT_COPY, KV_SAVED_SENT_COPY, Server, auth::BuildAccessToken,
};
use mail_parser::MessageParser;
use registry::schema::enums::StorageQuota;
use std::{
    future::Future,
    time::{Duration, Instant},
};
use store::{
    IterateParams, Subspace, ValueKey,
    write::{AnyClass, AnyKey, BatchBuilder, ValueClass, serialize::RawValue},
};
use trc::AddContext;
use types::{blob_hash::BlobHash, keyword::Keyword};

const PENDING_HEADER_LEN: usize = 8 + 8;
const SENT_COPY_LOCK_SECS: u64 = 30;
const SENT_COPY_LOCK_WAIT: Duration = Duration::from_secs(5);

fn pending_key(account_id: u32, mailbox_id: u32, message: &[u8]) -> Vec<u8> {
    let mut key = Vec::with_capacity(1 + 8 + 32);
    key.push(KV_PENDING_SENT_COPY);
    key.extend_from_slice(&account_id.to_be_bytes());
    key.extend_from_slice(&mailbox_id.to_be_bytes());
    key.extend_from_slice(BlobHash::generate(message).as_slice());
    key
}

fn saved_key(account_id: u32, mailbox_id: u32, message: &[u8]) -> Vec<u8> {
    let mut key = Vec::with_capacity(1 + 8 + 32);
    key.push(KV_SAVED_SENT_COPY);
    key.extend_from_slice(&account_id.to_be_bytes());
    key.extend_from_slice(&mailbox_id.to_be_bytes());
    key.extend_from_slice(BlobHash::generate(message).as_slice());
    key
}

fn pending_class(key: Vec<u8>) -> ValueClass {
    ValueClass::Any(AnyClass {
        subspace: Subspace::System,
        key,
    })
}

struct PendingSentCopy {
    key: Vec<u8>,
    account_id: u32,
    mailbox_id: u32,
    session_id: u64,
    message: Vec<u8>,
}

fn decode_pending(key: &[u8], value: &[u8]) -> Option<PendingSentCopy> {
    let (account_id, mailbox_id) =
        if key.first() == Some(&KV_PENDING_SENT_COPY) && key.len() >= 1 + 8 + 32 {
            (
                u32::from_be_bytes(key.get(1..5)?.try_into().ok()?),
                u32::from_be_bytes(key.get(5..9)?.try_into().ok()?),
            )
        } else if key.len() == 8 + 32 {
            (
                u32::from_be_bytes(key.get(0..4)?.try_into().ok()?),
                u32::from_be_bytes(key.get(4..8)?.try_into().ok()?),
            )
        } else {
            return None;
        };
    let session_id = u64::from_be_bytes(value.get(..8)?.try_into().ok()?);
    let message_len =
        usize::try_from(u64::from_be_bytes(value.get(8..16)?.try_into().ok()?)).ok()?;
    let end = 16usize.checked_add(message_len)?;
    if end != value.len() {
        return None;
    }
    let message = value.get(16..end)?;
    let expected_hash = if key.first() == Some(&KV_PENDING_SENT_COPY) {
        key.get(9..)?
    } else {
        key.get(8..)?
    };
    if expected_hash != BlobHash::generate(message).as_slice() {
        return None;
    }
    Some(PendingSentCopy {
        key: key.to_vec(),
        account_id,
        mailbox_id,
        session_id,
        message: message.to_vec(),
    })
}

pub trait SentCopy: Sync {
    fn lock_sent_copy(&self, account_id: u32) -> impl Future<Output = trc::Result<bool>> + Send;

    fn unlock_sent_copy(&self, account_id: u32) -> impl Future<Output = trc::Result<()>> + Send;

    fn check_sent_copy_quota(
        &self,
        account_id: u32,
        message_len: usize,
    ) -> impl Future<Output = trc::Result<()>> + Send;

    fn persist_sent_copy(
        &self,
        account_id: u32,
        mailbox_id: u32,
        session_id: u64,
        message: &[u8],
    ) -> impl Future<Output = trc::Result<()>> + Send;

    fn complete_sent_copy(
        &self,
        account_id: u32,
        mailbox_id: u32,
        message: &[u8],
    ) -> impl Future<Output = trc::Result<()>> + Send;

    fn find_sent_copy(
        &self,
        account_id: u32,
        mailbox_id: u32,
        message: &[u8],
    ) -> impl Future<Output = trc::Result<Option<IngestedEmail>>> + Send;

    fn repair_pending_sent_copies(&self) -> impl Future<Output = trc::Result<usize>> + Send;

    fn save_sent_copy(
        &self,
        account_id: u32,
        mailbox_id: u32,
        session_id: u64,
        message: &[u8],
    ) -> impl Future<Output = trc::Result<()>> + Send;
}

async fn lock_sent_copy_for(server: &Server, account_id: u32) -> trc::Result<bool> {
    let key = account_id.to_be_bytes();
    let deadline = Instant::now() + SENT_COPY_LOCK_WAIT;
    loop {
        if server
            .in_memory_store()
            .try_lock(KV_LOCK_SENT_COPY, &key, SENT_COPY_LOCK_SECS)
            .await
            .caused_by(trc::location!())?
        {
            return Ok(true);
        }
        if Instant::now() >= deadline {
            return Ok(false);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[cfg(test)]
mod pending_key_tests {
    use super::{KV_PENDING_SENT_COPY, decode_pending, pending_key};

    fn pending_value(message: &[u8]) -> Vec<u8> {
        let mut value = Vec::new();
        value.extend_from_slice(&77u64.to_be_bytes());
        value.extend_from_slice(&(message.len() as u64).to_be_bytes());
        value.extend_from_slice(message);
        value
    }

    #[test]
    fn prefixed_key_round_trips() {
        let message = b"Subject: version\r\n\r\nbody";
        let key = pending_key(9, 4, message);
        assert_eq!(key.first(), Some(&KV_PENDING_SENT_COPY));
        assert_eq!(key.len(), 1 + 8 + 32);
        let decoded = decode_pending(&key, &pending_value(message)).unwrap();
        assert_eq!(decoded.account_id, 9);
        assert_eq!(decoded.mailbox_id, 4);
        assert_eq!(decoded.session_id, 77);
        assert_eq!(decoded.message, message);
    }

    #[test]
    fn decodes_v013_unprefixed_key() {
        use types::blob_hash::BlobHash;

        let message = b"Subject: legacy\r\n\r\nbody";
        let mut key = Vec::new();
        key.extend_from_slice(&9u32.to_be_bytes());
        key.extend_from_slice(&4u32.to_be_bytes());
        key.extend_from_slice(BlobHash::generate(message).as_slice());
        assert_eq!(key.len(), 40);
        let decoded = decode_pending(&key, &pending_value(message)).unwrap();
        assert_eq!(decoded.account_id, 9);
        assert_eq!(decoded.mailbox_id, 4);
        assert_eq!(decoded.message, message);
    }
}

async fn unlock_sent_copy_for(server: &Server, account_id: u32) -> trc::Result<()> {
    let key = account_id.to_be_bytes();
    server
        .in_memory_store()
        .remove_lock(KV_LOCK_SENT_COPY, &key)
        .await
        .caused_by(trc::location!())
}

async fn saved_sent_copy_document(
    server: &Server,
    account_id: u32,
    mailbox_id: u32,
    message: &[u8],
) -> trc::Result<Option<u32>> {
    let key = ValueKey::from(pending_class(saved_key(account_id, mailbox_id, message)));
    let Some(RawValue(value)) = server
        .store()
        .get_value::<RawValue>(key)
        .await
        .caused_by(trc::location!())?
    else {
        return Ok(None);
    };
    Ok(value
        .get(..4)
        .and_then(|bytes| bytes.try_into().ok())
        .map(u32::from_be_bytes))
}

async fn sent_copy_uid(
    server: &Server,
    account_id: u32,
    document_id: u32,
    mailbox_id: u32,
) -> trc::Result<Option<(u32, u64)>> {
    if let Some(cache) = server.fresh_messages(account_id)
        && let Some(message) = cache.email_by_id(&document_id)
        && let Some(mailbox) = message
            .mailboxes()
            .iter()
            .find(|mailbox| mailbox.mailbox_id == mailbox_id)
    {
        return Ok(Some((
            mailbox.uid,
            cache
                .message_data(document_id)
                .map_or(u64::MAX, |data| data.change_id),
        )));
    }

    let mut found = None;
    let documents = vec![document_id];
    server
        .message_datas(account_id, &documents, |_, data: MessageData| {
            if let Some(mailbox) = data
                .mailboxes
                .iter()
                .find(|mailbox| mailbox.mailbox_id == mailbox_id)
            {
                found = Some((mailbox.uid, data.change_id));
                Ok(false)
            } else {
                Ok(true)
            }
        })
        .await
        .caused_by(trc::location!())?;
    Ok(found)
}

async fn mark_sent_copy(
    server: &Server,
    account_id: u32,
    mailbox_id: u32,
    message: &[u8],
    document_id: u32,
) -> trc::Result<()> {
    let mut batch = BatchBuilder::new();
    batch.set(
        pending_class(saved_key(account_id, mailbox_id, message)),
        document_id.to_be_bytes().to_vec(),
    );
    server
        .store()
        .write_batch(&mut batch)
        .await
        .caused_by(trc::location!())
        .map(|_| ())
}

async fn clear_saved_sent_copy(
    server: &Server,
    account_id: u32,
    mailbox_id: u32,
    message: &[u8],
) -> trc::Result<()> {
    let mut batch = BatchBuilder::new();
    batch.clear(pending_class(saved_key(account_id, mailbox_id, message)));
    server
        .store()
        .write_batch(&mut batch)
        .await
        .caused_by(trc::location!())
        .map(|_| ())
}

async fn clear_pending_sent_copy_key(server: &Server, key: &[u8]) -> trc::Result<()> {
    let mut batch = BatchBuilder::new();
    batch.clear(pending_class(key.to_vec()));
    server
        .store()
        .write_batch(&mut batch)
        .await
        .caused_by(trc::location!())
        .map(|_| ())
}

impl SentCopy for Server {
    async fn lock_sent_copy(&self, account_id: u32) -> trc::Result<bool> {
        lock_sent_copy_for(self, account_id).await
    }

    async fn unlock_sent_copy(&self, account_id: u32) -> trc::Result<()> {
        unlock_sent_copy_for(self, account_id).await
    }

    async fn check_sent_copy_quota(&self, account_id: u32, message_len: usize) -> trc::Result<()> {
        let account = self.account(account_id).await.caused_by(trc::location!())?;
        let used = self
            .object_count(account_id, StorageQuota::MaxEmails)
            .await
            .caused_by(trc::location!())?;
        self.assert_object_quota(&account, StorageQuota::MaxEmails, 1, || used)?;
        self.has_available_quota(&account, message_len as u64)
            .await
            .caused_by(trc::location!())
    }

    async fn persist_sent_copy(
        &self,
        account_id: u32,
        mailbox_id: u32,
        session_id: u64,
        message: &[u8],
    ) -> trc::Result<()> {
        let mut value = Vec::with_capacity(PENDING_HEADER_LEN + message.len());
        value.extend_from_slice(&session_id.to_be_bytes());
        value.extend_from_slice(&(message.len() as u64).to_be_bytes());
        value.extend_from_slice(message);
        let mut batch = BatchBuilder::new();
        batch.set(
            pending_class(pending_key(account_id, mailbox_id, message)),
            value,
        );
        self.store()
            .write_batch(&mut batch)
            .await
            .caused_by(trc::location!())
            .map(|_| ())
    }

    async fn complete_sent_copy(
        &self,
        account_id: u32,
        mailbox_id: u32,
        message: &[u8],
    ) -> trc::Result<()> {
        clear_pending_sent_copy_key(self, &pending_key(account_id, mailbox_id, message)).await
    }

    async fn find_sent_copy(
        &self,
        account_id: u32,
        mailbox_id: u32,
        message: &[u8],
    ) -> trc::Result<Option<IngestedEmail>> {
        let Some(document_id) = saved_sent_copy_document(self, account_id, mailbox_id, message)
            .await
            .caused_by(trc::location!())?
        else {
            return Ok(None);
        };
        if let Some((uid, change_id)) = sent_copy_uid(self, account_id, document_id, mailbox_id)
            .await
            .caused_by(trc::location!())?
        {
            return Ok(Some(IngestedEmail {
                document_id,
                change_id,
                imap_uids: vec![uid],
                ..Default::default()
            }));
        }
        clear_saved_sent_copy(self, account_id, mailbox_id, message)
            .await
            .caused_by(trc::location!())?;
        Ok(None)
    }

    async fn repair_pending_sent_copies(&self) -> trc::Result<usize> {
        let mut pending = Vec::new();
        let ranges = [
            (
                AnyKey {
                    subspace: Subspace::System,
                    key: vec![KV_PENDING_SENT_COPY],
                },
                AnyKey {
                    subspace: Subspace::System,
                    key: vec![KV_PENDING_SENT_COPY, u8::MAX],
                },
            ),
            (
                AnyKey {
                    subspace: Subspace::System,
                    key: vec![0],
                },
                AnyKey {
                    subspace: Subspace::System,
                    key: vec![1],
                },
            ),
        ];
        for (begin, end) in ranges {
            self.store()
                .iterate(IterateParams::new(begin, end), |key, value| {
                    if let Some(entry) = decode_pending(key, value) {
                        pending.push(entry);
                    }
                    Ok(true)
                })
                .await
                .caused_by(trc::location!())?;
        }

        let mut repaired = 0;
        let mut failed = 0;
        for entry in &pending {
            match self
                .save_sent_copy(
                    entry.account_id,
                    entry.mailbox_id,
                    entry.session_id,
                    &entry.message,
                )
                .await
            {
                Ok(()) => {
                    clear_pending_sent_copy_key(self, &entry.key)
                        .await
                        .caused_by(trc::location!())?;
                    repaired += 1;
                }
                Err(err) => {
                    failed += 1;
                    trc::error!(
                        err.span_id(entry.session_id)
                            .details("Failed to repair pending Sent copy")
                    );
                }
            }
        }
        if failed > 0 {
            trc::error!(
                trc::EventType::MessageIngest(trc::MessageIngestEvent::Error)
                    .into_err()
                    .details(format!("Pending Sent copy repair backlog: {failed}"))
            );
        }
        Ok(repaired)
    }

    async fn save_sent_copy(
        &self,
        account_id: u32,
        mailbox_id: u32,
        session_id: u64,
        message: &[u8],
    ) -> trc::Result<()> {
        if let Some(document_id) = saved_sent_copy_document(self, account_id, mailbox_id, message)
            .await
            .caused_by(trc::location!())?
            && sent_copy_uid(self, account_id, document_id, mailbox_id)
                .await
                .caused_by(trc::location!())?
                .is_some()
        {
            return Ok(());
        }
        let Some(parsed) = MessageParser::new().parse(message) else {
            return Err(
                trc::EventType::MessageIngest(trc::MessageIngestEvent::Error)
                    .into_err()
                    .details("Failed to parse copy for Sent mailbox"),
            );
        };
        let access_token = self
            .access_token(account_id)
            .await
            .caused_by(trc::location!())?
            .build();
        let ingested = self
            .email_ingest(IngestEmail {
                raw_message: message,
                blob_hash: None,
                message: Some(&parsed),
                access_token: &access_token,
                mailbox_ids: vec![mailbox_id],
                keywords: vec![Keyword::Seen],
                received_at: None,
                source: IngestSource::SentCopy {
                    train_classifier: false,
                },
                metadata: None,
                session_id,
            })
            .await
            .caused_by(trc::location!())?;
        mark_sent_copy(self, account_id, mailbox_id, message, ingested.document_id)
            .await
            .caused_by(trc::location!())
    }
}
