/*
 * SPDX-FileCopyrightText: 2020 OnemailPro
 *
 * SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-SEL
 */

use crate::message::ingest::{EmailIngest, IngestEmail, IngestSource};
use common::{KV_PENDING_SENT_COPY, Server, auth::BuildAccessToken};
use mail_parser::MessageParser;
use registry::schema::enums::StorageQuota;
use store::{
    IterateParams, Subspace,
    write::{AnyClass, AnyKey, BatchBuilder, ValueClass},
};
use trc::AddContext;
use types::{blob_hash::BlobHash, keyword::Keyword};

const PENDING_HEADER_LEN: usize = 8 + 8;

fn pending_key(account_id: u32, mailbox_id: u32, message: &[u8]) -> Vec<u8> {
    let mut key = Vec::with_capacity(8 + 32);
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

pub trait SentCopy: Sync {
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

    fn repair_pending_sent_copies(&self) -> impl Future<Output = trc::Result<usize>> + Send;

    fn save_sent_copy(
        &self,
        account_id: u32,
        mailbox_id: u32,
        session_id: u64,
        message: &[u8],
    ) -> impl Future<Output = trc::Result<()>> + Send;
}

impl SentCopy for Server {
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
        let mut batch = BatchBuilder::new();
        batch.clear(pending_class(pending_key(account_id, mailbox_id, message)));
        self.store()
            .write_batch(&mut batch)
            .await
            .caused_by(trc::location!())
            .map(|_| ())
    }

    async fn repair_pending_sent_copies(&self) -> trc::Result<usize> {
        let begin = AnyKey {
            subspace: Subspace::System,
            key: vec![KV_PENDING_SENT_COPY],
        };
        let end = AnyKey {
            subspace: Subspace::System,
            key: vec![KV_PENDING_SENT_COPY, u8::MAX],
        };
        let mut pending = Vec::new();
        self.store()
            .iterate(IterateParams::new(begin, end), |key, value| {
                pending.push((key.to_vec(), value.to_vec()));
                Ok(true)
            })
            .await
            .caused_by(trc::location!())?;

        let mut repaired = 0;
        for (key, value) in pending {
            let Some(account_id) = key
                .get(1..5)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u32::from_be_bytes)
            else {
                continue;
            };
            let Some(mailbox_id) = key
                .get(5..9)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u32::from_be_bytes)
            else {
                continue;
            };
            let Some(session_id) = value
                .get(..8)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u64::from_be_bytes)
            else {
                continue;
            };
            let Some(message_len) = value
                .get(8..16)
                .and_then(|bytes| bytes.try_into().ok())
                .map(u64::from_be_bytes)
                .map(|len| len as usize)
            else {
                continue;
            };
            let Some(message) = 16usize
                .checked_add(message_len)
                .and_then(|end| value.get(16..end))
            else {
                continue;
            };
            match self
                .save_sent_copy(account_id, mailbox_id, session_id, message)
                .await
            {
                Ok(()) => {
                    self.complete_sent_copy(account_id, mailbox_id, message)
                        .await?;
                    repaired += 1;
                }
                Err(err) => {
                    trc::error!(
                        err.span_id(session_id)
                            .details("Failed to repair pending Sent copy")
                    );
                }
            }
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
        self.email_ingest(IngestEmail {
            raw_message: message,
            blob_hash: None,
            message: Some(&parsed),
            access_token: &access_token,
            mailbox_ids: vec![mailbox_id],
            keywords: vec![Keyword::Seen],
            received_at: None,
            source: IngestSource::Imap {
                train_classifier: false,
            },
            metadata: None,
            session_id,
        })
        .await
        .caused_by(trc::location!())
        .map(|_| ())
    }
}
