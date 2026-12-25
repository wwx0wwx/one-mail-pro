/*
 * SPDX-FileCopyrightText: 2020 Stalwart Labs <hello@stalw.art>
 *
 * SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-SEL
 */

#![warn(clippy::large_futures)]

pub mod core;
pub mod op;

static SERVER_GREETING: &str = "OnemailPro ManageSieve at your service.";

#[cfg(all(test, onemailpro_tests))]
#[rustfmt::skip]
#[path = "../../../../onemailpro-tests/unit/managesieve/src/tests.rs"]
mod tests;
