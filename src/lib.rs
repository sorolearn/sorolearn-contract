#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, Address, BytesN, Env,
    Symbol,
};

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Certificate {
    pub learner: Address,
    pub course: Symbol,
    pub issued_at: u64,
}

#[contractevent(topics = ["mint"])]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CertificateMinted {
    #[topic]
    pub learner: Address,
    pub course: Symbol,
}

#[derive(Clone)]
#[contracttype]
enum DataKey {
    Admin,
    Cert(Address, Symbol),
}

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    // Codes 1 and 2 belonged to the old initialize() flow and stay unused, so
    // `Error(Contract, #3)` means the same thing on every deployment.
    AlreadyMinted = 3,
}

/// Ledgers per day, at Stellar's ~5 second ledger close time.
const DAY_IN_LEDGERS: u32 = 17_280;

/// How long the contract instance (which holds the admin) and its code stay
/// live after each write. Without extensions they would be archived once the
/// network's minimum TTL ran out, and every call would fail until someone
/// restored them.
const INSTANCE_EXTEND_TO: u32 = 30 * DAY_IN_LEDGERS;
/// Only pay for an instance extension once a day's worth of TTL has been used.
const INSTANCE_THRESHOLD: u32 = INSTANCE_EXTEND_TO - DAY_IN_LEDGERS;

fn extend_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}

fn admin(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .expect("the constructor sets the admin")
}

#[contract]
pub struct CertificateContract;

#[contractimpl]
impl CertificateContract {
    /// Sets the admin address authorized to mint certificates. Runs once, in
    /// the same transaction that deploys the contract, so there is no window
    /// in which someone else could claim the admin role first. The host
    /// rejects any later attempt to call it.
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        extend_instance(&env);
    }

    /// Replace the contract's code with already-uploaded wasm `new_wasm_hash`,
    /// keeping its address and storage (the admin and every certificate).
    /// Admin only. Upload the new wasm first with `stellar contract upload`.
    pub fn upgrade(env: Env, new_wasm_hash: BytesN<32>) {
        admin(&env).require_auth();
        env.deployer().update_current_contract_wasm(new_wasm_hash);
    }

    /// Mint a completion certificate for `learner` on `course`. Requires the
    /// admin's authorization — the platform verifies course completion
    /// off-chain and signs this on the learner's behalf.
    pub fn mint_certificate(env: Env, learner: Address, course: Symbol) -> Result<(), Error> {
        admin(&env).require_auth();

        let key = DataKey::Cert(learner.clone(), course.clone());
        if env.storage().persistent().has(&key) {
            return Err(Error::AlreadyMinted);
        }

        let cert = Certificate {
            learner: learner.clone(),
            course: course.clone(),
            issued_at: env.ledger().timestamp(),
        };
        env.storage().persistent().set(&key, &cert);
        // A certificate is meant to last, so give it the longest TTL the
        // network allows rather than the minimum a new entry gets. If it is
        // still archived eventually, the record is kept and can be restored.
        let max_ttl = env.storage().max_ttl();
        env.storage()
            .persistent()
            .extend_ttl(&key, max_ttl, max_ttl);
        extend_instance(&env);

        CertificateMinted { learner, course }.publish(&env);

        Ok(())
    }

    /// Whether `learner` already holds a certificate for `course`.
    pub fn has_certificate(env: Env, learner: Address, course: Symbol) -> bool {
        env.storage()
            .persistent()
            .has(&DataKey::Cert(learner, course))
    }

    /// The certificate record for `learner`/`course`, if one has been minted.
    pub fn get_certificate(env: Env, learner: Address, course: Symbol) -> Option<Certificate> {
        env.storage()
            .persistent()
            .get(&DataKey::Cert(learner, course))
    }
}

#[cfg(test)]
mod test;
