# sorolearn-contract

Soroban contract that issues on-chain course-completion certificates for SoroLearn. Each certificate is a `(learner, course)` record. There is no transferable token; it's a simple, queryable attestation.

Progress tracking (lessons and levels) stays off-chain. Only the final "you completed a path" event is recorded here, minted by the platform admin.

Related repos:

- [sorolearn-backend](https://github.com/sorolearn/sorolearn-backend): holds the admin key and calls `mint_certificate` / `has_certificate`
- [sorolearn-frontend](https://github.com/sorolearn/sorolearn-frontend): the learning app

## Interface

| Function | Who can call | What it does |
| --- | --- | --- |
| `initialize(admin)` | anyone, once | Sets the admin. Fails with `AlreadyInitialized` on a second call |
| `mint_certificate(learner, course)` | admin only | Records a certificate. Fails with `AlreadyMinted` if one exists |
| `has_certificate(learner, course)` | anyone | Returns `true` if a certificate exists |
| `get_certificate(learner, course)` | anyone | Returns the certificate record, if any |

See [`src/lib.rs`](src/lib.rs) for the error codes and the certificate record's fields.

## Storage lifetime

Soroban archives ledger entries whose time-to-live (TTL) runs out, and an archived entry must be restored before it can be used again. The contract keeps its data live:

- **Contract instance and code** (which hold the admin): every `initialize` and `mint_certificate` extends them to 30 days, once at least a day of TTL has been used.
- **Certificates**: each one gets the network's maximum TTL when minted. If one is still archived eventually, the record isn't lost; it can be restored.

The testnet deployment below predates this behavior, so its entries only get extended if someone does it by hand. `stellar contract extend` can do that for the instance, code and existing certificates without redeploying; see `stellar contract extend --help`.

## Build and test

Requires Rust with the `wasm32v1-none` target, and the [`stellar` CLI](https://developers.stellar.org/docs/tools/cli) for deploying.

```bash
rustup target add wasm32v1-none
cargo test                      # run the test suite
cargo fmt --check               # formatting (CI enforces this)
cargo clippy --all-targets -- -D warnings   # lints (CI enforces this)
cargo llvm-cov --summary-only   # coverage (requires: rustup component add llvm-tools-preview)
stellar contract build          # build the wasm
```

Any change to `src/` should come with tests covering the new behavior. See [`src/test.rs`](src/test.rs) for the existing patterns, including auth-failure tests via `MockAuth`/`MockAuthInvoke` and event-payload assertions via `env.events().all()`.

## Deployed instances

### Testnet

- Contract ID: `CCVFIMTLHN2YFVKFITJYU4PWDIGNG2Q7AWWF4GPKBUBQOJEOGRDTIK5K`
- Admin address: `GC3RLT4NG5FFNGHJO64FTQ3NF62FPIKHBSBTRLAJOSASAKBYZHWKIM5Z`
- Wasm hash: `ad8d43486b33391091e1d63bd118f073f55788bbe80535bf34998ecbffc8ba67`
- [View on Stellar Expert](https://stellar.expert/explorer/testnet/contract/CCVFIMTLHN2YFVKFITJYU4PWDIGNG2Q7AWWF4GPKBUBQOJEOGRDTIK5K)

## Changing the deployed contract

Merging a change here does not update what's on testnet. Deploying gives a new contract ID unless you upgrade in place, so any change to the deployed contract needs explicit discussion in the PR first. After deploying:

1. Update the deployed-instance details above.
2. If the public interface changed, regenerate the TypeScript client in sorolearn-backend (`src/certificate-client.ts`; see that repo's README).
3. Set `CERTIFICATE_CONTRACT_ID` on the backend if the contract ID changed.
