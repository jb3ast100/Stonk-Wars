use anchor_lang::prelude::*;
use anchor_spl::token_interface::{self, CloseAccount, Mint, TokenAccount, TokenInterface};

use super::{burn, not_paused, transfer};
use crate::errors::StonkError;
use crate::fees::split_match;
use crate::state::*;

// ---------- create ----------

#[derive(Accounts)]
#[instruction(match_id: u64)]
pub struct CreateMatch<'info> {
    #[account(mut)]
    pub player_a: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    /// Must exist: ranked matches need an account.
    #[account(seeds = [PLAYER_SEED, player_a.key().as_ref()], bump = player_a_account.bump)]
    pub player_a_account: Box<Account<'info, Player>>,
    #[account(
        init, payer = player_a, space = Match::SPACE,
        seeds = [MATCH_SEED, &match_id.to_le_bytes()], bump
    )]
    pub game: Box<Account<'info, Match>>,
    #[account(
        init, payer = player_a,
        seeds = [VAULT_SEED, game.key().as_ref()], bump,
        token::mint = stonk_mint, token::authority = game, token::token_program = token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = stonk_mint, token::authority = player_a, token::token_program = token_program)]
    pub player_a_token: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct MatchCreated {
    pub match_id: u64,
    pub player_a: Pubkey,
    pub invited: Pubkey,
    pub entry: u64,
}

/// Player A opens a match and locks in the entry fee. `invited` = a specific opponent, or the
/// default key (all 1s base58 "111...") to let anyone join.
pub fn create_match(mut ctx: Context<CreateMatch>, match_id: u64, invited: Pubkey) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    let a = &mut ctx.accounts;
    let entry = a.config.match_entry;
    transfer(
        &a.token_program.to_account_info(),
        &a.stonk_mint.to_account_info(),
        &a.player_a_token.to_account_info(),
        &a.vault.to_account_info(),
        &a.player_a.to_account_info(),
        None,
        entry,
        a.config.stonk_decimals,
    )?;
    let g = &mut a.game;
    g.match_id = match_id;
    g.player_a = a.player_a.key();
    g.player_b = Pubkey::default();
    g.invited = invited;
    g.entry = entry;
    g.status = MATCH_OPEN;
    g.created_at = Clock::get()?.unix_timestamp;
    g.started_at = 0;
    g.bump = ctx.bumps.game;
    g.vault_bump = ctx.bumps.vault;
    emit!(MatchCreated { match_id, player_a: g.player_a, invited, entry });
    Ok(())
}

// ---------- join ----------

#[derive(Accounts)]
pub struct JoinMatch<'info> {
    pub player_b: Signer<'info>,
    #[account(seeds = [PLAYER_SEED, player_b.key().as_ref()], bump = player_b_account.bump)]
    pub player_b_account: Box<Account<'info, Player>>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        mut, seeds = [MATCH_SEED, &game.match_id.to_le_bytes()], bump = game.bump,
        constraint = game.status == MATCH_OPEN @ StonkError::MatchNotOpen
    )]
    pub game: Box<Account<'info, Match>>,
    #[account(mut, seeds = [VAULT_SEED, game.key().as_ref()], bump = game.vault_bump)]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = stonk_mint, token::authority = player_b, token::token_program = token_program)]
    pub player_b_token: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

#[event]
pub struct MatchStarted {
    pub match_id: u64,
    pub player_a: Pubkey,
    pub player_b: Pubkey,
}

pub fn join_match(mut ctx: Context<JoinMatch>) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    let a = &mut ctx.accounts;
    let b = a.player_b.key();
    require_keys_neq!(b, a.game.player_a, StonkError::CannotJoinOwnMatch);
    if a.game.invited != Pubkey::default() {
        require_keys_eq!(b, a.game.invited, StonkError::NotInvited);
    }
    transfer(
        &a.token_program.to_account_info(),
        &a.stonk_mint.to_account_info(),
        &a.player_b_token.to_account_info(),
        &a.vault.to_account_info(),
        &a.player_b.to_account_info(),
        None,
        a.game.entry,
        a.config.stonk_decimals,
    )?;
    let g = &mut a.game;
    g.player_b = b;
    g.status = MATCH_ACTIVE;
    g.started_at = Clock::get()?.unix_timestamp;
    emit!(MatchStarted { match_id: g.match_id, player_a: g.player_a, player_b: b });
    Ok(())
}

// ---------- shared payout helpers ----------

fn close_vault<'info>(
    token_program: &AccountInfo<'info>,
    vault: &AccountInfo<'info>,
    rent_to: &AccountInfo<'info>,
    game: &AccountInfo<'info>,
    seeds: &[&[u8]],
) -> Result<()> {
    token_interface::close_account(CpiContext::new_with_signer(
        token_program.key(),
        CloseAccount { account: vault.clone(), destination: rent_to.clone(), authority: game.clone() },
        &[seeds],
    ))
}

// ---------- cancel (nobody joined yet) ----------

#[derive(Accounts)]
pub struct CancelMatch<'info> {
    #[account(mut)]
    pub player_a: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        mut, close = player_a, has_one = player_a @ StonkError::NotAPlayer,
        seeds = [MATCH_SEED, &game.match_id.to_le_bytes()], bump = game.bump,
        constraint = game.status == MATCH_OPEN @ StonkError::MatchNotOpen
    )]
    pub game: Box<Account<'info, Match>>,
    #[account(mut, seeds = [VAULT_SEED, game.key().as_ref()], bump = game.vault_bump)]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = stonk_mint, token::authority = player_a, token::token_program = token_program)]
    pub player_a_token: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

/// Player A backs out before anyone joins and gets the entry back. Works while paused.
pub fn cancel_match(ctx: Context<CancelMatch>) -> Result<()> {
    let a = &ctx.accounts;
    let id = a.game.match_id.to_le_bytes();
    let seeds: &[&[u8]] = &[MATCH_SEED, &id, &[a.game.bump]];
    let tp = a.token_program.to_account_info();
    let game = a.game.to_account_info();
    transfer(
        &tp,
        &a.stonk_mint.to_account_info(),
        &a.vault.to_account_info(),
        &a.player_a_token.to_account_info(),
        &game,
        Some(&[seeds]),
        a.vault.amount,
        a.config.stonk_decimals,
    )?;
    close_vault(&tp, &a.vault.to_account_info(), &a.player_a.to_account_info(), &game, seeds)
}

// ---------- settle / timeout ----------

#[derive(Accounts)]
pub struct SettleMatch<'info> {
    /// The game server's key.
    pub settle_authority: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = settle_authority @ StonkError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        mut, close = player_a,
        seeds = [MATCH_SEED, &game.match_id.to_le_bytes()], bump = game.bump,
        constraint = game.status == MATCH_ACTIVE @ StonkError::MatchNotActive
    )]
    pub game: Box<Account<'info, Match>>,
    /// CHECK: must be game.player_a; gets the account rent back.
    #[account(mut, address = game.player_a @ StonkError::AccountMismatch)]
    pub player_a: UncheckedAccount<'info>,
    #[account(mut, seeds = [PLAYER_SEED, game.player_a.as_ref()], bump = player_a_account.bump)]
    pub player_a_account: Box<Account<'info, Player>>,
    #[account(mut, seeds = [PLAYER_SEED, game.player_b.as_ref()], bump = player_b_account.bump)]
    pub player_b_account: Box<Account<'info, Player>>,
    #[account(mut, seeds = [VAULT_SEED, game.key().as_ref()], bump = game.vault_bump)]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = stonk_mint, token::authority = game.player_a, token::token_program = token_program)]
    pub player_a_token: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = stonk_mint, token::authority = game.player_b, token::token_program = token_program)]
    pub player_b_token: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, address = config.treasury)]
    pub treasury: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

#[event]
pub struct MatchSettled {
    pub match_id: u64,
    pub result: u8,
    pub winner: Pubkey,
    pub payout: u64,
    pub burned: u64,
    pub to_treasury: u64,
    pub total_burned: u64,
}

/// Game server reports the result: 0 = player A won, 1 = player B won, 2 = draw (both refunded).
/// Winner gets 2 x entry minus the house take (45 of 50 STONK at default settings).
pub fn settle_match(mut ctx: Context<SettleMatch>, result: u8) -> Result<()> {
    require!(result <= RESULT_DRAW, StonkError::BadResult);
    let a = &mut ctx.accounts;
    let id = a.game.match_id.to_le_bytes();
    let bump = a.game.bump;
    let seeds: &[&[u8]] = &[MATCH_SEED, &id, &[bump]];
    let tp = a.token_program.to_account_info();
    let mint = a.stonk_mint.to_account_info();
    let vault = a.vault.to_account_info();
    let game = a.game.to_account_info();
    let dec = a.config.stonk_decimals;
    let entry = a.game.entry;

    for p in [&mut a.player_a_account, &mut a.player_b_account] {
        p.stonk_staked = p.stonk_staked.saturating_add(entry);
    }
    match result {
        RESULT_PLAYER_A => {
            a.player_a_account.wins += 1;
            a.player_b_account.losses += 1;
        }
        RESULT_PLAYER_B => {
            a.player_b_account.wins += 1;
            a.player_a_account.losses += 1;
        }
        _ => {
            a.player_a_account.draws += 1;
            a.player_b_account.draws += 1;
        }
    }

    let (winner, payout, burned, to_treasury) = if result == RESULT_DRAW {
        transfer(&tp, &mint, &vault, &a.player_a_token.to_account_info(), &game, Some(&[seeds]), entry, dec)?;
        transfer(&tp, &mint, &vault, &a.player_b_token.to_account_info(), &game, Some(&[seeds]), entry, dec)?;
        (Pubkey::default(), 0, 0, 0)
    } else {
        let (payout, burned, to_treasury) =
            split_match(entry, a.config.match_rake_bps, a.config.match_rake_burn_bps).ok_or_else(|| error!(StonkError::MathOverflow))?;
        let (winner, winner_token) = if result == RESULT_PLAYER_A {
            (a.game.player_a, a.player_a_token.to_account_info())
        } else {
            (a.game.player_b, a.player_b_token.to_account_info())
        };
        transfer(&tp, &mint, &vault, &winner_token, &game, Some(&[seeds]), payout, dec)?;
        let wp = if result == RESULT_PLAYER_A { &mut a.player_a_account } else { &mut a.player_b_account };
        wp.stonk_won = wp.stonk_won.saturating_add(payout);
        burn(&tp, &mint, &vault, &game, Some(&[seeds]), burned)?;
        transfer(&tp, &mint, &vault, &a.treasury.to_account_info(), &game, Some(&[seeds]), to_treasury, dec)?;
        a.config.record_burn(burned, BurnSource::Match)?;
        a.config.record_treasury(to_treasury)?;
        (winner, payout, burned, to_treasury)
    };

    // Anything left over from rounding goes to the treasury so the vault can close.
    a.vault.reload()?;
    let dust = a.vault.amount;
    if dust > 0 {
        transfer(&tp, &mint, &vault, &a.treasury.to_account_info(), &game, Some(&[seeds]), dust, dec)?;
        a.config.record_treasury(dust)?;
    }
    close_vault(&tp, &vault, &a.player_a.to_account_info(), &game, seeds)?;
    a.config.matches_settled += 1;

    emit!(MatchSettled {
        match_id: a.game.match_id,
        result,
        winner,
        payout,
        burned,
        to_treasury,
        total_burned: a.config.total_burned,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct ClaimTimeout<'info> {
    pub caller: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        mut, close = player_a,
        seeds = [MATCH_SEED, &game.match_id.to_le_bytes()], bump = game.bump,
        constraint = game.status == MATCH_ACTIVE @ StonkError::MatchNotActive
    )]
    pub game: Box<Account<'info, Match>>,
    /// CHECK: must be game.player_a; gets the account rent back.
    #[account(mut, address = game.player_a @ StonkError::AccountMismatch)]
    pub player_a: UncheckedAccount<'info>,
    #[account(mut, seeds = [PLAYER_SEED, game.player_a.as_ref()], bump = player_a_account.bump)]
    pub player_a_account: Box<Account<'info, Player>>,
    #[account(mut, seeds = [PLAYER_SEED, game.player_b.as_ref()], bump = player_b_account.bump)]
    pub player_b_account: Box<Account<'info, Player>>,
    #[account(mut, seeds = [VAULT_SEED, game.key().as_ref()], bump = game.vault_bump)]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = stonk_mint, token::authority = game.player_a, token::token_program = token_program)]
    pub player_a_token: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(mut, token::mint = stonk_mint, token::authority = game.player_b, token::token_program = token_program)]
    pub player_b_token: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

/// If the server never reports a result, either player can get both entries refunded after the timeout.
pub fn claim_timeout(ctx: Context<ClaimTimeout>) -> Result<()> {
    ctx.accounts.player_a_account.no_contests += 1;
    ctx.accounts.player_b_account.no_contests += 1;
    let a = &ctx.accounts;
    let caller = a.caller.key();
    require!(caller == a.game.player_a || caller == a.game.player_b, StonkError::NotAPlayer);
    let now = Clock::get()?.unix_timestamp;
    require!(now >= a.game.started_at.saturating_add(a.config.match_timeout_secs), StonkError::NotTimedOut);

    let id = a.game.match_id.to_le_bytes();
    let seeds: &[&[u8]] = &[MATCH_SEED, &id, &[a.game.bump]];
    let tp = a.token_program.to_account_info();
    let mint = a.stonk_mint.to_account_info();
    let vault = a.vault.to_account_info();
    let game = a.game.to_account_info();
    let dec = a.config.stonk_decimals;
    transfer(&tp, &mint, &vault, &a.player_a_token.to_account_info(), &game, Some(&[seeds]), a.game.entry, dec)?;
    let rest = a.vault.amount.saturating_sub(a.game.entry);
    transfer(&tp, &mint, &vault, &a.player_b_token.to_account_info(), &game, Some(&[seeds]), rest, dec)?;
    close_vault(&tp, &vault, &a.player_a.to_account_info(), &game, seeds)
}
