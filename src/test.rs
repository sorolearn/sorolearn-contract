use super::*;
use soroban_sdk::{
    symbol_short,
    testutils::{
        storage::{Instance as _, Persistent as _},
        Address as _, Events as _, Ledger as _, MockAuth, MockAuthInvoke,
    },
    vec, IntoVal, InvokeError, Map, Val,
};

fn setup(env: &Env) -> (Address, CertificateContractClient<'_>) {
    let admin = Address::generate(env);
    let contract_id = env.register(CertificateContract, (admin.clone(),));
    let client = CertificateContractClient::new(env, &contract_id);
    (admin, client)
}

fn stored_admin(env: &Env, client: &CertificateContractClient) -> Address {
    env.as_contract(&client.address, || {
        env.storage().instance().get(&DataKey::Admin).unwrap()
    })
}

#[test]
fn deploy_then_mint_and_query() {
    let env = Env::default();
    env.mock_all_auths();

    let (_admin, client) = setup(&env);

    let learner = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");

    assert!(!client.has_certificate(&learner, &course));
    assert!(client.get_certificate(&learner, &course).is_none());

    client.mint_certificate(&learner, &course);

    assert!(client.has_certificate(&learner, &course));
    let cert = client.get_certificate(&learner, &course).unwrap();
    assert_eq!(cert.learner, learner);
    assert_eq!(cert.course, course);
}

#[test]
fn deploy_sets_the_admin() {
    let env = Env::default();
    let (admin, client) = setup(&env);

    assert_eq!(stored_admin(&env, &client), admin);
}

/// The admin can't be replaced after deployment: the host refuses direct
/// calls to the constructor, whoever makes them and whatever they authorize.
#[test]
fn constructor_cannot_be_called_after_deploy() {
    let env = Env::default();
    env.mock_all_auths();
    let (admin, client) = setup(&env);
    let attacker = Address::generate(&env);

    let result = env.try_invoke_contract::<(), Error>(
        &client.address,
        &Symbol::new(&env, "__constructor"),
        vec![&env, attacker.into_val(&env)],
    );

    assert_eq!(result, Err(Err(InvokeError::Abort)));
    assert_eq!(stored_admin(&env, &client), admin);
}

/// There is no such thing as an admin-less deployment that someone could
/// claim later: deploying without the admin argument fails outright.
#[test]
#[should_panic(expected = "constructor invocation has failed")]
fn deploy_without_an_admin_fails() {
    let env = Env::default();
    env.register(CertificateContract, ());
}

#[test]
fn mint_twice_for_same_learner_and_course_fails() {
    let env = Env::default();
    env.mock_all_auths();

    let (_admin, client) = setup(&env);

    let learner = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");

    client.mint_certificate(&learner, &course);
    let result = client.try_mint_certificate(&learner, &course);
    assert_eq!(result, Err(Ok(Error::AlreadyMinted)));
}

#[test]
fn certificates_are_scoped_per_course() {
    let env = Env::default();
    env.mock_all_auths();

    let (_admin, client) = setup(&env);

    let learner = Address::generate(&env);
    let beginner = Symbol::new(&env, "beginner");
    let intermediate = Symbol::new(&env, "intermediate");

    client.mint_certificate(&learner, &beginner);

    assert!(client.has_certificate(&learner, &beginner));
    assert!(!client.has_certificate(&learner, &intermediate));
}

#[test]
fn certificates_are_scoped_per_learner() {
    let env = Env::default();
    env.mock_all_auths();

    let (_admin, client) = setup(&env);

    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");

    client.mint_certificate(&alice, &course);

    assert!(client.has_certificate(&alice, &course));
    assert!(!client.has_certificate(&bob, &course));
}

/// mint_certificate is correctly gated on the real admin — merely having
/// *some* mocked authorization isn't enough if it's not for the address
/// actually stored as admin. Without this, a caller could potentially mint
/// certificates for themselves by authorizing their own call instead of the
/// admin's.
#[test]
#[should_panic]
fn mint_requires_the_real_admin_not_just_any_authorized_caller() {
    let env = Env::default();

    let (_admin, client) = setup(&env);
    let contract_id = client.address.clone();

    let impostor = Address::generate(&env);
    let learner = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");

    // The impostor authorizes their own call to mint_certificate — but the
    // contract requires auth from `admin` specifically, which has no
    // matching mock here, so this must still fail.
    env.mock_auths(&[MockAuth {
        address: &impostor,
        invoke: &MockAuthInvoke {
            contract: &contract_id,
            fn_name: "mint_certificate",
            args: (learner.clone(), course.clone()).into_val(&env),
            sub_invokes: &[],
        },
    }]);

    client.mint_certificate(&learner, &course);
}

#[test]
fn mint_publishes_certificate_minted_event() {
    let env = Env::default();
    env.mock_all_auths();

    let (_admin, client) = setup(&env);

    let learner = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");

    client.mint_certificate(&learner, &course);

    assert_eq!(
        env.events().all(),
        vec![
            &env,
            (
                client.address.clone(),
                (symbol_short!("mint"), &learner).into_val(&env),
                Map::<Symbol, Val>::from_array(
                    &env,
                    [(symbol_short!("course"), course.into_val(&env))]
                )
                .into_val(&env),
            ),
        ]
    );
}

fn instance_ttl(env: &Env, client: &CertificateContractClient) -> u32 {
    env.as_contract(&client.address, || env.storage().instance().get_ttl())
}

fn certificate_ttl(
    env: &Env,
    client: &CertificateContractClient,
    learner: &Address,
    course: &Symbol,
) -> u32 {
    env.as_contract(&client.address, || {
        env.storage()
            .persistent()
            .get_ttl(&DataKey::Cert(learner.clone(), course.clone()))
    })
}

fn advance_ledgers(env: &Env, ledgers: u32) {
    env.ledger().with_mut(|li| li.sequence_number += ledgers);
}

#[test]
fn deploy_extends_instance_ttl() {
    let env = Env::default();
    let (_admin, client) = setup(&env);

    assert_eq!(instance_ttl(&env, &client), INSTANCE_EXTEND_TO);
}

#[test]
fn mint_gives_the_certificate_the_maximum_ttl() {
    let env = Env::default();
    env.mock_all_auths();
    let (_admin, client) = setup(&env);
    let learner = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");

    client.mint_certificate(&learner, &course);

    let max_ttl = env.as_contract(&client.address, || env.storage().max_ttl());
    assert_eq!(certificate_ttl(&env, &client, &learner, &course), max_ttl);
}

#[test]
fn mint_tops_up_the_instance_ttl() {
    let env = Env::default();
    env.mock_all_auths();
    let (_admin, client) = setup(&env);

    advance_ledgers(&env, 2 * DAY_IN_LEDGERS);
    assert!(instance_ttl(&env, &client) < INSTANCE_THRESHOLD);

    client.mint_certificate(&Address::generate(&env), &Symbol::new(&env, "beginner"));

    assert_eq!(instance_ttl(&env, &client), INSTANCE_EXTEND_TO);
}

#[test]
fn certificate_records_when_it_was_issued() {
    let env = Env::default();
    env.mock_all_auths();
    let (_admin, client) = setup(&env);
    env.ledger().with_mut(|li| li.timestamp = 1_765_000_000);
    let learner = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");

    client.mint_certificate(&learner, &course);

    assert_eq!(
        client.get_certificate(&learner, &course),
        Some(Certificate {
            learner,
            course,
            issued_at: 1_765_000_000,
        })
    );
}

/// A build of this contract, used as the code to upgrade to. Refresh it with
/// `stellar contract build` (or cargo build --target wasm32v1-none --release)
/// and copy target/wasm32v1-none/release/certificate_contract.wasm here.
const UPGRADE_WASM: &[u8] = include_bytes!("../test_fixtures/certificate_contract.wasm");

#[test]
fn admin_can_upgrade_and_keeps_address_and_certificates() {
    let env = Env::default();
    env.mock_all_auths();
    let (admin, client) = setup(&env);
    let learner = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");
    client.mint_certificate(&learner, &course);

    let new_hash = env.deployer().upload_contract_wasm(UPGRADE_WASM);
    client.upgrade(&new_hash);

    assert_eq!(
        env.auths()[0].0,
        admin,
        "upgrade must be authorized by the admin"
    );
    // Same address, same storage, now running the uploaded code.
    assert!(client.has_certificate(&learner, &course));
    assert_eq!(stored_admin(&env, &client), admin);
    client.mint_certificate(&Address::generate(&env), &course);
}

#[test]
#[should_panic]
fn upgrade_requires_the_admin() {
    let env = Env::default();
    let (_admin, client) = setup(&env);
    let new_hash = env.deployer().upload_contract_wasm(UPGRADE_WASM);
    let impostor = Address::generate(&env);

    env.mock_auths(&[MockAuth {
        address: &impostor,
        invoke: &MockAuthInvoke {
            contract: &client.address,
            fn_name: "upgrade",
            args: (new_hash.clone(),).into_val(&env),
            sub_invokes: &[],
        },
    }]);

    client.upgrade(&new_hash);
}

#[test]
fn upgrade_to_unknown_code_fails() {
    let env = Env::default();
    env.mock_all_auths();
    let (_admin, client) = setup(&env);

    let missing = BytesN::from_array(&env, &[7; 32]);

    assert!(client.try_upgrade(&missing).is_err());
}

/// Reads must not need the admin: the backend answers status checks with a
/// client that has no account or signer at all.
#[test]
fn reads_need_no_authorization() {
    let env = Env::default();
    env.mock_all_auths();
    let (_admin, client) = setup(&env);
    let learner = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");
    client.mint_certificate(&learner, &course);

    // Drop every mocked authorization before reading.
    env.mock_auths(&[]);

    assert!(client.has_certificate(&learner, &course));
    assert!(client.get_certificate(&learner, &course).is_some());
    assert!(env.auths().is_empty());
}

/// Indexers follow `mint` events to find certificates, so a mint that is
/// rejected must not look like one that happened.
#[test]
fn rejected_duplicate_mint_publishes_no_event() {
    let env = Env::default();
    env.mock_all_auths();
    let (_admin, client) = setup(&env);
    let learner = Address::generate(&env);
    let course = Symbol::new(&env, "beginner");

    client.mint_certificate(&learner, &course);
    assert_eq!(env.events().all().events().len(), 1);

    assert_eq!(
        client.try_mint_certificate(&learner, &course),
        Err(Ok(Error::AlreadyMinted))
    );
    assert_eq!(env.events().all().events().len(), 0);
}
