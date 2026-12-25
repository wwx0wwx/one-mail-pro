<p align="center">
    <a href="https://github.com/wwx0wwx/one-mail-pro">
    <img src="./img/logo.svg" height="120" alt="OnemailPro">
    </a>
</p>

<h3 align="center">
  All-in-one mail & collaboration server with every Enterprise feature unlocked <br/>
  (IMAP, JMAP, SMTP, CalDAV, CardDAV, WebDAV, Microsoft Exchange)
</h3>

<br>

<p align="center">
  <a href="https://github.com/wwx0wwx/one-mail-pro/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/wwx0wwx/one-mail-pro/ci.yml?style=flat-square" alt="continuous integration"></a>
  &nbsp;
  <a href="https://www.gnu.org/licenses/agpl-3.0"><img src="https://img.shields.io/badge/License-AGPL_v3-blue.svg?label=license&style=flat-square" alt="License: AGPL v3"></a>
  &nbsp;
  <a href="https://github.com/wwx0wwx/one-mail-pro/releases"><img src="https://img.shields.io/github/v/release/wwx0wwx/one-mail-pro?style=flat-square" alt="release"></a>
</p>

## What is OnemailPro?

**OnemailPro** is an all-in-one mail & collaboration server based on **Stalwart** (v1.3.2), with the Enterprise edition unlocked: **no license key, no account limit, and no expiry**. It supports JMAP, IMAP4, POP3, SMTP, CalDAV, CardDAV, WebDAV and Microsoft Exchange, and is written in Rust.

### Unlocked Enterprise features

- Multi-tenancy and tenant quotas
- SCIM v2 provisioning
- Sharded storage, read replicas, mirrored blob stores and LDAP failover
- Live tracing and metrics, Prometheus and OpenTelemetry metrics
- AI spam filtering (OpenAI-compatible, Anthropic, Google Gemini and Ollama)
- Deleted item archive and retention policies
- Account recovery and branded web UI / custom logos
- Unlimited accounts (`u32::MAX`) and a built-in 1000-year license

## Features

**OnemailPro** is an open-source mail & collaboration server with JMAP, IMAP4, POP3, SMTP, CalDAV, CardDAV, WebDAV and Microsoft Exchange support and a wide range of modern features. It is written in Rust and designed to be secure, fast, robust and scalable.

Key features:

- **Email** server with complete protocol support:
  - JMAP: 
    * [JMAP for Mail](https://datatracker.ietf.org/doc/html/rfc8621) server.
    * [JMAP for Sieve Scripts](https://www.rfc-editor.org/rfc/rfc9661.html).
    * [JMAP Object Metadata](https://datatracker.ietf.org/doc/html/draft-ietf-jmap-metadata-04) for e-mails, mailboxes, calendars, contacts, files and Sieve scripts.
    * [WebSocket](https://datatracker.ietf.org/doc/html/rfc8887), [Blob Management](https://www.rfc-editor.org/rfc/rfc9404.html) and [Quotas](https://www.rfc-editor.org/rfc/rfc9425.html) extensions.
  - IMAP:
    * [IMAP4rev2](https://datatracker.ietf.org/doc/html/rfc9051) and [IMAP4rev1](https://datatracker.ietf.org/doc/html/rfc3501) server.
    * [ManageSieve](https://datatracker.ietf.org/doc/html/rfc5804) server.
    * Numerous [extensions](https://stalw.art/docs/development/rfcs#imap4-and-extensions) supported.
  - POP3:
    - [POP3](https://datatracker.ietf.org/doc/html/rfc1939) server.
    - [STLS](https://datatracker.ietf.org/doc/html/rfc2595) and [SASL](https://datatracker.ietf.org/doc/html/rfc5034) support as well as other [extensions](https://datatracker.ietf.org/doc/html/rfc2449).
  - SMTP:
    * SMTP server with built-in [DMARC](https://datatracker.ietf.org/doc/html/rfc7489), [DKIMv2](https://datatracker.ietf.org/doc/draft-ietf-dkim-dkim2-spec/) (including post-quantum signatures), [DKIMv1](https://datatracker.ietf.org/doc/html/rfc6376), [SPF](https://datatracker.ietf.org/doc/html/rfc7208) and [ARC](https://datatracker.ietf.org/doc/html/rfc8617) support for message authentication.
    * Strong transport security through [DANE](https://datatracker.ietf.org/doc/html/rfc6698), [MTA-STS](https://datatracker.ietf.org/doc/html/rfc8461) and [SMTP TLS](https://datatracker.ietf.org/doc/html/rfc8460) reporting.
    * Automated DKIM key rotation and management.
    * Inbound throttling and filtering with granular configuration rules, sieve scripting, MTA hooks and milter integration.
    * Distributed virtual queues with delayed delivery, priority delivery, quotas, routing rules and throttling support.
    * Envelope rewriting and message modification.
  - Microsoft Exchange protocols (Outlook and ActiveSync clients):
    * [MAPI over HTTP](https://learn.microsoft.com/en-us/openspecs/exchange_server_protocols/ms-oxcmapihttp/d502edcf-0b22-42f2-8500-019f00d60245) for classic Outlook for Windows, in cached and online mode.
    * Exchange Web Services (EWS) for Outlook for Mac and Apple Mail, Calendar and Contacts.
    * [Exchange ActiveSync](https://learn.microsoft.com/en-us/openspecs/exchange_server_protocols/ms-ashttp/4cbf28dc-2876-41c6-9d87-ba9db86cd40d) 14.1 and 16.1 for phones and tablets.
    * Autodiscover, global address list and offline address book.
- **Collaboration** server:
  - Calendaring and scheduling:
    - [CalDAV](https://datatracker.ietf.org/doc/html/rfc4791) and [CalDAV Scheduling](https://datatracker.ietf.org/doc/html/rfc6638) support.
    - [JMAP for Calendars](https://datatracker.ietf.org/doc/html/draft-ietf-jmap-calendars-32) support.
    - Booking pages for one-on-one, collective, round-robin, group and resource meetings, with schedules, approval, reminders and self-service rescheduling.
    - Meeting polls to find a time that works for everyone, then invite the participants to the chosen time.
    - Video meetings with Zoom, BigBlueButton, Jitsi, MiroTalk and OpenVidu rooms created automatically for bookings and polls.
  - Contact management:
    - [CardDAV](https://datatracker.ietf.org/doc/html/rfc6352) support.
    - [JMAP for Contacts](https://datatracker.ietf.org/doc/html/rfc9610) support.
  - File storage:
    - [WebDAV](https://datatracker.ietf.org/doc/html/rfc4918) support.
    - [JMAP for File Storage](https://datatracker.ietf.org/doc/html/draft-ietf-jmap-filenode-17) support.
  - Sharing with fine-grained access controls:
    - [WebDAV ACL](https://datatracker.ietf.org/doc/html/rfc3744) support.
    - [JMAP Sharing](https://datatracker.ietf.org/doc/html/rfc9670) support.
- **Spam** and **Phishing** built-in filter:
  - Comprehensive set of filtering **rules** on par with popular solutions.
  - AI spam classifier with support for OpenAI-compatible, Anthropic, Google Gemini and Ollama models.
  - Statistical **spam classifier** with collaborative filtering, automatic training capabilities and address book integration.
  - DNS Blocklists (**DNSBLs**) checking of IP addresses, domains, and hashes.
  - Collaborative digest-based spam filtering with **Pyzor**.
  - **Phishing** protection against homographic URL attacks, sender spoofing and other techniques.
  - Trusted **reply** tracking to recognize and prioritize genuine e-mail replies.
  - Sender **reputation** monitoring by IP address, ASN, domain and email address.
  - **Greylisting** to temporarily defer unknown senders.
  - **Spam traps** to set up decoy email addresses that catch and analyze spam.
- **Flexible**:
  - Pluggable storage backends with **RocksDB**, **FoundationDB**, **PostgreSQL**, **mySQL**, **SQLite**, **S3-Compatible**, **Azure** and **Redis** support.
  - Full-text search available in 17 languages using the built-in search engine or via **Meilisearch**, **ElasticSearch**, **OpenSearch**, **PostgreSQL** or **mySQL** backends.
  - Text extraction and indexing of **PDF**, **Microsoft Office**, **OpenDocument**, **EPUB** and **RTF** documents.
  - Sieve scripting language with support for all [registered extensions](https://www.iana.org/assignments/sieve-extensions/sieve-extensions.xhtml).
  - Email aliases, mailing lists, subaddressing and catch-all addresses support.
  - Automated DNS management.
  - Automatic account configuration and discovery with [PACC](https://datatracker.ietf.org/doc/draft-ietf-mailmaint-pacc/), [autoconfig](https://datatracker.ietf.org/doc/draft-ietf-mailmaint-autoconfig/) and [autodiscover](https://learn.microsoft.com/en-us/exchange/architecture/client-access/autodiscover?view=exchserver-2019) for Exchange and Outlook clients.
  - Multi-tenancy support with domain and tenant isolation.
  - Disk quotas per user and tenant.
- **Encryption** with **OpenPGP** and **S/MIME**:
  - Encryption at rest of each user's mailbox with their own OpenPGP key or S/MIME certificate.
  - Encryption gateway that encrypts outgoing mail for remote recipients, with opportunistic or required policies and no software needed on the sender's side.
  - Recipient key discovery from Web Key Directory, keys.openpgp.org, HKP keyservers and DNSSEC-validated OPENPGPKEY and SMIMEA records.
  - Key harvesting from S/MIME signatures and Autocrypt headers of authenticated incoming mail.
  - S/MIME certificate validation with bundled root certificates, custom trust anchors and revocation lists.
  - Post-quantum encryption with ML-KEM for both OpenPGP ([RFC 9980](https://www.rfc-editor.org/rfc/rfc9980)) and S/MIME ([RFC 9936](https://www.rfc-editor.org/rfc/rfc9936)).
  - OpenPGP v4 and v6 keys with RSA, ECDH (NIST P-256, P-384, P-521, Curve25519), X25519 and X448, and AES-OCB or AES-GCM authenticated encryption ([RFC 9580](https://www.rfc-editor.org/rfc/rfc9580)).
  - S/MIME with RSA (PKCS #1 v1.5 and RSA-OAEP), ECDH (NIST P-256, P-384, P-521), X25519 and X448 certificates, and AES-CBC or AES-GCM content encryption.
  - [Header protection](https://www.rfc-editor.org/rfc/rfc9788) with Subject hiding.
- **Secure and robust**:
  - Automatic TLS certificate provisioning with [ACME](https://datatracker.ietf.org/doc/html/rfc8555) using `TLS-ALPN-01`, `DNS-01`, `DNS-PERSIST-01` or `HTTP-01` challenges.
  - Blob store encryption with server-held AES-256-GCM or ChaCha20-Poly1305 keys, with key rotation and re-encryption of stored data.
  - Automated blocking of IP addresses that attack, abuse or scan the server for exploits.
  - SSRF protection for outbound requests.
  - Rate limiting.
  - Security audited (read the [report](https://stalw.art/blog/security-audit)).
  - Memory safe (thanks to Rust).
- **Scalable and fault-tolerant**:
  - Designed to handle growth seamlessly, from small setups to large-scale deployments of thousands of nodes.
  - Built with **fault tolerance** and **high availability** in mind, recovers from hardware or software failures with minimal operational impact. 
  - Peer-to-peer cluster coordination or with **Kafka**, **Redpanda**, **NATS** or **Redis**.
  - **Kubernetes**, **Apache Mesos** and **Docker Swarm** support for automated scaling and container orchestration.
  - Read replicas, sharded blob storage and in-memory data stores for high performance and low latency.
  - Tiered caching with snapshots that can be swapped to disk, Redis or the blob store.
- **Authentication and Authorization**:
  - **OpenID Connect** authentication.
  - OAuth 2.0 authorization with [authorization code](https://www.rfc-editor.org/rfc/rfc8628) and [device authorization](https://www.rfc-editor.org/rfc/rfc8628) flows.
  - OAuth scopes, connected applications management and [Client ID Metadata Documents](https://datatracker.ietf.org/doc/draft-ietf-oauth-client-id-metadata-document/).
  - **LDAP**, **OIDC**, **SQL** or built-in authentication backend support.
  - System for Cross-domain Identity Management ([SCIM](https://www.rfc-editor.org/info/rfc7643/)) v2 for automated provisioning.
  - Two-factor authentication with Time-based One-Time Passwords (`2FA-TOTP`) 
  - Passkeys ([WebAuthn](https://www.w3.org/TR/webauthn-3/)) for passwordless, phishing-resistant sign-in.
  - Application passwords (App Passwords).
  - Roles and permissions.
  - Access Control Lists (ACLs).
- **Observability**:
  - Logging and tracing with **OpenTelemetry**, journald, log files and console support.
  - Metrics with **OpenTelemetry** and **Prometheus** integration.
  - Webhooks for event-driven automation.
  - Alerts with email and webhook notifications.
  - Live tracing and metrics.
- **Web-based administration**:
  - Dashboard with real-time statistics and monitoring.
  - Account, domain, group and mailing list management.
  - Booking pages, bookings and meeting polls management.
  - SMTP queue management for messages and outbound DMARC and TLS reports.
  - Report visualization interface for received DMARC, TLS-RPT and Failure (ARF) reports.
  - Configuration of every aspect of the mail server.
  - Log viewer with search and filtering capabilities.
  - Self-service portal for password reset and encryption-at-rest key management.


## Screenshots

<img src="./img/demo.gif">

## Get Started

### Prebuilt binary (Linux x86_64)

Download the latest release from the [releases page](https://github.com/wwx0wwx/one-mail-pro/releases/latest):

```bash
curl -LO https://github.com/wwx0wwx/one-mail-pro/releases/latest/download/onemailpro-x86_64-unknown-linux-gnu.tar.gz
tar xzf onemailpro-x86_64-unknown-linux-gnu.tar.gz
./onemailpro --config /etc/onemailpro/config.json
```

Or use the install script:

```bash
curl -fsSL https://raw.githubusercontent.com/wwx0wwx/one-mail-pro/main/install.sh | sudo sh
```

### Build from source

```bash
git clone https://github.com/wwx0wwx/one-mail-pro.git
cd one-mail-pro
cargo build --release -p onemailpro
```

No license key is required. On first start with a missing configuration file, OnemailPro enters bootstrap mode on `127.0.0.1:8080` and prints a temporary administrator password to the logs. For a remote installer, use an SSH tunnel or set `ONEMAILPRO_RECOVERY_MODE_BIND=0.0.0.0` before starting the service.

The bundled WebUI is an administration and account console. Reading, composing and searching mail is done through JMAP, IMAP or an Exchange-compatible client.

### Reverse proxy and DNS notes

- OnemailPro's default listener set includes HTTPS on `443`. When Nginx, Caddy, Traefik or another proxy owns public port `443`, disable or move the OnemailPro HTTPS listener and keep the proxy pointed at the loopback HTTP listener.
- Set the public IP's PTR record to the mail hostname (for example, `mail.example.com`).
- Publish `_mta-sts`, `mta-sts`, `autoconfig`, `autodiscover`, TLSA and DKIM records before advertising those services.
- DANE requires a DNSSEC-signed zone and a DNSSEC-validating resolver. OnemailPro disables DANE when its resolver cannot validate DNSSEC.
- Set `ONEMAILPRO_DEFAULT_TIME_ZONE` to an IANA zone when accounts and polls without an explicit time zone should not use the host's system time zone.

## Support

If you run into a problem, find a bug or have a question, open an issue at [github.com/wwx0wwx/one-mail-pro/issues](https://github.com/wwx0wwx/one-mail-pro/issues).

## License and credits

OnemailPro is based on [Stalwart](https://github.com/stalwartlabs/stalwart) by Stalwart Labs. Upstream copyright notices and license texts are retained in the [LICENSES](./LICENSES/) directory and in the SPDX headers of each file.

This project is dual-licensed under the **GNU Affero General Public License v3.0** (AGPL-3.0) and the **Stalwart Enterprise License 3.0 (SELv3)**:

- [GNU Affero General Public License v3.0](./LICENSES/AGPL-3.0-only.txt)
- [Stalwart Enterprise License 3.0 (SELv3)](./LICENSES/LicenseRef-SEL.txt)

## Copyright

Copyright (C) 2020, Stalwart Labs Ltd.  
Modifications Copyright (C) 2026, OnemailPro.
