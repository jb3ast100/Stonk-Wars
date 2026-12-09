use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use super::{burn, not_paused, transfer};
use crate::errors::StonkError;
use crate::fees::split_mint;
use crate::rng::{open_packs, Buckets};
use crate::state::*;

#[derive(Accounts)]
pub struct BuyStarter<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(seeds = [CATALOG_SEED], bump = catalog.bump)]
    pub catalog: Box<Account<'info, Catalog>>,
    #[account(mut, seeds = [PLAYER_SEED, buyer.key().as_ref()], bump = player.bump)]
    pub player: Box<Account<'info, Player>>,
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
    let (burned, to_treasury) = split_mint(price, cfg.mint_burn_bps).ok_or_else(|| error!(StonkError::MathOverflow))?;
    burn(token_program, mint, buyer_token, buyer, None, burned)?;
    transfer(token_program, mint, buyer_token, treasury, buyer, None, to_treasury, cfg.stonk_decimals)?;
    cfg.record_burn(burned, BurnSource::Mint)?;
    cfg.record_treasury(to_treasury)?;
    Ok((burned, to_treasury))
}

/// Buy the 35-card starter deck. The cards go straight into the buyer's inventory.
pub fn buy_starter(mut ctx: Context<BuyStarter>) -> Result<()> {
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
    a.config.cards_minted += STARTER_SIZE as u64;
    let starter = a.catalog.starter.clone();
    a.player.add_cards(&starter)?;
    a.player.packs_opened += 1;

    emit!(Purchased {
        buyer: a.buyer.key(),
        pack: a.player.key(),
        kind: PACK_STARTER,
        price,
        burned,
        to_treasury,
        total_burned: a.config.total_burned,
    });
    emit!(Revealed { pack: a.player.key(), owner: a.buyer.key(), cards: starter });
    Ok(())
}

#[derive(Accounts)]
#[instruction(nonce: u64, is_box: bool)]
pub struct BuyPacks<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    /// Must exist: you need an account to buy.
    #[account(seeds = [PLAYER_SEED, buyer.key().as_ref()], bump = player.bump)]
    pub player: Box<Account<'info, Player>>,
    #[account(
        init, payer = buyer, space = Pack::space(if is_box { config.box_packs } else { 1 }),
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
/// Pays now and asks the ORAO VRF for randomness; call `reveal` once it lands (a few seconds).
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
    #[account(mut, seeds = [PLAYER_SEED, pack.owner.as_ref()], bump = player.bump)]
    pub player: Box<Account<'info, Player>>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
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

fn fill_pack(
    pack_key: Pubkey,
    pack: &mut Pack,
    player: &mut Player,
    config: &mut Config,
    catalog: &Catalog,
    randomness: &[u8; 64],
) -> Result<()> {
    let buckets = Buckets::new(&catalog.cards);
    require!(buckets.has_all(), StonkError::EmptyRarity);
    pack.cards = open_packs(&buckets, &catalog.wild_odds_bps, randomness, pack.pack_count);
    pack.revealed = true;
    player.add_cards(&pack.cards)?;
    player.packs_opened += pack.pack_count as u32;
    config.cards_minted += pack.cards.len() as u64;
    emit!(Revealed { pack: pack_key, owner: pack.owner, cards: pack.cards.clone() });
    Ok(())
}

/// Fix a pack's cards from its VRF result. Anyone can call it; the outcome is set by the VRF.
pub fn reveal(mut ctx: Context<Reveal>) -> Result<()> {
    let pack_key = ctx.accounts.pack.key();
    let pack = &ctx.accounts.pack;
    let expected = orao_solana_vrf::randomness_account_address(&orao_solana_vrf::ID, &pack.vrf_seed);
    require_keys_eq!(ctx.accounts.vrf_request.key(), expected, StonkError::WrongRandomnessAccount);
    let info = ctx.accounts.vrf_request.to_account_info();
    require_keys_eq!(*info.owner, orao_solana_vrf::ID, StonkError::RandomnessNotReady);
    let data = info.try_borrow_data()?;
    let acc = orao_solana_vrf::state::RandomnessAccountData::try_deserialize(&mut &data[..])
        .map_err(|_| error!(StonkError::RandomnessNotReady))?;
    let randomness = *acc.fulfilled_randomness().ok_or_else(|| error!(StonkError::RandomnessNotReady))?;
    drop(data);
    let a = &mut ctx.accounts;
    fill_pack(pack_key, &mut a.pack, &mut a.player, &mut a.config, &a.catalog, &randomness)
}

#[derive(Accounts)]
pub struct RevealTest<'info> {
    pub admin: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = admin @ StonkError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, constraint = !pack.revealed @ StonkError::AlreadyRevealed)]
    pub pack: Box<Account<'info, Pack>>,
    #[account(mut, seeds = [PLAYER_SEED, pack.owner.as_ref()], bump = player.bump)]
    pub player: Box<Account<'info, Player>>,
    #[account(seeds = [CATALOG_SEED], bump = catalog.bump)]
    pub catalog: Box<Account<'info, Catalog>>,
}

/// Local tests only: admin supplies the randomness. Always fails in a normal (deployable) build.
#[allow(unused_variables, unused_mut)]
pub fn reveal_test(mut ctx: Context<RevealTest>, randomness: [u8; 64]) -> Result<()> {
    #[cfg(feature = "test-rng")]
    {
        let k = ctx.accounts.pack.key();
        let a = &mut ctx.accounts;
        return fill_pack(k, &mut a.pack, &mut a.player, &mut a.config, &a.catalog, &randomness);
    }
    #[cfg(not(feature = "test-rng"))]
    return err!(StonkError::TestRngDisabled);
}

#[derive(Accounts)]
pub struct ClosePack<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(mut, close = owner, has_one = owner @ StonkError::NotOwner, constraint = pack.revealed @ StonkError::PackNotRevealed)]
    pub pack: Box<Account<'info, Pack>>,
}

/// Close a revealed pack and get its rent back. The cards are already in the inventory.
pub fn close_pack(_ctx: Context<ClosePack>) -> Result<()> {
    Ok(())
}
