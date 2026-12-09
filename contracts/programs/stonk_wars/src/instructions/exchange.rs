use anchor_lang::prelude::*;
use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use super::{burn, not_paused, transfer};
use crate::errors::StonkError;
use crate::fees::split_trade;
use crate::state::*;

#[derive(Accounts)]
#[instruction(nonce: u64)]
pub struct ListCards<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PLAYER_SEED, seller.key().as_ref()], bump = seller_player.bump)]
    pub seller_player: Box<Account<'info, Player>>,
    #[account(
        init, payer = seller, space = Listing::SPACE,
        seeds = [LISTING_SEED, seller.key().as_ref(), &nonce.to_le_bytes()], bump
    )]
    pub listing: Box<Account<'info, Listing>>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct Listed {
    pub listing: Pubkey,
    pub seller: Pubkey,
    pub card_id: u16,
    pub quantity: u16,
    pub price: u64,
}

/// Put `quantity` copies of a card up for sale at `price` STONK each (raw units).
/// The copies leave the seller's inventory until sold or cancelled.
pub fn list_cards(mut ctx: Context<ListCards>, nonce: u64, card_id: u16, quantity: u16, price: u64) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    require!(price > 0, StonkError::ZeroPrice);
    require!(quantity > 0, StonkError::ZeroQuantity);
    let a = &mut ctx.accounts;
    a.seller_player.remove_card(card_id, quantity)?;
    let key = a.listing.key();
    let l = &mut a.listing;
    l.seller = a.seller.key();
    l.card_id = card_id;
    l.quantity = quantity;
    l.price = price;
    l.nonce = nonce;
    l.created_at = Clock::get()?.unix_timestamp;
    l.bump = ctx.bumps.listing;
    emit!(Listed { listing: key, seller: l.seller, card_id, quantity, price });
    Ok(())
}

#[derive(Accounts)]
pub struct CancelListing<'info> {
    #[account(mut)]
    pub seller: Signer<'info>,
    #[account(mut, seeds = [PLAYER_SEED, seller.key().as_ref()], bump = seller_player.bump)]
    pub seller_player: Box<Account<'info, Player>>,
    #[account(
        mut, close = seller, has_one = seller @ StonkError::NotOwner,
        seeds = [LISTING_SEED, seller.key().as_ref(), &listing.nonce.to_le_bytes()], bump = listing.bump
    )]
    pub listing: Box<Account<'info, Listing>>,
}

/// Take a listing down; the unsold copies go back to the seller. Works even while paused.
pub fn cancel_listing(mut ctx: Context<CancelListing>) -> Result<()> {
    let a = &mut ctx.accounts;
    a.seller_player.add_card(a.listing.card_id, a.listing.quantity)?;
    Ok(())
}

#[derive(Accounts)]
pub struct BuyListing<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PLAYER_SEED, buyer.key().as_ref()], bump = buyer_player.bump)]
    pub buyer_player: Box<Account<'info, Player>>,
    #[account(
        mut, has_one = seller @ StonkError::AccountMismatch,
        seeds = [LISTING_SEED, seller.key().as_ref(), &listing.nonce.to_le_bytes()], bump = listing.bump
    )]
    pub listing: Box<Account<'info, Listing>>,
    /// CHECK: matches listing.seller; gets the listing rent back when it sells out.
    #[account(mut)]
    pub seller: UncheckedAccount<'info>,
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
    pub token_program: Interface<'info, TokenInterface>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct Sold {
    pub listing: Pubkey,
    pub seller: Pubkey,
    pub buyer: Pubkey,
    pub card_id: u16,
    pub quantity: u16,
    pub price_each: u64,
    pub to_seller: u64,
    pub burned: u64,
    pub to_treasury: u64,
    pub total_burned: u64,
}

/// Buy `quantity` copies from a listing. `expected_price` (per card) guards against price changes.
/// The 10% fee comes out of the price: the seller gets 90%, 5% is burned and 5% goes to the treasury.
pub fn buy_listing(mut ctx: Context<BuyListing>, quantity: u16, expected_price: u64) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    require!(quantity > 0, StonkError::ZeroQuantity);
    let a = &mut ctx.accounts;
    let price_each = a.listing.price;
    require!(price_each == expected_price, StonkError::PriceChanged);
    require!(quantity <= a.listing.quantity, StonkError::ListingTooSmall);
    let total = price_each.checked_mul(quantity as u64).ok_or_else(|| error!(StonkError::MathOverflow))?;
    let (to_seller, burned, to_treasury) =
        split_trade(total, a.config.trade_fee_bps, a.config.trade_fee_burn_bps).ok_or_else(|| error!(StonkError::MathOverflow))?;

    let tp = a.token_program.to_account_info();
    let mint = a.stonk_mint.to_account_info();
    let from = a.buyer_token.to_account_info();
    let buyer = a.buyer.to_account_info();
    let dec = a.config.stonk_decimals;
    transfer(&tp, &mint, &from, &a.seller_token.to_account_info(), &buyer, None, to_seller, dec)?;
    burn(&tp, &mint, &from, &buyer, None, burned)?;
    transfer(&tp, &mint, &from, &a.treasury.to_account_info(), &buyer, None, to_treasury, dec)?;

    let card_id = a.listing.card_id;
    a.buyer_player.add_card(card_id, quantity)?;
    a.listing.quantity -= quantity;

    a.config.record_burn(burned, BurnSource::Trade)?;
    a.config.record_treasury(to_treasury)?;
    a.config.trades += 1;
    a.config.trade_volume = a.config.trade_volume.saturating_add(total);

    emit!(Sold {
        listing: a.listing.key(),
        seller: a.seller.key(),
        buyer: a.buyer.key(),
        card_id,
        quantity,
        price_each,
        to_seller,
        burned,
        to_treasury,
        total_burned: a.config.total_burned,
    });

    if a.listing.quantity == 0 {
        a.listing.close(a.seller.to_account_info())?;
    }
    Ok(())
}
