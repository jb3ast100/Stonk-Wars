//! End-to-end tests against the compiled program in LiteSVM.
//!
//! Needs target/deploy/stonk_wars.so built with `--features test-rng` (CI builds it).
//! Without it the tests print a note and pass, unless REQUIRE_SBF=1 is set (CI sets it).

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
#[allow(dead_code)]
fn pack_pda(owner: &Pubkey, nonce: u64) -> Pubkey {
    pda(&[PACK_SEED, owner.as_ref(), &nonce.to_le_bytes()])
}
fn player_pda(owner: &Pubkey) -> Pubkey {
    pda(&[PLAYER_SEED, owner.as_ref()])
}
fn name_pda(name: &str) -> Pubkey {
    pda(&[NAME_SEED, name.to_ascii_lowercase().as_bytes()])
}
fn listing_pda(seller: &Pubkey, nonce: u64) -> Pubkey {
    pda(&[LISTING_SEED, seller.as_ref(), &nonce.to_le_bytes()])
}
fn match_pda(id: u64) -> Pubkey {
    pda(&[MATCH_SEED, &id.to_le_bytes()])
}
fn vault_pda(game: &Pubkey) -> Pubkey {
    pda(&[VAULT_SEED, game.as_ref()])
}
fn prizes_pda() -> Pubkey {
    pda(&[PRIZES_SEED])
}

fn binary() -> Option<Vec<u8>> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    match std::fs::read(root.join("../../target/deploy/stonk_wars.so")) {
        Ok(p) => Some(p),
        Err(_) => {
            if std::env::var("REQUIRE_SBF").is_ok() {
                panic!("program binary missing");
            }
            eprintln!("skipping: build target/deploy/stonk_wars.so with --features test-rng first");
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

    fn player(&self, owner: &Pubkey) -> Player {
        let a = self.svm.get_account(&player_pda(owner)).expect("player account");
        Player::try_deserialize(&mut &a.data[..]).unwrap()
    }

    fn create_player(&mut self, kp: &Keypair, name: &str) -> Result<(), String> {
        let ix = Instruction {
            program_id: stonk_wars::ID,
            accounts: stonk_wars::accounts::CreatePlayer {
                owner: kp.pubkey(),
                player: player_pda(&kp.pubkey()),
                name_record: name_pda(name),
                system_program: SYSTEM,
            }
            .to_account_metas(None),
            data: stonk_wars::instruction::CreatePlayer { username: name.into() }.data(),
        };
        self.send(&[ix], &[kp])
    }

    fn pending(&self, owner: &Pubkey) -> PendingPack {
        let a = self.svm.get_account(&player_pda(owner)).expect("player account");
        PendingPack::read(&a.data)
    }

    fn slot(&self) -> u64 {
        self.svm.get_sysvar::<solana_clock::Clock>().slot
    }

    fn next_slot(&mut self, n: u64) {
        let s = self.slot();
        self.svm.warp_to_slot(s + n);
    }

    /// New wallet with SOL, `stonk` whole STONK in its ATA and a player account.
    fn user(&mut self, stonk: u64) -> (Keypair, Pubkey) {
        let (kp, ata) = self.wallet(stonk);
        let name = format!("p{}", &kp.pubkey().to_string()[..10]);
        self.create_player(&kp, &name).unwrap();
        (kp, ata)
    }

    /// New wallet with SOL and STONK but no player account.
    fn wallet(&mut self, stonk: u64) -> (Keypair, Pubkey) {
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
    let prog = binary()?;
    let mut svm = LiteSVM::new();
    svm.add_program(stonk_wars::ID, &prog).unwrap();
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
    let mut env = Env { svm, admin, server, mint, treasury };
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

    // prize pool for match winnings
    let ix = Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::InitPrizePool {
            admin: admin.pubkey(),
            config: config_pda(),
            stonk_mint: mint,
            prizes: prizes_pda(),
            token_program: spl_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::InitPrizePool {}.data(),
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

    Some(env)
}

fn buy_starter_ix(env: &Env, buyer: &Pubkey, ata: &Pubkey) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::BuyStarter {
            buyer: *buyer,
            config: config_pda(),
            catalog: catalog_pda(),
            player: player_pda(buyer),
            stonk_mint: env.mint,
            buyer_token: *ata,
            treasury: env.treasury,
            token_program: spl_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::BuyStarter {}.data(),
    }
}

fn buy_packs_ix(env: &Env, buyer: &Pubkey, ata: &Pubkey, is_box: bool) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::BuyPacks {
            buyer: *buyer,
            config: config_pda(),
            player: player_pda(buyer),
            stonk_mint: env.mint,
            buyer_token: *ata,
            treasury: env.treasury,
            token_program: spl_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::BuyPacks { is_box }.data(),
    }
}

const SLOT_HASHES: Pubkey = anchor_lang::pubkey!("SysvarS1otHashes111111111111111111111111111");

fn reveal_ix(owner: &Pubkey) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::Reveal {
            player: player_pda(owner),
            config: config_pda(),
            catalog: catalog_pda(),
            slot_hashes: SLOT_HASHES,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::Reveal {}.data(),
    }
}

fn reveal_test_ix(env: &Env, owner: &Pubkey, seed: u8) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::RevealTest {
            admin: env.admin.pubkey(),
            config: config_pda(),
            player: player_pda(owner),
            catalog: catalog_pda(),
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::RevealTest { randomness: [seed; 64] }.data(),
    }
}

/// Cards gained between two inventory snapshots, by id.
fn gained(before: &Player, after: &Player) -> Vec<(usize, u16)> {
    (0..before.cards.len())
        .filter(|&i| after.cards[i] > before.cards[i])
        .map(|i| (i, after.cards[i] - before.cards[i]))
        .collect()
}

/// Checks the 4 Common + 1 Uncommon + 1 wild layout per pack, as inventory counts.
fn check_layout(got: &[(usize, u16)], packs: u16) {
    let total: u16 = got.iter().map(|g| g.1).sum();
    assert_eq!(total, 6 * packs);
    let common: u16 = got.iter().filter(|g| g.0 < 40).map(|g| g.1).sum();
    let uncommon: u16 = got.iter().filter(|g| (40..70).contains(&g.0)).map(|g| g.1).sum();
    assert_eq!(common, 4 * packs, "slots 1-4 are Common and the wild slot is never Common");
    assert!(uncommon >= packs, "slot 5 is Uncommon");
}

#[test]
fn accounts_have_unique_usernames() {
    let Some(mut env) = setup() else { return };
    let (a, _) = env.wallet(0);
    let (b, _) = env.wallet(0);
    let (c, _) = env.wallet(0);
    env.create_player(&a, "Jon_B3ast").unwrap();
    let p = env.player(&a.pubkey());
    assert_eq!(p.username, "Jon_B3ast");
    assert_eq!((p.wins, p.losses, p.draws), (0, 0, 0));
    // Same name in another case is taken.
    assert!(env.create_player(&b, "jon_b3ast").is_err());
    // Bad names are refused.
    let e = env.create_player(&c, "no spaces").unwrap_err();
    assert!(e.contains("BadUsername"), "{e}");
    assert!(env.create_player(&c, "ab").is_err());
    // One account per wallet.
    assert!(env.create_player(&a, "another_name").is_err());
    env.create_player(&b, "player_two").unwrap();
}

#[test]
fn starter_deck_goes_into_inventory_and_burns_half() {
    let Some(mut env) = setup() else { return };
    let (alice, alice_ata) = env.user(1000);
    let supply0 = env.supply();
    let lamports0 = env.svm.get_account(&alice.pubkey()).unwrap().lamports;

    let ix = buy_starter_ix(&env, &alice.pubkey(), &alice_ata);
    env.ok(&[ix], &[&alice]);
    assert_eq!(env.balance(&alice_ata), 900 * D);
    assert_eq!(env.balance(&env.treasury), 50 * D);
    assert_eq!(env.supply(), supply0 - 50 * D);
    let c = env.config();
    assert_eq!(c.total_burned, 50 * D);
    assert_eq!(c.burned_from_mints, 50 * D);
    assert_eq!(c.starters_sold, 1);
    assert_eq!(c.cards_minted, 35);

    let p = env.player(&alice.pubkey());
    assert_eq!(p.cards_owned, 35);
    let starter: Vec<u16> = (0..24).chain(40..48).chain(70..73).collect();
    for id in &starter {
        assert_eq!(p.cards[*id as usize], 1, "card {id}");
    }
    assert_eq!(p.cards.iter().map(|x| *x as u32).sum::<u32>(), 35);
    // Only the network fee is spent in SOL: no per-card rent.
    let spent = lamports0 - env.svm.get_account(&alice.pubkey()).unwrap().lamports;
    assert!(spent < 100_000, "starter cost {spent} lamports");

    // A second starter stacks copies.
    let ix = buy_starter_ix(&env, &alice.pubkey(), &alice_ata);
    env.ok(&[ix], &[&alice]);
    assert_eq!(env.player(&alice.pubkey()).cards[0], 2);
}

#[test]
fn buying_needs_an_account() {
    let Some(mut env) = setup() else { return };
    let (bob, ata) = env.wallet(500);
    let ix = buy_starter_ix(&env, &bob.pubkey(), &ata);
    env.fails(&[ix], &[&bob], "AccountNotInitialized");
    assert_eq!(env.balance(&ata), 500 * D);
}

#[test]
fn booster_reveals_from_a_later_block_hash() {
    let Some(mut env) = setup() else { return };
    let (alice, ata) = env.user(1000);
    env.next_slot(5);

    env.ok(&[buy_packs_ix(&env, &alice.pubkey(), &ata, false)], &[&alice]);
    assert_eq!(env.balance(&ata), 980 * D);
    assert_eq!(env.config().total_burned, 10 * D);
    let p = env.pending(&alice.pubkey());
    assert_eq!((p.kind, p.count, p.target_slot), (PACK_BOOSTER, 1, env.slot()));
    // No Pack account and no deposit: the Player account only grew by the 16-byte extension.
    let acct = env.svm.get_account(&player_pda(&alice.pubkey())).unwrap();
    assert_eq!(acct.data.len(), Player::SPACE + PLAYER_EXT_LEN);

    // One pending pack at a time.
    env.fails(&[buy_packs_ix(&env, &alice.pubkey(), &ata, false)], &[&alice], "PackPending");
    // Same block: its hash is not known yet.
    env.fails(&[reveal_ix(&alice.pubkey())], &[&alice], "RandomnessNotReady");

    env.next_slot(1);
    let before = env.player(&alice.pubkey());
    let bob = Keypair::new();
    env.svm.airdrop(&bob.pubkey(), 1_000_000_000).unwrap();
    env.ok(&[reveal_ix(&alice.pubkey())], &[&bob]); // anyone can crank it
    let after = env.player(&alice.pubkey());
    check_layout(&gained(&before, &after), 1);
    assert_eq!(after.cards_owned, before.cards_owned + 6);
    assert_eq!(after.packs_opened, before.packs_opened + 1);
    assert_eq!(env.pending(&alice.pubkey()).kind, 0);
    env.fails(&[reveal_ix(&alice.pubkey())], &[&alice], "NoPendingPack");
}

#[test]
fn expired_block_hash_retargets_instead_of_opening() {
    let Some(mut env) = setup() else { return };
    let (alice, ata) = env.user(1000);
    env.next_slot(5);
    env.ok(&[buy_packs_ix(&env, &alice.pubkey(), &ata, false)], &[&alice]);
    env.next_slot(600); // past the 512 slots SlotHashes keeps
    let before = env.player(&alice.pubkey());
    env.ok(&[reveal_ix(&alice.pubkey())], &[&alice]);
    let p = env.pending(&alice.pubkey());
    assert_eq!((p.kind, p.target_slot), (PACK_BOOSTER, env.slot()));
    assert_eq!(env.player(&alice.pubkey()).cards_owned, before.cards_owned);

    env.next_slot(1);
    env.ok(&[reveal_ix(&alice.pubkey())], &[&alice]);
    check_layout(&gained(&before, &env.player(&alice.pubkey())), 1);
    assert_eq!(env.pending(&alice.pubkey()).kind, 0);
}

#[test]
fn booster_box_opens_24_packs() {
    let Some(mut env) = setup() else { return };
    let (alice, ata) = env.user(1000);
    let admin = env.admin.insecure_clone();

    env.ok(&[buy_packs_ix(&env, &alice.pubkey(), &ata, true)], &[&alice]);
    assert_eq!(env.balance(&ata), (1000 - 432) * D);
    let c = env.config();
    assert_eq!(c.total_burned, 216 * D);
    assert_eq!(c.boxes_sold, 1);
    let before = env.player(&alice.pubkey());
    env.ok(&[reveal_test_ix(&env, &alice.pubkey(), 9)], &[&admin]);
    let after = env.player(&alice.pubkey());
    check_layout(&gained(&before, &after), 24);
    assert_eq!(after.packs_opened, before.packs_opened + 24);
    assert_eq!(env.config().cards_minted, 144);

    // A real reveal of a box also fits in one transaction.
    env.ok(&[buy_packs_ix(&env, &alice.pubkey(), &ata, true)], &[&alice]);
    env.next_slot(1);
    let before = env.player(&alice.pubkey());
    env.ok(&[reveal_ix(&alice.pubkey())], &[&alice]);
    check_layout(&gained(&before, &env.player(&alice.pubkey())), 24);
}

fn list_ix(seller: &Pubkey, nonce: u64, card_id: u16, quantity: u16, price: u64) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::ListCards {
            seller: *seller,
            config: config_pda(),
            seller_player: player_pda(seller),
            listing: listing_pda(seller, nonce),
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::ListCards { nonce, card_id, quantity, price }.data(),
    }
}

fn buy_listing_ix(env: &Env, buyer: &Pubkey, buyer_ata: &Pubkey, seller: &Pubkey, nonce: u64, qty: u16, expected: u64) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::BuyListing {
            buyer: *buyer,
            config: config_pda(),
            buyer_player: player_pda(buyer),
            listing: listing_pda(seller, nonce),
            seller: *seller,
            stonk_mint: env.mint,
            buyer_token: *buyer_ata,
            seller_token: get_associated_token_address(seller, &env.mint),
            treasury: env.treasury,
            token_program: spl_token::ID,
            associated_token_program: anchor_spl::associated_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::BuyListing { quantity: qty, expected_price: expected }.data(),
    }
}

#[test]
fn exchange_moves_cards_and_takes_10_percent_half_burned() {
    let Some(mut env) = setup() else { return };
    let (alice, alice_ata) = env.user(200);
    let ix = buy_starter_ix(&env, &alice.pubkey(), &alice_ata);
    env.ok(&[ix], &[&alice]);
    env.ok(&[buy_starter_ix(&env, &alice.pubkey(), &alice_ata)], &[&alice]);
    assert_eq!(env.player(&alice.pubkey()).cards[5], 2);
    let (bob, bob_ata) = env.user(500);

    // Cannot list more than you own.
    env.fails(&[list_ix(&alice.pubkey(), 1, 5, 3, 50 * D)], &[&alice], "NotEnoughCards");
    // Bob owns no copy of card 5.
    env.fails(&[list_ix(&bob.pubkey(), 1, 5, 1, 50 * D)], &[&bob], "NotEnoughCards");

    env.ok(&[list_ix(&alice.pubkey(), 1, 5, 2, 50 * D)], &[&alice]);
    assert_eq!(env.player(&alice.pubkey()).cards[5], 0, "listed copies leave the inventory");

    let burned0 = env.config().total_burned;
    let treasury0 = env.balance(&env.treasury);
    let alice0 = env.balance(&alice_ata);

    let ix = buy_listing_ix(&env, &bob.pubkey(), &bob_ata, &alice.pubkey(), 1, 1, 40 * D);
    env.fails(&[ix], &[&bob], "PriceChanged");
    let ix = buy_listing_ix(&env, &bob.pubkey(), &bob_ata, &alice.pubkey(), 1, 3, 50 * D);
    env.fails(&[ix], &[&bob], "ListingTooSmall");

    // Buy 1 of 2.
    let ix = buy_listing_ix(&env, &bob.pubkey(), &bob_ata, &alice.pubkey(), 1, 1, 50 * D);
    env.ok(&[ix], &[&bob]);
    assert_eq!(env.player(&bob.pubkey()).cards[5], 1);
    assert_eq!(env.balance(&bob_ata), 450 * D);
    assert_eq!(env.balance(&alice_ata), alice0 + 45 * D);
    assert_eq!(env.balance(&env.treasury), treasury0 + 2_500_000);
    let c = env.config();
    assert_eq!(c.total_burned, burned0 + 2_500_000);
    assert_eq!(c.trades, 1);

    // Buy the last one: the listing closes.
    let ix = buy_listing_ix(&env, &bob.pubkey(), &bob_ata, &alice.pubkey(), 1, 1, 50 * D);
    env.ok(&[ix], &[&bob]);
    assert_eq!(env.player(&bob.pubkey()).cards[5], 2);
    assert!(env.svm.get_account(&listing_pda(&alice.pubkey(), 1)).map(|a| a.data.is_empty()).unwrap_or(true));
    assert_eq!(env.config().total_burned, burned0 + 5 * D);

    // List and cancel returns the copies.
    env.ok(&[list_ix(&alice.pubkey(), 2, 6, 1, 3 * D)], &[&alice]);
    assert_eq!(env.player(&alice.pubkey()).cards[6], 1);
    let cancel = Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::CancelListing {
            seller: alice.pubkey(),
            seller_player: player_pda(&alice.pubkey()),
            listing: listing_pda(&alice.pubkey(), 2),
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::CancelListing {}.data(),
    };
    env.ok(&[cancel], &[&alice]);
    assert_eq!(env.player(&alice.pubkey()).cards[6], 2);
}

fn create_match_ix(env: &Env, a: &Pubkey, a_ata: &Pubkey, id: u64) -> Instruction {
    ticket_ix(env, a, a_ata, id, Pubkey::default())
}

fn ticket_ix(env: &Env, a: &Pubkey, a_ata: &Pubkey, id: u64, invited: Pubkey) -> Instruction {
    let game = match_pda(id);
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::CreateMatch {
            player_a: *a,
            config: config_pda(),
            player_a_account: player_pda(a),
            game,
            vault: vault_pda(&game),
            stonk_mint: env.mint,
            player_a_token: *a_ata,
            token_program: spl_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::CreateMatch { match_id: id, invited }.data(),
    }
}

fn join_match_ix(env: &Env, b: &Pubkey, b_ata: &Pubkey, id: u64) -> Instruction {
    let game = match_pda(id);
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::JoinMatch {
            player_b: *b,
            player_b_account: player_pda(b),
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

#[allow(clippy::too_many_arguments)]
fn settle_ix(env: &Env, signer: &Pubkey, a: &Pubkey, b: &Pubkey, a_ata: &Pubkey, b_ata: &Pubkey, id: u64, result: u8) -> Instruction {
    let game = match_pda(id);
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::SettleMatch {
            settle_authority: *signer,
            config: config_pda(),
            game,
            player_a: *a,
            player_a_account: player_pda(a),
            player_b_account: player_pda(b),
            vault: vault_pda(&game),
            stonk_mint: env.mint,
            player_a_token: *a_ata,
            player_b_token: *b_ata,
            treasury: env.treasury,
            prizes: prizes_pda(),
            token_program: spl_token::ID,
            system_program: SYSTEM,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::SettleMatch { result }.data(),
    }
}

fn claim_ix(env: &Env, owner: &Pubkey, ata: &Pubkey) -> Instruction {
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::ClaimWinnings {
            owner: *owner,
            config: config_pda(),
            player: player_pda(owner),
            prizes: prizes_pda(),
            stonk_mint: env.mint,
            owner_token: *ata,
            token_program: spl_token::ID,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::ClaimWinnings {}.data(),
    }
}

fn unclaimed(env: &Env, owner: &Pubkey) -> u64 {
    read_unclaimed(&env.svm.get_account(&player_pda(owner)).unwrap().data)
}

#[test]
fn live_match_pays_winner_45_and_records_w_l_d() {
    let Some(mut env) = setup() else { return };
    let (a, a_ata) = env.user(100);
    let (b, b_ata) = env.user(100);
    let (nobody, nobody_ata) = env.wallet(100);
    let server = env.server.insecure_clone();
    env.svm.airdrop(&server.pubkey(), 1_000_000_000).unwrap();

    // Ranked matches need an account.
    let ix = create_match_ix(&env, &nobody.pubkey(), &nobody_ata, 99);
    env.fails(&[ix], &[&nobody], "AccountNotInitialized");

    let ix = create_match_ix(&env, &a.pubkey(), &a_ata, 1);
    env.ok(&[ix], &[&a]);
    let ix = join_match_ix(&env, &a.pubkey(), &a_ata, 1);
    env.fails(&[ix], &[&a], "CannotJoinOwnMatch");
    let ix = join_match_ix(&env, &b.pubkey(), &b_ata, 1);
    env.ok(&[ix], &[&b]);
    assert_eq!(env.balance(&vault_pda(&match_pda(1))), 50 * D);

    // Only the game server can settle.
    let ix = settle_ix(&env, &a.pubkey(), &a.pubkey(), &b.pubkey(), &a_ata, &b_ata, 1, 0);
    env.fails(&[ix], &[&a], "Unauthorized");

    let supply0 = env.supply();
    let ix = settle_ix(&env, &server.pubkey(), &a.pubkey(), &b.pubkey(), &a_ata, &b_ata, 1, 0);
    env.ok(&[ix], &[&server]);
    assert_eq!(env.balance(&a_ata), 75 * D, "winnings are credited, not paid, until claimed");
    assert_eq!(unclaimed(&env, &a.pubkey()), 45 * D);
    assert_eq!(env.balance(&prizes_pda()), 45 * D);
    env.fails(&[claim_ix(&env, &b.pubkey(), &b_ata)], &[&b], "NoWinnings");
    env.ok(&[claim_ix(&env, &a.pubkey(), &a_ata)], &[&a]);
    assert_eq!(env.balance(&a_ata), (75 + 45) * D, "A paid 25 and won 45");
    assert_eq!(unclaimed(&env, &a.pubkey()), 0);
    assert_eq!(env.balance(&prizes_pda()), 0);
    env.fails(&[claim_ix(&env, &a.pubkey(), &a_ata)], &[&a], "NoWinnings");
    assert_eq!(env.balance(&b_ata), 75 * D);
    assert_eq!(env.balance(&env.treasury), 5 * D, "house take goes to the treasury");
    assert_eq!(env.supply(), supply0, "no burn from matches at current settings");
    let pa = env.player(&a.pubkey());
    let pb = env.player(&b.pubkey());
    assert_eq!((pa.wins, pa.losses, pa.draws), (1, 0, 0));
    assert_eq!((pb.wins, pb.losses, pb.draws), (0, 1, 0));
    assert_eq!(pa.stonk_won, 45 * D);
    assert_eq!(pa.stonk_staked, 25 * D);

    // Settled match cannot be settled again.
    let ix = settle_ix(&env, &server.pubkey(), &a.pubkey(), &b.pubkey(), &a_ata, &b_ata, 1, 1);
    assert!(env.send(&[ix], &[&server]).is_err());

    // Draw refunds both and records a draw.
    env.ok(&[create_match_ix(&env, &a.pubkey(), &a_ata, 2)], &[&a]);
    env.ok(&[join_match_ix(&env, &b.pubkey(), &b_ata, 2)], &[&b]);
    env.ok(&[settle_ix(&env, &server.pubkey(), &a.pubkey(), &b.pubkey(), &a_ata, &b_ata, 2, 2)], &[&server]);
    assert_eq!(env.balance(&a_ata), 120 * D);
    assert_eq!(env.balance(&b_ata), 75 * D);

    // B wins.
    env.ok(&[create_match_ix(&env, &a.pubkey(), &a_ata, 3)], &[&a]);
    env.ok(&[join_match_ix(&env, &b.pubkey(), &b_ata, 3)], &[&b]);
    env.ok(&[settle_ix(&env, &server.pubkey(), &a.pubkey(), &b.pubkey(), &a_ata, &b_ata, 3, 1)], &[&server]);
    env.ok(&[claim_ix(&env, &b.pubkey(), &b_ata)], &[&b]);
    assert_eq!(env.balance(&a_ata), 95 * D);
    assert_eq!(env.balance(&b_ata), 95 * D);
    assert_eq!(env.balance(&env.treasury), 10 * D);
    let pa = env.player(&a.pubkey());
    let pb = env.player(&b.pubkey());
    assert_eq!((pa.wins, pa.losses, pa.draws), (1, 1, 1));
    assert_eq!((pb.wins, pb.losses, pb.draws), (1, 1, 1));
    assert_eq!(env.config().matches_settled, 3);
}

fn pair_ix(env: &Env, signer: &Pubkey, id: u64, other_id: u64, b: &Pubkey) -> Instruction {
    let (game, other) = (match_pda(id), match_pda(other_id));
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::PairMatch {
            settle_authority: *signer,
            config: config_pda(),
            game,
            vault: vault_pda(&game),
            other,
            other_vault: vault_pda(&other),
            player_b: *b,
            player_b_account: player_pda(b),
            stonk_mint: env.mint,
            token_program: spl_token::ID,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::PairMatch {}.data(),
    }
}

fn cancel_ix(env: &Env, a: &Pubkey, a_ata: &Pubkey, id: u64) -> Instruction {
    let game = match_pda(id);
    Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::CancelMatch {
            player_a: *a,
            config: config_pda(),
            game,
            vault: vault_pda(&game),
            stonk_mint: env.mint,
            player_a_token: *a_ata,
            token_program: spl_token::ID,
        }
        .to_account_metas(None),
        data: stonk_wars::instruction::CancelMatch {}.data(),
    }
}

#[test]
fn queue_tickets_are_paid_up_front_and_paired_by_the_server() {
    let Some(mut env) = setup() else { return };
    let (a, a_ata) = env.user(100);
    let (b, b_ata) = env.user(100);
    let (c, c_ata) = env.user(100);
    let server = env.server.insecure_clone();
    env.svm.airdrop(&server.pubkey(), 1_000_000_000).unwrap();
    let sk = server.pubkey();

    // Each player pays the entry when they join the queue.
    env.ok(&[ticket_ix(&env, &a.pubkey(), &a_ata, 20, sk)], &[&a]);
    env.ok(&[ticket_ix(&env, &b.pubkey(), &b_ata, 21, sk)], &[&b]);
    env.ok(&[ticket_ix(&env, &c.pubkey(), &c_ata, 22, sk)], &[&c]);
    assert_eq!(env.balance(&a_ata), 75 * D);
    assert_eq!(env.balance(&b_ata), 75 * D);

    // Nobody can join a ticket directly, and only the server can pair.
    env.fails(&[join_match_ix(&env, &b.pubkey(), &b_ata, 20)], &[&b], "NotInvited");
    env.fails(&[pair_ix(&env, &a.pubkey(), 20, 21, &b.pubkey())], &[&a], "Unauthorized");
    env.fails(&[pair_ix(&env, &sk, 20, 20, &a.pubkey())], &[&server], "ConstraintDuplicateMutableAccount");

    // A plain open match (not a ticket) can't be pulled into a pairing.
    env.ok(&[create_match_ix(&env, &c.pubkey(), &c_ata, 23)], &[&c]);
    env.fails(&[pair_ix(&env, &sk, 20, 23, &c.pubkey())], &[&server], "NotInvited");
    env.ok(&[cancel_ix(&env, &c.pubkey(), &c_ata, 23)], &[&c]);

    // C leaves the queue before being matched: full refund.
    env.ok(&[cancel_ix(&env, &c.pubkey(), &c_ata, 22)], &[&c]);
    assert_eq!(env.balance(&c_ata), 100 * D);
    env.fails(&[pair_ix(&env, &sk, 20, 22, &c.pubkey())], &[&server], "AccountNotInitialized");

    // The server pairs A and B: B's stake moves into A's escrow and B's ticket closes.
    env.ok(&[pair_ix(&env, &sk, 20, 21, &b.pubkey())], &[&server]);
    assert_eq!(env.balance(&vault_pda(&match_pda(20))), 50 * D);
    assert!(env.svm.get_account(&match_pda(21)).map_or(true, |x| x.lamports == 0));
    assert!(env.svm.get_account(&vault_pda(&match_pda(21))).map_or(true, |x| x.lamports == 0));
    // Paired tickets can't be cancelled or paired again.
    env.fails(&[cancel_ix(&env, &a.pubkey(), &a_ata, 20)], &[&a], "MatchNotOpen");

    env.ok(&[settle_ix(&env, &sk, &a.pubkey(), &b.pubkey(), &a_ata, &b_ata, 20, 1)], &[&server]);
    env.ok(&[claim_ix(&env, &b.pubkey(), &b_ata)], &[&b]);
    assert_eq!(env.balance(&b_ata), 120 * D);
    assert_eq!(env.balance(&a_ata), 75 * D);
    assert_eq!(env.balance(&env.treasury), 5 * D);
}

#[test]
fn match_cancel_and_timeout_refund() {
    let Some(mut env) = setup() else { return };
    let (a, a_ata) = env.user(100);
    let (b, b_ata) = env.user(100);

    env.ok(&[create_match_ix(&env, &a.pubkey(), &a_ata, 10)], &[&a]);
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

    env.ok(&[create_match_ix(&env, &a.pubkey(), &a_ata, 11)], &[&a]);
    env.ok(&[join_match_ix(&env, &b.pubkey(), &b_ata, 11)], &[&b]);
    let game = match_pda(11);
    let timeout_ix = Instruction {
        program_id: stonk_wars::ID,
        accounts: stonk_wars::accounts::ClaimTimeout {
            caller: b.pubkey(),
            config: config_pda(),
            game,
            player_a: a.pubkey(),
            player_a_account: player_pda(&a.pubkey()),
            player_b_account: player_pda(&b.pubkey()),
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
    let pa = env.player(&a.pubkey());
    assert_eq!((pa.wins, pa.losses, pa.draws, pa.no_contests), (0, 0, 0, 1));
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
    env.fails(&[pause(true, &alice.pubkey())], &[&alice], "Unauthorized");
    let admin = env.admin.insecure_clone();
    env.ok(&[pause(true, &admin.pubkey())], &[&admin]);
    env.fails(&[buy_starter_ix(&env, &alice.pubkey(), &ata)], &[&alice], "Paused");
    env.ok(&[pause(false, &admin.pubkey())], &[&admin]);
    env.ok(&[buy_starter_ix(&env, &alice.pubkey(), &ata)], &[&alice]);
}
