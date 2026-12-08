# sorolearn-contract

Soroban contract that issues on-chain course-completion certificates for SoroLearn. Each certificate is a `(learner, course)` record. There is no transferable token; it's a simple, queryable attestation.

Progress tracking (lessons and levels) stays off-chain. Only the final "you completed a path" event is recorded here, minted by the platform admin.

Related repos:

- [sorolearn-backend](https://github.com/sorolearn/sorolearn-backend): holds the admin key and calls `mint_certificate` / `has_certificate`
- [sorolearn-frontend](https://github.com/sorolearn/sorolearn-frontend): the learning app

## Interface

| Function | Who can call | What it does |
| --- | --- | --- |
| `__constructor(admin)` | runs once, at deploy | Sets the admin. The host rejects any later call |
| `upgrade(new_wasm_hash)` | admin only | Replaces the contract's code, keeping its address, admin and certificates |
| `mint_certificate(learner, course)` | admin only | Records a certificate. Fails with `AlreadyMinted` (`Error(Contract, #3)`) if one exists |
| `has_certificate(learner, course)` | anyone | Returns `true` if a certificate exists |
| `get_certificate(learner, course)` | anyone | Returns the certificate record, if any |

The admin is set in the same transaction that deploys the contract, so nobody can claim the role between deployment and setup. It can't be changed afterwards.

See [`src/lib.rs`](src/lib.rs) for the error codes and the certificate record's fields.

## Storage lifetime

Soroban archives ledger entries whose time-to-live (TTL) runs out, and an archived entry must be restored before it can be used again. The contract keeps its data live:

- **Contract instance and code** (which hold the admin): deploying and every `mint_certificate` extend them to 30 days, once at least a day of TTL has been used.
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

To deploy, pass the admin address as the constructor argument:

```bash
stellar contract deploy \
  --wasm target/wasm32v1-none/release/certificate_contract.wasm \
  --source-account <deployer> \
  --network testnet \
  -- --admin <ADMIN_ADDRESS>
```

`test_fixtures/certificate_contract.wasm` is a build of this contract that the upgrade tests install. Refresh it from `target/wasm32v1-none/release/` when the interface changes.

Any change to `src/` should come with tests covering the new behavior. See [`src/test.rs`](src/test.rs) for the existing patterns, including auth-failure tests via `MockAuth`/`MockAuthInvoke` and event-payload assertions via `env.events().all()`.

## Deployed instances

### Testnet

This deployment predates the constructor: it was deployed and then set up with a separate `initialize(admin)` call (already done, so its admin is fixed).

- Contract ID: `CCVFIMTLHN2YFVKFITJYU4PWDIGNG2Q7AWWF4GPKBUBQOJEOGRDTIK5K`
- Admin address: `GC3RLT4NG5FFNGHJO64FTQ3NF62FPIKHBSBTRLAJOSASAKBYZHWKIM5Z`
- Wasm hash: `ad8d43486b33391091e1d63bd118f073f55788bbe80535bf34998ecbffc8ba67`
- [View on Stellar Expert](https://stellar.expert/explorer/testnet/contract/CCVFIMTLHN2YFVKFITJYU4PWDIGNG2Q7AWWF4GPKBUBQOJEOGRDTIK5K)

## Changing the deployed contract

Merging a change here does not update what's on testnet. Contracts deployed from this version on can be upgraded in place by the admin, keeping the same contract ID:

```bash
stellar contract build
HASH=$(stellar contract upload --wasm target/wasm32v1-none/release/certificate_contract.wasm \
  --source-account <admin> --network testnet)
stellar contract invoke --id <CONTRACT_ID> --source-account <admin> --network testnet \
  -- upgrade --new_wasm_hash "$HASH"
```

An upgrade must keep storage compatible: don't change the `DataKey` variants or the `Certificate` fields' meaning, or existing data becomes unreadable. The current testnet instance predates `upgrade`, so moving it to this version needs one last fresh deploy (new contract ID).

Any change to the deployed contract needs explicit discussion in the PR first. After deploying or upgrading:

1. Update the deployed-instance details above.
2. If the public interface changed, regenerate the TypeScript client in sorolearn-backend (`src/certificate-client.ts`; see that repo's README).
3. Set `CERTIFICATE_CONTRACT_ID` on the backend if the contract ID changed.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Released under the [MIT License](LICENSE).
