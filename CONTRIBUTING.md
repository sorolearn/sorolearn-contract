# Contributing to sorolearn-contract

This is the Soroban contract that records course-completion certificates. See the [README](README.md) for its interface and the [main guide](https://github.com/sorolearn/sorolearn-frontend/blob/main/CONTRIBUTING.md) for how the three SoroLearn repos fit together.

## Setup

Requires Rust with the `wasm32v1-none` target and, for deploying, the [`stellar` CLI](https://developers.stellar.org/docs/tools/cli).

```bash
rustup target add wasm32v1-none
cargo test
```

## Before opening a PR

CI runs these on every pull request, and all must pass:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --target wasm32v1-none --release
```

- Every change to `src/` needs tests. Follow the patterns in `src/test.rs`: auth failures via `MockAuth`, event payloads via `env.events().all()`, TTLs via `get_ttl`.
- For auth checks, confirm your test fails when the check is removed. A test that passes either way proves nothing.
- If you change the interface or build output, refresh `test_fixtures/certificate_contract.wasm` (used by the upgrade tests) from `target/wasm32v1-none/release/`.

## Compatibility rules

Deployed instances are upgraded in place with `upgrade`, so:

- Don't change the `DataKey` variants or the meaning of `Certificate` fields; existing storage would become unreadable. Add new variants instead.
- Keep error codes stable. `AlreadyMinted` is `#3`, and the backend matches on it; codes 1 and 2 are retired.
- Merging here does not change what's on testnet. Say in the PR if the change needs a deploy or an upgrade.

## Commits and PRs

Use short conventional prefixes (`feat:`, `fix:`, `test:`, `docs:`, `chore:`, `ci:`). Describe *why* in the body, and link any related backend or frontend PR. If the interface changed, the backend's generated client needs a matching PR.
