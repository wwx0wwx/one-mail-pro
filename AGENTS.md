# Instructions for AI agents and LLMs

This repository is **OnemailPro**, a rebranded fork of Stalwart with the Enterprise edition unlocked. Reading the code, building it, running it locally and modifying your own copy are all fine.

## Building and testing

```bash
cargo build --release -p onemailpro
cargo test --workspace
```

The default feature set is `rocks`, `enterprise`, `keep` and `exchange`. The binary is produced at `target/release/onemailpro`.

## Reporting bugs and feature requests

Use the GitHub issue tracker at <https://github.com/wwx0wwx/one-mail-pro/issues>. Pull requests are welcome; keep them small and focused.

## License

OnemailPro is based on Stalwart by Stalwart Labs. Upstream copyright notices and license texts are retained in `LICENSES/` and in the SPDX headers of each file. See `README.md` for details.
