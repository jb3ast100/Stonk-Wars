use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};
use mpl_core::types::{Attribute, Attributes, Plugin, PluginAuthorityPair};

use super::{burn, not_paused, transfer};
use crate::errors::StonkError;
use crate::fees::split_mint;
use crate::rng::{open_packs, Buckets};
use crate::state::*;

/// Accounts shared by every purchase: who pays, where the STONK goes.
#[derive(Accounts)]
#[instruction(nonce: u64)]
pub struct BuyStarter<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(seeds = [CATALOG_SEED], bump = catalog.bump)]
    pub catalog: Box<Account<'info, Catalog>>,
    #[account(
        init, payer = buyer, space = Pack::SPACE,
        seeds = [PACK_SEED, buyer.key().as_ref(), &nonce.to_le_bytes()], bump
    )]
    pub pack: Box<Account<'info, Pack>>,
    #[account(mut, address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = stonk_mint, token::authority = buyer, token::token_program = token_program)]
    pub buyer_token: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, address = config.treasury)]
    pub treasury: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct Purchased {
    pub buyer: Pubkey,
    pub pack: Pubkey,
    pub kind: u8,
    pub price: u64,
    pub burned: u64,
    pub to_treasury: u64,
    pub total_burned: u64,
}

#[allow(clippy::too_many_arguments)]
fn take_payment<'info>(
    cfg: &mut Config,
    token_program: &AccountInfo<'info>,
    mint: &AccountInfo<'info>,
    buyer_token: &AccountInfo<'info>,
    treasury: &AccountInfo<'info>,
    buyer: &AccountInfo<'info>,
    price: u64,
) -> Result<(u64, u64)> {
    let (burned, to_treasury) = split_mint(price, cfg.mint_burn_bps).ok_or(error!(StonkError::MathOverflow))?;
    burn(token_program, mint, buyer_token, buyer, None, burned)?;
    transfer(token_program, mint, buyer_token, treasury, buyer, None, to_treasury, cfg.stonk_decimals)?;
    cfg.record_burn(burned, BurnSource::Mint)?;
    cfg.record_treasury(to_treasury)?;
    Ok((burned, to_treasury))
}

pub fn buy_starter(mut ctx: Context<BuyStarter>, nonce: u64) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    require!(ctx.accounts.catalog.starter.len() == STARTER_SIZE, StonkError::BadStarter);
    let a = &mut ctx.accounts;
    let price = a.config.starter_price;
    let (burned, to_treasury) = take_payment(
        &mut a.config,
        &a.token_program.to_account_info(),
        &a.stonk_mint.to_account_info(),
        &a.buyer_token.to_account_info(),
        &a.treasury.to_account_info(),
        &a.buyer.to_account_info(),
        price,
    )?;
    a.config.starters_sold += 1;

    let pack_key = a.pack.key();
    let p = &mut a.pack;
    p.owner = a.buyer.key();
    p.kind = PACK_STARTER;
    p.nonce = nonce;
    p.vrf_seed = pack_key.to_bytes();
    p.revealed = true;
    p.pack_count = 0;
    p.cards = a.catalog.starter.clone();
    p.claimed = 0;
    p.created_at = Clock::get()?.unix_timestamp;
    p.bump = ctx.bumps.pack;

    emit!(Purchased {
        buyer: p.owner,
        pack: pack_key,
        kind: PACK_STARTER,
        price,
        burned,
        to_treasury,
        total_burned: a.config.total_burned,
    });
    Ok(())
}

#[derive(Accounts)]
#[instruction(nonce: u64)]
pub struct BuyPacks<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        init, payer = buyer, space = Pack::SPACE,
        seeds = [PACK_SEED, buyer.key().as_ref(), &nonce.to_le_bytes()], bump
    )]
    pub pack: Box<Account<'info, Pack>>,
    #[account(mut, address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = stonk_mint, token::authority = buyer, token::token_program = token_program)]
    pub buyer_token: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, address = config.treasury)]
    pub treasury: Box<InterfaceAccount<'info, TokenAccount>>,
    /// CHECK: ORAO VRF program.
    #[account(address = orao_solana_vrf::ID)]
    pub vrf_program: UncheckedAccount<'info>,
    /// CHECK: ORAO network state; ORAO checks its seeds.
    #[account(mut)]
    pub vrf_network_state: UncheckedAccount<'info>,
    /// CHECK: ORAO fee treasury; ORAO checks it against the network state.
    #[account(mut)]
    pub vrf_treasury: UncheckedAccount<'info>,
    /// CHECK: ORAO randomness request for seed = this pack's address; ORAO creates it.
    #[account(mut)]
    pub vrf_request: UncheckedAccount<'info>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

/// Buy one booster (`is_box = false`) or one booster box (`is_box = true`).
/// Pays now and asks the ORAO VRF for randomness; call `reveal` once it lands.
pub fn buy_packs(mut ctx: Context<BuyPacks>, nonce: u64, is_box: bool) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    let a = &mut ctx.accounts;
    let (price, kind, count) = if is_box {
        (a.config.box_price, PACK_BOX, a.config.box_packs)
    } else {
        (a.config.booster_price, PACK_BOOSTER, 1)
    };
    let (burned, to_treasury) = take_payment(
        &mut a.config,
        &a.token_program.to_account_info(),
        &a.stonk_mint.to_account_info(),
        &a.buyer_token.to_account_info(),
        &a.treasury.to_account_info(),
        &a.buyer.to_account_info(),
        price,
    )?;
    if is_box {
        a.config.boxes_sold += 1;
    } else {
        a.config.boosters_sold += 1;
    }

    let pack_key = a.pack.key();
    let seed = pack_key.to_bytes();
    {
        let p = &mut a.pack;
        p.owner = a.buyer.key();
        p.kind = kind;
        p.nonce = nonce;
        p.vrf_seed = seed;
        p.revealed = false;
        p.pack_count = count;
        p.cards = vec![];
        p.claimed = 0;
        p.created_at = Clock::get()?.unix_timestamp;
        p.bump = ctx.bumps.pack;
    }

    #[cfg(not(feature = "test-rng"))]
    {
        let cpi = CpiContext::new(
            orao_solana_vrf::ID,
            orao_solana_vrf::cpi::accounts::RequestV2 {
                payer: a.buyer.to_account_info(),
                network_state: a.vrf_network_state.to_account_info(),
                treasury: a.vrf_treasury.to_account_info(),
                request: a.vrf_request.to_account_info(),
                system_program: a.system_program.to_account_info(),
            },
        );
        orao_solana_vrf::cpi::request_v2(cpi, seed)?;
    }

    emit!(Purchased {
        buyer: a.buyer.key(),
        pack: pack_key,
        kind,
        price,
        burned,
        to_treasury,
        total_burned: a.config.total_burned,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct Reveal<'info> {
    #[account(mut, constraint = !pack.revealed @ StonkError::AlreadyRevealed)]
    pub pack: Box<Account<'info, Pack>>,
    #[account(seeds = [CATALOG_SEED], bump = catalog.bump)]
    pub catalog: Box<Account<'info, Catalog>>,
    /// CHECK: ORAO randomness account; address is checked against the pack's seed.
    pub vrf_request: UncheckedAccount<'info>,
}

#[event]
pub struct Revealed {
    pub pack: Pubkey,
    pub owner: Pubkey,
    pub cards: Vec<u16>,
}

fn fill_pack(pack_key: Pubkey, pack: &mut Pack, catalog: &Catalog, randomness: &[u8; 64]) -> Result<()> {
    let buckets = Buckets::new(&catalog.cards);
    require!(buckets.has_all(), StonkError::EmptyRarity);
    pack.cards = open_packs(&buckets, &catalog.wild_odds_bps, randomness, pack.pack_count);
    pack.revealed = true;
    emit!(Revealed { pack: pack_key, owner: pack.owner, cards: pack.cards.clone() });
    Ok(())
}

/// Fix a pack's cards from its VRF result. Anyone can call it; the outcome is set by the VRF.
pub fn reveal(mut ctx: Context<Reveal>) -> Result<()> {
    let pack_key = ctx.accounts.pack.key();
    let pack = &mut ctx.accounts.pack;
    let expected = orao_solana_vrf::randomness_account_address(&orao_solana_vrf::ID, &pack.vrf_seed);
    require_keys_eq!(ctx.accounts.vrf_request.key(), expected, StonkError::WrongRandomnessAccount);
    let info = ctx.accounts.vrf_request.to_account_info();
    require_keys_eq!(*info.owner, orao_solana_vrf::ID, StonkError::RandomnessNotReady);
    let data = info.try_borrow_data()?;
    let acc = orao_solana_vrf::state::RandomnessAccountData::try_deserialize(&mut &data[..])
        .map_err(|_| error!(StonkError::RandomnessNotReady))?;
    let randomness = *acc.fulfilled_randomness().ok_or(error!(StonkError::RandomnessNotReady))?;
    drop(data);
    fill_pack(pack_key, pack, &ctx.accounts.catalog, &randomness)
}

#[derive(Accounts)]
pub struct RevealTest<'info> {
    pub admin: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = admin @ StonkError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, constraint = !pack.revealed @ StonkError::AlreadyRevealed)]
    pub pack: Box<Account<'info, Pack>>,
    #[account(seeds = [CATALOG_SEED], bump = catalog.bump)]
    pub catalog: Box<Account<'info, Catalog>>,
}

/// Local tests only: admin supplies the randomness. Always fails in a normal (deployable) build.
#[allow(unused_variables, unused_mut)]
pub fn reveal_test(mut ctx: Context<RevealTest>, randomness: [u8; 64]) -> Result<()> {
    #[cfg(feature = "test-rng")]
    {
        let k = ctx.accounts.pack.key();
        return fill_pack(k, &mut ctx.accounts.pack, &ctx.accounts.catalog, &randomness);
    }
    #[cfg(not(feature = "test-rng"))]
    return err!(StonkError::TestRngDisabled);
}

#[derive(Accounts)]
pub struct ClaimCards<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(seeds = [CATALOG_SEED], bump = catalog.bump)]
    pub catalog: Box<Account<'info, Catalog>>,
    #[account(mut, has_one = owner @ StonkError::NotOwner, constraint = pack.revealed @ StonkError::NotRevealed)]
    pub pack: Box<Account<'info, Pack>>,
    /// CHECK: the Core collection, checked by address.
    #[account(mut, address = config.collection @ StonkError::NoCollection)]
    pub collection: UncheckedAccount<'info>,
    /// CHECK: checked by address.
    #[account(address = mpl_core::ID)]
    pub core_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct CardMinted {
    pub owner: Pubkey,
    pub asset: Pubkey,
    pub card_id: u16,
    pub pack: Pubkey,
}

/// Mint the next `count` cards of a revealed pack as Metaplex Core NFTs.
/// remaining_accounts = the card asset addresses, PDA ["card", pack, index (u16 LE)], in order.
/// When the last card is minted the pack account closes and its rent goes back to the owner.
pub fn claim_cards<'info>(mut ctx: Context<'info, ClaimCards<'info>>, count: u16) -> Result<()> {
    let a = &mut ctx.accounts;
    let start = a.pack.claimed;
    let total = a.pack.cards.len() as u16;
    require!(count > 0 && start < total, StonkError::NothingToClaim);
    let end = (start + count).min(total);
    require!(ctx.remaining_accounts.len() >= (end - start) as usize, StonkError::MissingCardAccounts);

    let pack_key = a.pack.key();
    let config_seeds: &[&[u8]] = &[CONFIG_SEED, &[a.config.bump]];
    let config_info = a.config.to_account_info();

    for (n, idx) in (start..end).enumerate() {
        let asset = &ctx.remaining_accounts[n];
        let idx_bytes = idx.to_le_bytes();
        let (expected, bump) =
            Pubkey::find_program_address(&[CARD_SEED, pack_key.as_ref(), &idx_bytes], &crate::ID);
        require_keys_eq!(asset.key(), expected, StonkError::WrongCardAccount);

        let card_id = a.pack.cards[idx as usize];
        let def = a.catalog.cards.get(card_id as usize).ok_or(error!(StonkError::UnknownCard))?;
        let asset_seeds: &[&[u8]] = &[CARD_SEED, pack_key.as_ref(), &idx_bytes, &[bump]];

        mpl_core::instructions::CreateV2CpiBuilder::new(&a.core_program.to_account_info())
            .asset(asset)
            .collection(Some(&a.collection.to_account_info()))
            .authority(Some(&config_info))
            .payer(&a.owner.to_account_info())
            .owner(Some(&a.owner.to_account_info()))
            .system_program(&a.system_program.to_account_info())
            .name(def.name.clone())
            .uri(format!("{}{}.json", a.config.base_uri, card_id))
            .plugins(vec![PluginAuthorityPair {
                plugin: Plugin::Attributes(Attributes {
                    attribute_list: vec![
                        Attribute { key: "card_id".into(), value: card_id.to_string() },
                        Attribute { key: "rarity".into(), value: rarity_name(def.rarity).into() },
                    ],
                }),
                authority: None,
            }])
            .invoke_signed(&[config_seeds, asset_seeds])?;

        emit!(CardMinted { owner: a.owner.key(), asset: expected, card_id, pack: pack_key });
    }

    a.config.cards_minted += (end - start) as u64;
    a.pack.claimed = end;
    if end == total {
        a.pack.close(a.owner.to_account_info())?;
    }
    Ok(())
}
