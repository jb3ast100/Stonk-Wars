use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use super::{burn, core_asset_owner_and_collection, not_paused, transfer};
use crate::errors::StonkError;
use crate::fees::split_trade;
use crate::state::*;

fn core_transfer<'info>(
    core_program: &AccountInfo<'info>,
    asset: &AccountInfo<'info>,
    collection: &AccountInfo<'info>,
    payer: &AccountInfo<'info>,
    authority: &AccountInfo<'info>,
    new_owner: &AccountInfo<'info>,
    system_program: &AccountInfo<'info>,
    signer: Option<&[&[&[u8]]]>,
) -> Result<()> {
    let mut b = mpl_core::instructions::TransferV1CpiBuilder::new(core_program);
    b.asset(asset)
        .collection(Some(collection))
        .payer(payer)
        .authority(Some(authority))
        .new_owner(new_owner)
        .system_program(Some(system_program));
    match signer {
        Some(s) => b.invoke_signed(s)?,
        None => b.invoke()?,
    }
    Ok(())
}

#[derive(Accounts)]
pub struct ListCard<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    /// CHECK: Core asset; owner and collection are checked in the handler.
    #[account(mut)]
    pub asset: UncheckedAccount<'info>,
    /// CHECK: checked by address.
    #[account(mut, address = config.collection @ StonkError::NoCollection)]
    pub collection: UncheckedAccount<'info>,
    #[account(
        init, payer = seller, space = Listing::SPACE,
        seeds = [LISTING_SEED, asset.key().as_ref()], bump
    )]
    pub listing: Box<Account<'info, Listing>>,
    /// CHECK: checked by address.
    #[account(address = mpl_core::ID)]
    pub core_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct Listed {
    pub listing: Pubkey,
    pub seller: Pubkey,
    pub asset: Pubkey,
    pub price: u64,
}

/// Put a card up for sale. The card moves into the listing account until sold or cancelled.
pub fn list_card(mut ctx: Context<ListCard>, price: u64) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    require!(price > 0, StonkError::ZeroPrice);
    let a = &mut ctx.accounts;
    let (owner, collection) = core_asset_owner_and_collection(&a.asset.to_account_info())?;
    require_keys_eq!(owner, a.seller.key(), StonkError::NotOwner);
    require!(collection == Some(a.config.collection), StonkError::NotStonkCard);

    core_transfer(
        &a.core_program.to_account_info(),
        &a.asset.to_account_info(),
        &a.collection.to_account_info(),
        &a.seller.to_account_info(),
        &a.seller.to_account_info(),
        &a.listing.to_account_info(),
        &a.system_program.to_account_info(),
        None,
    )?;

    let l = &mut a.listing;
    l.seller = a.seller.key();
    l.asset = a.asset.key();
    l.price = price;
    l.created_at = Clock::get()?.unix_timestamp;
    l.bump = ctx.bumps.listing;
    emit!(Listed { listing: l.key(), seller: l.seller, asset: l.asset, price });
    Ok(())
}

#[derive(Accounts)]
pub struct CancelListing<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        mut, close = seller, has_one = seller @ StonkError::NotOwner, has_one = asset @ StonkError::AccountMismatch,
        seeds = [LISTING_SEED, asset.key().as_ref()], bump = listing.bump
    )]
    pub listing: Box<Account<'info, Listing>>,
    /// CHECK: matches listing.asset.
    #[account(mut)]
    pub asset: UncheckedAccount<'info>,
    /// CHECK: checked by address.
    #[account(mut, address = config.collection @ StonkError::NoCollection)]
    pub collection: UncheckedAccount<'info>,
    /// CHECK: checked by address.
    #[account(address = mpl_core::ID)]
    pub core_program: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
}

/// Take a card off the market and back to the seller's wallet. Works even while paused.
pub fn cancel_listing(mut ctx: Context<CancelListing>) -> Result<()> {
    let a = &ctx.accounts;
    let asset_key = a.asset.key();
    let seeds: &[&[u8]] = &[LISTING_SEED, asset_key.as_ref(), &[a.listing.bump]];
    core_transfer(
        &a.core_program.to_account_info(),
        &a.asset.to_account_info(),
        &a.collection.to_account_info(),
        &a.seller.to_account_info(),
        &a.listing.to_account_info(),
        &a.seller.to_account_info(),
        &a.system_program.to_account_info(),
        Some(&[seeds]),
    )?;
    Ok(())
}

#[derive(Accounts)]
pub struct BuyListing<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        mut, close = seller, has_one = seller @ StonkError::AccountMismatch, has_one = asset @ StonkError::AccountMismatch,
        seeds = [LISTING_SEED, asset.key().as_ref()], bump = listing.bump
    )]
    pub listing: Box<Account<'info, Listing>>,
    /// CHECK: matches listing.seller; receives the listing rent back.
    #[account(mut)]
    pub seller: UncheckedAccount<'info>,
    /// CHECK: matches listing.asset.
    #[account(mut)]
    pub asset: UncheckedAccount<'info>,
    /// CHECK: checked by address.
    #[account(mut, address = config.collection @ StonkError::NoCollection)]
    pub collection: UncheckedAccount<'info>,
    #[account(mut, address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = stonk_mint, token::authority = buyer, token::token_program = token_program)]
    pub buyer_token: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        init_if_needed, payer = buyer,
        associated_token::mint = stonk_mint, associated_token::authority = seller,
        associated_token::token_program = token_program
    )]
    pub seller_token: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, address = config.treasury)]
    pub treasury: Box<InterfaceAccount<'info, TokenAccount>>,
    /// CHECK: checked by address.
    #[account(address = mpl_core::ID)]
    pub core_program: UncheckedAccount<'info>,
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct Sold {
    pub listing: Pubkey,
    pub asset: Pubkey,
    pub seller: Pubkey,
    pub buyer: Pubkey,
    pub price: u64,
    pub to_seller: u64,
    pub burned: u64,
    pub to_treasury: u64,
    pub total_burned: u64,
}

/// Buy a listed card. `expected_price` guards against the price changing under you.
/// The 10% fee comes out of the price: the seller gets 90%, 5% is burned and 5% goes to the treasury.
pub fn buy_listing(mut ctx: Context<BuyListing>, expected_price: u64) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    let a = &mut ctx.accounts;
    let price = a.listing.price;
    require!(price == expected_price, StonkError::PriceChanged);
    let (to_seller, burned, to_treasury) =
        split_trade(price, a.config.trade_fee_bps, a.config.trade_fee_burn_bps).ok_or(error!(StonkError::MathOverflow))?;

    let tp = a.token_program.to_account_info();
    let mint = a.stonk_mint.to_account_info();
    let from = a.buyer_token.to_account_info();
    let buyer = a.buyer.to_account_info();
    let dec = a.config.stonk_decimals;
    transfer(&tp, &mint, &from, &a.seller_token.to_account_info(), &buyer, None, to_seller, dec)?;
    burn(&tp, &mint, &from, &buyer, None, burned)?;
    transfer(&tp, &mint, &from, &a.treasury.to_account_info(), &buyer, None, to_treasury, dec)?;

    let asset_key = a.asset.key();
    let seeds: &[&[u8]] = &[LISTING_SEED, asset_key.as_ref(), &[a.listing.bump]];
    core_transfer(
        &a.core_program.to_account_info(),
        &a.asset.to_account_info(),
        &a.collection.to_account_info(),
        &buyer,
        &a.listing.to_account_info(),
        &buyer,
        &a.system_program.to_account_info(),
        Some(&[seeds]),
    )?;

    a.config.record_burn(burned, BurnSource::Trade)?;
    a.config.record_treasury(to_treasury)?;
    a.config.trades += 1;
    a.config.trade_volume = a.config.trade_volume.saturating_add(price);

    emit!(Sold {
        listing: a.listing.key(),
        asset: asset_key,
        seller: a.seller.key(),
        buyer: a.buyer.key(),
        price,
        to_seller,
        burned,
        to_treasury,
        total_burned: a.config.total_burned,
    });
    Ok(())
}
