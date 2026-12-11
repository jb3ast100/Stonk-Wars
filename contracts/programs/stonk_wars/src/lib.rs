//! Stonk Wars on-chain economy.
//!
//! * Player accounts: username, ranked W-L-D record and card inventory in one PDA per wallet.
//! * Packs: starter decks, boosters and booster boxes paid in STONK. 50% of every payment is
//!   burned and 50% goes to the treasury. Booster cards are drawn from the hash of the
//!   block the purchase lands in and go straight into the player's on-chain inventory.
//! * Exchange: list cards for STONK. 10% fee per sale (5% burned, 5% to the treasury).
//! * Live PvP escrow: each player stakes 25 STONK. The game server runs the match and reports the
//!   result; the winner is credited 45 (claimed from the prize pool with `claim_winnings`) and the
//!   house keeps 5.
//! * `Config.total_burned` is the running total of STONK burned through the dApp.

use anchor_lang::prelude::*;

pub mod errors;
pub mod fees;
pub mod instructions;
pub mod rng;
pub mod state;

use instructions::*;
use state::CardDef;

declare_id!("FZJuCBgfpbnaHJaCL1k6or5R236eWHppPs4vcv2DhRXg");

#[program]
pub mod stonk_wars {
    use super::*;

    // ----- admin -----
    pub fn initialize(ctx: Context<Initialize>, params: ConfigParams) -> Result<()> {
        instructions::admin::initialize(ctx, params)
    }
    pub fn update_config(ctx: Context<AdminOnly>, params: ConfigParams) -> Result<()> {
        instructions::admin::update_config(ctx, params)
    }
    pub fn set_paused(ctx: Context<AdminOnly>, paused: bool) -> Result<()> {
        instructions::admin::set_paused(ctx, paused)
    }
    pub fn set_admin(ctx: Context<AdminOnly>, new_admin: Pubkey) -> Result<()> {
        instructions::admin::set_admin(ctx, new_admin)
    }
    pub fn set_treasury(ctx: Context<SetTreasury>) -> Result<()> {
        instructions::admin::set_treasury(ctx)
    }
    pub fn set_cards(ctx: Context<EditCatalog>, start_id: u16, cards: Vec<CardDef>) -> Result<()> {
        instructions::admin::set_cards(ctx, start_id, cards)
    }
    pub fn set_starter(ctx: Context<EditCatalog>, starter: Vec<u16>) -> Result<()> {
        instructions::admin::set_starter(ctx, starter)
    }
    pub fn set_wild_odds(ctx: Context<EditCatalog>, odds: [u16; 4]) -> Result<()> {
        instructions::admin::set_wild_odds(ctx, odds)
    }

    // ----- player accounts -----
    pub fn create_player(ctx: Context<CreatePlayer>, username: String) -> Result<()> {
        instructions::players::create_player(ctx, username)
    }

    // ----- packs -----
    pub fn buy_starter(ctx: Context<BuyStarter>) -> Result<()> {
        instructions::packs::buy_starter(ctx)
    }
    pub fn buy_packs(ctx: Context<BuyPacks>, is_box: bool) -> Result<()> {
        instructions::packs::buy_packs(ctx, is_box)
    }
    pub fn reveal(ctx: Context<Reveal>) -> Result<()> {
        instructions::packs::reveal(ctx)
    }
    pub fn reveal_test(ctx: Context<RevealTest>, randomness: [u8; 64]) -> Result<()> {
        instructions::packs::reveal_test(ctx, randomness)
    }
    pub fn close_pack(ctx: Context<ClosePack>) -> Result<()> {
        instructions::packs::close_pack(ctx)
    }

    // ----- exchange -----
    pub fn list_cards(ctx: Context<ListCards>, nonce: u64, card_id: u16, quantity: u16, price: u64) -> Result<()> {
        instructions::exchange::list_cards(ctx, nonce, card_id, quantity, price)
    }
    pub fn cancel_listing(ctx: Context<CancelListing>) -> Result<()> {
        instructions::exchange::cancel_listing(ctx)
    }
    pub fn buy_listing(ctx: Context<BuyListing>, quantity: u16, expected_price: u64) -> Result<()> {
        instructions::exchange::buy_listing(ctx, quantity, expected_price)
    }

    // ----- live PvP escrow -----
    pub fn create_match(ctx: Context<CreateMatch>, match_id: u64, invited: Pubkey) -> Result<()> {
        instructions::matches::create_match(ctx, match_id, invited)
    }
    pub fn join_match(ctx: Context<JoinMatch>) -> Result<()> {
        instructions::matches::join_match(ctx)
    }
    pub fn pair_match(ctx: Context<PairMatch>) -> Result<()> {
        instructions::matches::pair_match(ctx)
    }
    pub fn cancel_match(ctx: Context<CancelMatch>) -> Result<()> {
        instructions::matches::cancel_match(ctx)
    }
    pub fn settle_match(ctx: Context<SettleMatch>, result: u8) -> Result<()> {
        instructions::matches::settle_match(ctx, result)
    }
    pub fn claim_timeout(ctx: Context<ClaimTimeout>) -> Result<()> {
        instructions::matches::claim_timeout(ctx)
    }
    pub fn claim_winnings(ctx: Context<ClaimWinnings>) -> Result<()> {
        instructions::matches::claim_winnings(ctx)
    }
    pub fn init_prize_pool(ctx: Context<InitPrizePool>) -> Result<()> {
        instructions::admin::init_prize_pool(ctx)
    }
}
