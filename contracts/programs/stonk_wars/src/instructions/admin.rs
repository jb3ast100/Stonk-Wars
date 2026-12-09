use anchor_lang::prelude::*;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::errors::StonkError;
use crate::state::*;

#[derive(AnchorSerialize, AnchorDeserialize, Clone)]
pub struct ConfigParams {
    pub settle_authority: Pubkey,
    pub starter_price: u64,
    pub booster_price: u64,
    pub box_price: u64,
    pub box_packs: u8,
    pub mint_burn_bps: u16,
    pub trade_fee_bps: u16,
    pub trade_fee_burn_bps: u16,
    pub match_entry: u64,
    pub match_rake_bps: u16,
    pub match_rake_burn_bps: u16,
    pub match_timeout_secs: i64,
    pub base_uri: String,
}

fn apply(cfg: &mut Config, p: ConfigParams) -> Result<()> {
    for bps in [p.mint_burn_bps, p.trade_fee_bps, p.trade_fee_burn_bps, p.match_rake_bps, p.match_rake_burn_bps] {
        require!(bps as u64 <= BPS, StonkError::InvalidBps);
    }
    require!(p.base_uri.len() <= MAX_BASE_URI, StonkError::UriTooLong);
    require!(p.box_packs >= 1 && p.box_packs <= MAX_BOX_PACKS, StonkError::BadBoxSize);
    require!(
        p.starter_price > 0 && p.booster_price > 0 && p.box_price > 0 && p.match_entry > 0,
        StonkError::ZeroPrice
    );
    cfg.settle_authority = p.settle_authority;
    cfg.starter_price = p.starter_price;
    cfg.booster_price = p.booster_price;
    cfg.box_price = p.box_price;
    cfg.box_packs = p.box_packs;
    cfg.mint_burn_bps = p.mint_burn_bps;
    cfg.trade_fee_bps = p.trade_fee_bps;
    cfg.trade_fee_burn_bps = p.trade_fee_burn_bps;
    cfg.match_entry = p.match_entry;
    cfg.match_rake_bps = p.match_rake_bps;
    cfg.match_rake_burn_bps = p.match_rake_burn_bps;
    cfg.match_timeout_secs = p.match_timeout_secs;
    cfg.base_uri = p.base_uri;
    Ok(())
}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(init, payer = admin, space = Config::SPACE, seeds = [CONFIG_SEED], bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(init, payer = admin, space = Catalog::SPACE, seeds = [CATALOG_SEED], bump)]
    pub catalog: Box<Account<'info, Catalog>>,
    #[account(mint::token_program = token_program)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(token::mint = stonk_mint, token::token_program = token_program)]
    pub treasury: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

pub fn initialize(mut ctx: Context<Initialize>, params: ConfigParams) -> Result<()> {
    let cfg = &mut ctx.accounts.config;
    cfg.admin = ctx.accounts.admin.key();
    cfg.stonk_mint = ctx.accounts.stonk_mint.key();
    cfg.stonk_decimals = ctx.accounts.stonk_mint.decimals;
    cfg.treasury = ctx.accounts.treasury.key();
    cfg.collection = Pubkey::default();
    cfg.bump = ctx.bumps.config;
    apply(cfg, params)?;

    let cat = &mut ctx.accounts.catalog;
    cat.cards = vec![];
    cat.starter = vec![];
    cat.wild_odds_bps = [5400, 3700, 500, 400];
    cat.bump = ctx.bumps.catalog;
    Ok(())
}

#[derive(Accounts)]
pub struct AdminOnly<'info> {
    pub admin: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = admin @ StonkError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
}

pub fn update_config(mut ctx: Context<AdminOnly>, params: ConfigParams) -> Result<()> {
    apply(&mut ctx.accounts.config, params)
}

pub fn set_paused(mut ctx: Context<AdminOnly>, paused: bool) -> Result<()> {
    ctx.accounts.config.paused = paused;
    Ok(())
}

pub fn set_admin(mut ctx: Context<AdminOnly>, new_admin: Pubkey) -> Result<()> {
    ctx.accounts.config.admin = new_admin;
    Ok(())
}

#[derive(Accounts)]
pub struct SetTreasury<'info> {
    pub admin: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = admin @ StonkError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(token::mint = config.stonk_mint)]
    pub treasury: Box<InterfaceAccount<'info, TokenAccount>>,
}

pub fn set_treasury(mut ctx: Context<SetTreasury>) -> Result<()> {
    ctx.accounts.config.treasury = ctx.accounts.treasury.key();
    Ok(())
}

#[derive(Accounts)]
pub struct EditCatalog<'info> {
    pub admin: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = admin @ StonkError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [CATALOG_SEED], bump = catalog.bump)]
    pub catalog: Box<Account<'info, Catalog>>,
}

/// Write cards starting at `start_id`. Overwrites existing ids and appends new ones in order.
pub fn set_cards(mut ctx: Context<EditCatalog>, start_id: u16, cards: Vec<CardDef>) -> Result<()> {
    let cat = &mut ctx.accounts.catalog;
    require!(start_id as usize <= cat.cards.len(), StonkError::CatalogGap);
    for (i, c) in cards.into_iter().enumerate() {
        require!(c.rarity <= LEGENDARY, StonkError::InvalidRarity);
        require!(c.name.len() <= MAX_CARD_NAME, StonkError::NameTooLong);
        let id = start_id as usize + i;
        require!(id < MAX_CARDS, StonkError::CatalogFull);
        if id < cat.cards.len() {
            cat.cards[id] = c;
        } else {
            cat.cards.push(c);
        }
    }
    Ok(())
}

pub fn set_starter(mut ctx: Context<EditCatalog>, starter: Vec<u16>) -> Result<()> {
    let cat = &mut ctx.accounts.catalog;
    require!(starter.len() == STARTER_SIZE, StonkError::BadStarter);
    for id in &starter {
        require!((*id as usize) < cat.cards.len(), StonkError::UnknownCard);
    }
    cat.starter = starter;
    Ok(())
}

pub fn set_wild_odds(mut ctx: Context<EditCatalog>, odds: [u16; 4]) -> Result<()> {
    let sum: u64 = odds.iter().map(|x| *x as u64).sum();
    require!(sum == BPS, StonkError::InvalidOdds);
    ctx.accounts.catalog.wild_odds_bps = odds;
    Ok(())
}

#[derive(Accounts)]
pub struct CreateCollection<'info> {
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = admin @ StonkError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    /// New Core collection account (fresh keypair, signs this transaction).
    #[account(mut)]
    pub collection: Signer<'info>,
    /// CHECK: checked by address.
    #[account(address = mpl_core::ID)]
    pub core_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

pub fn create_collection(mut ctx: Context<CreateCollection>, name: String, uri: String) -> Result<()> {
    require!(ctx.accounts.config.collection == Pubkey::default(), StonkError::CollectionExists);
    let config_info = ctx.accounts.config.to_account_info();
    mpl_core::instructions::CreateCollectionV2CpiBuilder::new(&ctx.accounts.core_program.to_account_info())
        .collection(&ctx.accounts.collection.to_account_info())
        .update_authority(Some(&config_info))
        .payer(&ctx.accounts.admin.to_account_info())
        .system_program(&ctx.accounts.system_program.to_account_info())
        .name(name)
        .uri(uri)
        .invoke()?;
    ctx.accounts.config.collection = ctx.accounts.collection.key();
    Ok(())
}
