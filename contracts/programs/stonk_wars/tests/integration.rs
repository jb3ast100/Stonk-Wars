//! End-to-end tests against the compiled program in LiteSVM.
//!
//! Needs two binaries (CI builds and downloads them):
//!   target/deploy/stonk_wars.so        built with `--features test-rng`
//!   tests/fixtures/mpl_core.so         `solana program dump -u m CoREENxT6tW1HoK8ypY1SxRMZTcVPm7R94rH4PZNhX7d`
//! Without them the tests print a note and pass, unless REQUIRE_SBF=1 is set (CI sets it).

use anchor_lang::{AccountDeserialize, InstructionData, ToAccountMetas};
use anchor_spl::associated_token::{get_associated_token_address, spl_associated_token_account};
use anchor_spl::token::spl_token;
use anchor_lang::prelude::Pubkey;
use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::solana_program::program_pack::Pack as _;
use litesvm::LiteSVM;
use solana_keypair::Keypair;
use solana_signer::Signer;
use solana_transaction::Transaction;
use stonk_wars::state::*;

const D: u64 = 1_000_000; // test STONK has 6 decimals
const SYSTEM: Pubkey = anchor_lang::system_program::ID;

struct Env {
    svm: LiteSVM,
    admin: Keypair,
    server: Keypair,
    mint: Pubkey,
    treasury: Pubkey,
    collection: Pubkey,
}

fn pda(seeds: &[&[u8]]) -> Pubkey {
    Pubkey::find_program_address(seeds, &stonk_wars::ID).0
}
fn config_pda() -> Pubkey {
    pda(&[CONFIG_SEED])
}
fn catalog_pda() -> Pubkey {
    pda(&[CATALOG_SEED])
}
fn pack_pda(owner: &Pubkey, nonce: u64) -> Pubkey {
    pda(&[PACK_SEED, owner.as_ref(), &nonce.to_le_bytes()])
}
fn card_pda(pack: &Pubkey, i: u16) -> Pubkey {
    pda(&[CARD_SEED, pack.as_ref(), &i.to_le_bytes()])
}
fn listing_pda(asset: &Pubkey) -> Pubkey {
    pda(&[LISTING_SEED, asset.as_ref()])
}
fn match_pda(id: u64) -> Pubkey {
    pda(&[MATCH_SEED, &id.to_le_bytes()])
}
fn vault_pda(game: &Pubkey) -> Pubkey {
    pda(&[VAULT_SEED, game.as_ref()])
}

fn binaries() -> Option<(Vec<u8>, Vec<u8>)> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let prog = std::fs::read(root.join("../../target/deploy/stonk_wars.so")).ok();
    let core = std::fs::read(root.join("tests/fixtures/mpl_core.so")).ok();
    match (prog, core) {
        (Some(p), Some(c)) => Some((p, c)),
        _ => {
            if std::env::var("REQUIRE_SBF").is_ok() {
                panic!("program binaries missing");
            }
            eprintln!("skipping: build target/deploy/stonk_wars.so (test-rng) and tests/fixtures/mpl_core.so first");
            None
        }
    }
}

impl Env {
    fn send(&mut self, ixs: &[Instruction], signers: &[&Keypair]) -> Result<(), String> {
        let mut all = vec![solana_compute_budget_interface::ComputeBudgetInstruction::set_compute_unit_limit(1_400_000)];
        all.extend_from_slice(ixs);
        let payer = signers[0].pubkey();
        let tx = Transaction::new_signed_with_payer(&all, Some(&payer), signers, self.svm.latest_blockhash());
        let r = self.svm.send_transaction(tx).map(|_| ()).map_err(|e| format!("{:?}\n{}", e.err, e.meta.logs.join("\n")));
        self.svm.expire_blockhash();
        r
    }

    fn ok(&mut self, ixs: &[Instruction], signers: &[&Keypair]) {
        if let Err(e) = self.send(ixs, signers) {
            panic!("transaction failed: {e}");
        }
    }

    fn fails(&mut self, ixs: &[Instruction], signers: &[&Keypair], needle: &str) {
        match self.send(ixs, signers) {
            Ok(()) => panic!("expected failure containing {needle:?}"),
            Err(e) => assert!(e.contains(needle), "expected {needle:?} in:\n{e}"),
        }
    }

    fn balance(&self, token_account: &Pubkey) -> u64 {
        let a = self.svm.get_account(token_account).expect("token account");
        spl_token::state::Account::unpack(&a.data).unwrap().amount
    }

    fn supply(&self) -> u64 {
        let a = self.svm.get_account(&self.mint).unwrap();
        spl_token::state::Mint::unpack(&a.data).unwrap().supply
    }

    fn config(&self) -> Config {
        let a = self.svm.get_account(&config_pda()).unwrap();
        Config::try_deserialize(&mut &a.data[..]).unwrap()
    }

    fn pack(&self, key: &Pubkey) -> Option<stonk_wars::state::Pack> {
        let a = self.svm.get_account(key)?;
        if a.data.is_empty() {
            return None;
        }
        Some(stonk_wars::state::Pack::try_deserialize(&mut &a.data[..]).unwrap())
    }

    fn asset_owner(&self, asset: &Pubkey) -> Pubkey {
        let a = self.svm.get_account(asset).expect("asset");
        assert_eq!(a.owner, mpl_core::ID);
        Pubkey::try_from(&a.data[1..33]).unwrap()
    }

    /// New wallet with SOL and `stonk` whole STONK in its ATA.
    fn user(&mut self, stonk: u64) -> (Keypair, Pubkey) {
        let kp = Keypair::new();
        self.svm.airdrop(&kp.pubkey(), 100_000_000_000).unwrap();
        let ata = get_associated_token_address(&kp.pubkey(), &self.mint);
        let create = spl_associated_token_account::instruction::create_associated_token_account(
            &kp.pubkey(),
            &kp.pubkey(),
            &self.mint,
            &spl_token::ID,
        );
        let mint_to =
            spl_token::instruction::mint_to(&spl_token::ID, &self.mint, &ata, &self.admin.pubkey(), &[], stonk * D).unwrap();
        let admin = self.admin.insecure_clone();
        self.ok(&[create, mint_to], &[&kp, &admin]);
        (kp, ata)
    }
}

fn params(server: &Pubkey) -> stonk_wars::instructions::ConfigParams {
    stonk_wars::instructions::ConfigParams {
        settle_authority: *server,
        starter_price: 100 * D,
        booster_price: 20 * D,
        box_price: 432 * D,
        box_packs: 24,
        mint_burn_bps: 5000,
        trade_fee_bps: 1000,
        trade_fee_burn_bps: 5000,
        match_entry: 25 * D,
        match_rake_bps: 1000,
        match_rake_burn_bps: 0,
        match_timeout_secs: 3600,
        base_uri: "https://example.com/cards/".into(),
    }
}

fn setup() -> Option<Env> {
    let (prog, core) = binaries()?;
    let mut svm = LiteSVM::new();
    svm.add_program(stonk_wars::ID, &prog).unwrap();
    svm.add_program(mpl_core::ID, &core).unwrap();
    let admin = Keypair::new();
    let server = Keypair::new();
    svm.airdrop(&admin.pubkey(), 1_000_000_000_000).unwrap();

    // Test STONK mint (6 decimals) and the treasury's token account.
    let mint_kp = Keypair::new();
    let mint = mint_kp.pubkey();
    let rent = svm.minimum_balance_for_rent_exemption(spl_token::state::Mint::LEN);
    let create_mint = anchor_lang::solana_program::system_instruction::create_account(
        &admin.pubkey(),
        &mint,
        rent,
        spl_token::state::Mint::LEN as u64,
        &spl_token::ID,
    );
    let init_mint = spl_token::instruction::initialize_mint2(&spl_token::ID, &mint, &admin.pubkey(), None, 6).unwrap();
    let treasury = get_associated_token_address(&admin.pubkey(), &mint);
    let create_treasury = spl_associated_token_account::instruction::create_associated_token_account(
        &admin.pubkey(),
        &admin.pubkey(),
        &mint,
        &spl_token::ID,
    );
    let mut env = Env { svm, admin, server, mint, treasury, collection: Pubkey::default() };
    let admin = env.admin.insecure_clone();
    env.ok(&[create_mint, init_mint, create_treasury], &[&admin, &mint_kp]);

    // initialize
    let ix = Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::Initialize {
            admin: admin.pubkey(),
            config: config_pda(),
            catalog: catalog_pda(),
            stonk_mint: mint,
            treasury,
            token_program: spl_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::Initialize { params: params(&env.server.pubkey()) }.data(),
    };
    env.ok(&[ix], &[&admin]);

    // Catalog: same pyramid as the Master Card List (40 C, 30 U, 15 R, 6 E, 9 L).
    let mut cards = vec![];
    for (r, n) in [(COMMON, 40), (UNCOMMON, 30), (RARE, 15), (EPIC, 6), (LEGENDARY, 9)] {
        for _ in 0..n {
            cards.push(CardDef { rarity: r, name: format!("Card {}", cards.len()) });
        }
    }
    let edit = stonk_wars::accounts::EditCatalog { admin: admin.pubkey(), config: config_pda(), catalog: catalog_pda() };
    for (i, chunk) in cards.chunks(20).enumerate() {
        let ix = Instruction {
            program_id: stonk_wars::ID,
            accounts: edit.to_account_metas(None),
            data: stonk_wars::instruction::SetCards { start_id: (i * 20) as u16, cards: chunk.to_vec() }.data(),
        };
        env.ok(&[ix], &[&admin]);
    }
    let starter: Vec<u16> = (0..24).chain(40..48).chain(70..73).collect(); // 24 C + 8 U + 3 R
    assert_eq!(starter.len(), 35);
    let ix = Instruction {
        program_id: stonk_wars::ID,
        accounts: edit.to_account_metas(None),
        data: stonk_wars::instruction::SetStarter { starter }.data(),
    };
    env.ok(&[ix], &[&admin]);

    // Core collection owned by the config PDA.
    let col = Keypair::new();
    let ix = Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::CreateCollection {
            admin: admin.pubkey(),
            config: config_pda(),
            collection: col.pubkey(),
            core_program: mpl_core::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::CreateCollection { name: "Stonk Wars".into(), uri: "https://example.com/c.json".into() }
            .data(),
    };
    env.ok(&[ix], &[&admin, &col]);
    env.collection = col.pubkey();
    Some(env)
}

fn buy_starter_ix(env: &Env, buyer: &Pubkey, ata: &Pubkey, nonce: u64) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::BuyStarter {
            buyer: *buyer,
            config: config_pda(),
            catalog: catalog_pda(),
            pack: pack_pda(buyer, nonce),
            stonk_mint: env.mint,
            buyer_token: *ata,
            treasury: env.treasury,
            token_program: spl_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::BuyStarter { nonce }.data(),
    }
}

fn buy_packs_ix(env: &Env, buyer: &Pubkey, ata: &Pubkey, nonce: u64, is_box: bool) -> Instruction {
    let pack = pack_pda(buyer, nonce);
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::BuyPacks {
            buyer: *buyer,
            config: config_pda(),
            pack,
            stonk_mint: env.mint,
            buyer_token: *ata,
            treasury: env.treasury,
            vrf_program: orao_solana_vrf::ID,
            vrf_network_state: orao_solana_vrf::network_state_account_address(&orao_solana_vrf::ID),
            vrf_treasury: Pubkey::new_unique(),
            vrf_request: orao_solana_vrf::randomness_account_address(&orao_solana_vrf::ID, &pack.to_bytes()),
            token_program: spl_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::BuyPacks { nonce, is_box }.data(),
    }
}

fn reveal_test_ix(env: &Env, pack: &Pubkey, seed: u8) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::RevealTest {
            admin: env.admin.pubkey(),
            config: config_pda(),
            pack: *pack,
            catalog: catalog_pda(),
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::RevealTest { randomness: [seed; 64] }.data(),
    }
}

fn claim_ix(env: &Env, owner: &Pubkey, pack: &Pubkey, from: u16, count: u16) -> Instruction {
    let mut accounts = stonk_wars::accounts::ClaimCards {
        owner: *owner,
        config: config_pda(),
        catalog: catalog_pda(),
        pack: *pack,
        collection: env.collection,
        core_program: mpl_core::ID,
        system_program: SYSTEM,
    }
    .to_account_metas(None);
    for i in from..from + count {
        accounts.push(anchor_lang::solana_program::instruction::AccountMeta::new(card_pda(pack, i), false));
    }
    Instruction { program_id: stonk_wars::ID, accounts, data: stonk_wars::instruction::ClaimCards { count }.data() }
}

/// Claim every card of a pack in batches; returns the asset addresses.
fn claim_all(env: &mut Env, owner: &Keypair, pack: &Pubkey, total: u16) -> Vec<Pubkey> {
    let mut i = 0;
    while i < total {
        let n = 5.min(total - i);
        let ix = claim_ix(env, &owner.pubkey(), pack, i, n);
        env.ok(&[ix], &[owner]);
        i += n;
    }
    (0..total).map(|i| card_pda(pack, i)).collect()
}

#[test]
fn starter_deck_mint_burns_half_and_mints_35_cards() {
    let Some(mut env) = setup() else { return };
    let (alice, alice_ata) = env.user(1000);
    let supply0 = env.supply();

    let ix = buy_starter_ix(&env, &alice.pubkey(), &alice_ata, 1);
    env.ok(&[ix], &[&alice]);
    assert_eq!(env.balance(&alice_ata), 900 * D);
    assert_eq!(env.balance(&env.treasury), 50 * D);
    assert_eq!(env.supply(), supply0 - 50 * D);
    let c = env.config();
    assert_eq!(c.total_burned, 50 * D);
    assert_eq!(c.burned_from_mints, 50 * D);
    assert_eq!(c.starters_sold, 1);

    let pack = pack_pda(&alice.pubkey(), 1);
    assert_eq!(env.pack(&pack).unwrap().cards.len(), 35);

    // Wrong card account is rejected.
    let mut bad = claim_ix(&env, &alice.pubkey(), &pack, 0, 1);
    bad.accounts.last_mut().unwrap().pubkey = card_pda(&pack, 7);
    env.fails(&[bad], &[&alice], "WrongCardAccount");

    // Someone else cannot claim Alice's cards.
    let (bob, _) = env.user(0);
    let steal = claim_ix(&env, &bob.pubkey(), &pack, 0, 1);
    env.fails(&[steal], &[&bob], "NotOwner");

    let assets = claim_all(&mut env, &alice, &pack, 35);
    for a in &assets {
        assert_eq!(env.asset_owner(a), alice.pubkey());
    }
    assert!(env.pack(&pack).is_none(), "pack account closes after the last claim");
    assert_eq!(env.config().cards_minted, 35);
}

#[test]
fn booster_and_box_follow_the_slot_layout() {
    let Some(mut env) = setup() else { return };
    let (alice, ata) = env.user(1000);

    let ix = buy_packs_ix(&env, &alice.pubkey(), &ata, 7, false);
    env.ok(&[ix], &[&alice]);
    assert_eq!(env.balance(&ata), 980 * D);
    assert_eq!(env.config().total_burned, 10 * D);
    let pack = pack_pda(&alice.pubkey(), 7);

    // Cannot claim before reveal.
    let early = claim_ix(&env, &alice.pubkey(), &pack, 0, 1);
    env.fails(&[early], &[&alice], "NotRevealed");

    let ix = reveal_test_ix(&env, &pack, 42);
    let admin = env.admin.insecure_clone();
    env.ok(&[ix], &[&admin]);
    let cards = env.pack(&pack).unwrap().cards;
    assert_eq!(cards.len(), 6);
    for c in &cards[..4] {
        assert!(*c < 40, "slots 1-4 are Common");
    }
    assert!((40..70).contains(&cards[4]), "slot 5 is Uncommon");
    assert!(cards[5] >= 40, "slot 6 is Uncommon or better");

    // Second reveal is refused.
    let ix = reveal_test_ix(&env, &pack, 1);
    env.fails(&[ix], &[&admin], "AlreadyRevealed");

    claim_all(&mut env, &alice, &pack, 6);

    // Booster box: 24 packs for 432 STONK.
    let ix = buy_packs_ix(&env, &alice.pubkey(), &ata, 8, true);
    env.ok(&[ix], &[&alice]);
    assert_eq!(env.balance(&ata), (980 - 432) * D);
    let c = env.config();
    assert_eq!(c.total_burned, (10 + 216) * D);
    assert_eq!(c.boxes_sold, 1);
    assert_eq!(c.boosters_sold, 1);
    let boxp = pack_pda(&alice.pubkey(), 8);
    let ix = reveal_test_ix(&env, &boxp, 9);
    env.ok(&[ix], &[&admin]);
    let cards = env.pack(&boxp).unwrap().cards;
    assert_eq!(cards.len(), 144);
    for p in cards.chunks(6) {
        assert!(p[..4].iter().all(|c| *c < 40));
        assert!((40..70).contains(&p[4]));
    }
    // A batch of the box mints fine.
    let ix = claim_ix(&env, &alice.pubkey(), &boxp, 0, 6);
    env.ok(&[ix], &[&alice]);
    assert_eq!(env.pack(&boxp).unwrap().claimed, 6);
}

#[test]
fn not_enough_stonk_fails_and_nothing_is_burned() {
    let Some(mut env) = setup() else { return };
    let (alice, ata) = env.user(50);
    let ix = buy_starter_ix(&env, &alice.pubkey(), &ata, 1);
    env.fails(&[ix], &[&alice], "insufficient funds");
    assert_eq!(env.config().total_burned, 0);
    assert_eq!(env.balance(&ata), 50 * D);
}

fn list_ix(env: &Env, seller: &Pubkey, asset: &Pubkey, price: u64) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::ListCard {
            seller: *seller,
            config: config_pda(),
            asset: *asset,
            collection: env.collection,
            listing: listing_pda(asset),
            core_program: mpl_core::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::ListCard { price }.data(),
    }
}

fn buy_listing_ix(env: &Env, buyer: &Pubkey, buyer_ata: &Pubkey, seller: &Pubkey, asset: &Pubkey, expected: u64) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::BuyListing {
            buyer: *buyer,
            config: config_pda(),
            listing: listing_pda(asset),
            seller: *seller,
            asset: *asset,
            collection: env.collection,
            stonk_mint: env.mint,
            buyer_token: *buyer_ata,
            seller_token: get_associated_token_address(seller, &env.mint),
            treasury: env.treasury,
            core_program: mpl_core::ID,
            token_program: spl_token::ID,
            associated_token_program: anchor_spl::associated_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::BuyListing { expected_price: expected }.data(),
    }
}

#[test]
fn exchange_takes_10_percent_half_burned() {
    let Some(mut env) = setup() else { return };
    let (alice, alice_ata) = env.user(100);
    let ix = buy_starter_ix(&env, &alice.pubkey(), &alice_ata, 1);
    env.ok(&[ix], &[&alice]);
    let assets = claim_all(&mut env, &alice, &pack_pda(&alice.pubkey(), 1), 35);
    let card = assets[0];

    let (bob, bob_ata) = env.user(500);

    // Bob cannot list Alice's card.
    let ix = list_ix(&env, &bob.pubkey(), &card, 100 * D);
    env.fails(&[ix], &[&bob], "NotOwner");

    let ix = list_ix(&env, &alice.pubkey(), &card, 100 * D);
    env.ok(&[ix], &[&alice]);
    assert_eq!(env.asset_owner(&card), listing_pda(&card), "card is held by the listing");

    let burned0 = env.config().total_burned;
    let treasury0 = env.balance(&env.treasury);
    let alice0 = env.balance(&alice_ata);

    // Wrong expected price is refused.
    let ix = buy_listing_ix(&env, &bob.pubkey(), &bob_ata, &alice.pubkey(), &card, 90 * D);
    env.fails(&[ix], &[&bob], "PriceChanged");

    let ix = buy_listing_ix(&env, &bob.pubkey(), &bob_ata, &alice.pubkey(), &card, 100 * D);
    env.ok(&[ix], &[&bob]);
    assert_eq!(env.asset_owner(&card), bob.pubkey());
    assert_eq!(env.balance(&bob_ata), 400 * D);
    assert_eq!(env.balance(&alice_ata), alice0 + 90 * D);
    assert_eq!(env.balance(&env.treasury), treasury0 + 5 * D);
    let c = env.config();
    assert_eq!(c.total_burned, burned0 + 5 * D);
    assert_eq!(c.burned_from_trades, 5 * D);
    assert_eq!(c.trades, 1);
    assert!(env.svm.get_account(&listing_pda(&card)).map(|a| a.data.is_empty()).unwrap_or(true));

    // List and cancel returns the card.
    let card2 = assets[1];
    let ix = list_ix(&env, &alice.pubkey(), &card2, 3 * D);
    env.ok(&[ix], &[&alice]);
    let ix = Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::CancelListing {
            seller: alice.pubkey(),
            config: config_pda(),
            listing: listing_pda(&card2),
            asset: card2,
            collection: env.collection,
            core_program: mpl_core::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::CancelListing {}.data(),
    };
    env.ok(&[ix], &[&alice]);
    assert_eq!(env.asset_owner(&card2), alice.pubkey());
}

fn create_match_ix(env: &Env, a: &Pubkey, a_ata: &Pubkey, id: u64) -> Instruction {
    let game = match_pda(id);
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::CreateMatch {
            player_a: *a,
            config: config_pda(),
            game,
            vault: vault_pda(&game),
            stonk_mint: env.mint,
            player_a_token: *a_ata,
            token_program: spl_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::CreateMatch { match_id: id, invited: Pubkey::default() }.data(),
    }
}

fn join_match_ix(env: &Env, b: &Pubkey, b_ata: &Pubkey, id: u64) -> Instruction {
    let game = match_pda(id);
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::JoinMatch {
            player_b: *b,
            config: config_pda(),
            game,
            vault: vault_pda(&game),
            stonk_mint: env.mint,
            player_b_token: *b_ata,
            token_program: spl_token::ID,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::JoinMatch {}.data(),
    }
}

fn settle_ix(env: &Env, signer: &Pubkey, a: &Pubkey, a_ata: &Pubkey, b_ata: &Pubkey, id: u64, result: u8) -> Instruction {
    let game = match_pda(id);
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::SettleMatch {
            settle_authority: *signer,
            config: config_pda(),
            game,
            player_a: *a,
            vault: vault_pda(&game),
            stonk_mint: env.mint,
            player_a_token: *a_ata,
            player_b_token: *b_ata,
            treasury: env.treasury,
            token_program: spl_token::ID,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::SettleMatch { result }.data(),
    }
}

#[test]
fn live_match_pays_winner_45_and_treasury_5() {
    let Some(mut env) = setup() else { return };
    let (a, a_ata) = env.user(100);
    let (b, b_ata) = env.user(100);
    let server = env.server.insecure_clone();
    env.svm.airdrop(&server.pubkey(), 1_000_000_000).unwrap();

    let ix = create_match_ix(&env, &a.pubkey(), &a_ata, 1);
    env.ok(&[ix], &[&a]);
    // Cannot join your own match.
    let ix = join_match_ix(&env, &a.pubkey(), &a_ata, 1);
    env.fails(&[ix], &[&a], "CannotJoinOwnMatch");
    let ix = join_match_ix(&env, &b.pubkey(), &b_ata, 1);
    env.ok(&[ix], &[&b]);
    assert_eq!(env.balance(&vault_pda(&match_pda(1))), 50 * D);

    // Only the game server can settle.
    let ix = settle_ix(&env, &a.pubkey(), &a.pubkey(), &a_ata, &b_ata, 1, 0);
    env.fails(&[ix], &[&a], "Unauthorized");

    let supply0 = env.supply();
    let ix = settle_ix(&env, &server.pubkey(), &a.pubkey(), &a_ata, &b_ata, 1, 0);
    env.ok(&[ix], &[&server]);
    assert_eq!(env.balance(&a_ata), (75 + 45) * D, "A paid 25 and won 45");
    assert_eq!(env.balance(&b_ata), 75 * D);
    assert_eq!(env.balance(&env.treasury), 5 * D, "house take goes to the treasury");
    assert_eq!(env.supply(), supply0, "no burn from matches at current settings");
    let c = env.config();
    assert_eq!(c.matches_settled, 1);
    assert_eq!(c.burned_from_matches, 0);
    assert!(env.svm.get_account(&match_pda(1)).map(|x| x.data.is_empty()).unwrap_or(true));

    // Settled match cannot be settled again.
    let ix = settle_ix(&env, &server.pubkey(), &a.pubkey(), &a_ata, &b_ata, 1, 1);
    assert!(env.send(&[ix], &[&server]).is_err());

    // Draw refunds both.
    let ix = create_match_ix(&env, &a.pubkey(), &a_ata, 2);
    env.ok(&[ix], &[&a]);
    let ix = join_match_ix(&env, &b.pubkey(), &b_ata, 2);
    env.ok(&[ix], &[&b]);
    let ix = settle_ix(&env, &server.pubkey(), &a.pubkey(), &a_ata, &b_ata, 2, 2);
    env.ok(&[ix], &[&server]);
    assert_eq!(env.balance(&a_ata), 120 * D);
    assert_eq!(env.balance(&b_ata), 75 * D);

    // B wins.
    let ix = create_match_ix(&env, &a.pubkey(), &a_ata, 3);
    env.ok(&[ix], &[&a]);
    let ix = join_match_ix(&env, &b.pubkey(), &b_ata, 3);
    env.ok(&[ix], &[&b]);
    let ix = settle_ix(&env, &server.pubkey(), &a.pubkey(), &a_ata, &b_ata, 3, 1);
    env.ok(&[ix], &[&server]);
    assert_eq!(env.balance(&a_ata), 95 * D);
    assert_eq!(env.balance(&b_ata), 95 * D);
    assert_eq!(env.balance(&env.treasury), 10 * D);
}

#[test]
fn match_cancel_and_timeout_refund() {
    let Some(mut env) = setup() else { return };
    let (a, a_ata) = env.user(100);
    let (b, b_ata) = env.user(100);

    // Cancel before anyone joins.
    let ix = create_match_ix(&env, &a.pubkey(), &a_ata, 10);
    env.ok(&[ix], &[&a]);
    assert_eq!(env.balance(&a_ata), 75 * D);
    let game = match_pda(10);
    let ix = Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::CancelMatch {
            player_a: a.pubkey(),
            config: config_pda(),
            game,
            vault: vault_pda(&game),
            stonk_mint: env.mint,
            player_a_token: a_ata,
            token_program: spl_token::ID,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::CancelMatch {}.data(),
    };
    env.ok(&[ix], &[&a]);
    assert_eq!(env.balance(&a_ata), 100 * D);

    // Timeout refund after the server never reports.
    let ix = create_match_ix(&env, &a.pubkey(), &a_ata, 11);
    env.ok(&[ix], &[&a]);
    let ix = join_match_ix(&env, &b.pubkey(), &b_ata, 11);
    env.ok(&[ix], &[&b]);
    let game = match_pda(11);
    let timeout_ix = Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::ClaimTimeout {
            caller: b.pubkey(),
            config: config_pda(),
            game,
            player_a: a.pubkey(),
            vault: vault_pda(&game),
            stonk_mint: env.mint,
            player_a_token: a_ata,
            player_b_token: b_ata,
            token_program: spl_token::ID,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::ClaimTimeout {}.data(),
    };
    env.fails(&[timeout_ix.clone()], &[&b], "NotTimedOut");
    let mut clock: solana_clock::Clock = env.svm.get_sysvar();
    clock.unix_timestamp += 3601;
    env.svm.set_sysvar(&clock);
    env.ok(&[timeout_ix], &[&b]);
    assert_eq!(env.balance(&a_ata), 100 * D);
    assert_eq!(env.balance(&b_ata), 100 * D);
}

#[test]
fn pause_blocks_buying_but_admin_only() {
    let Some(mut env) = setup() else { return };
    let (alice, ata) = env.user(200);
    let pause = |paused: bool, who: &Pubkey| Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::AdminOnly { admin: *who, config: config_pda() }.to_account_metas(None),
        data: stonk_wars::instruction::SetPaused { paused }.data(),
    };
    let ix = pause(true, &alice.pubkey());
    env.fails(&[ix], &[&alice], "Unauthorized");
    let admin = env.admin.insecure_clone();
    env.ok(&[pause(true, &admin.pubkey())], &[&admin]);
    let ix = buy_starter_ix(&env, &alice.pubkey(), &ata, 1);
    env.fails(&[ix], &[&alice], "Paused");
    env.ok(&[pause(false, &admin.pubkey())], &[&admin]);
    let ix = buy_starter_ix(&env, &alice.pubkey(), &ata, 1);
    env.ok(&[ix], &[&alice]);
}
