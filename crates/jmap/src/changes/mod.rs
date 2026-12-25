/*
 * SPDX-FileCopyrightText: 2020 Stalwart Labs <hello@stalw.art>
 *
 * SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-SEL
 */

pub mod get;
pub mod page;
pub mod query;
pub mod state;

#[cfg(all(test, onemailpro_tests))]
#[rustfmt::skip]
#[path = "../../../../../onemailpro-tests/unit/jmap/src/changes/tests.rs"]
mod tests;
