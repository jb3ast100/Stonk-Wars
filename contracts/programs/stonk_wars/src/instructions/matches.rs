use anchor_lang::prelude::*;
use anchor_spl::token_interface::{self, CloseAccount, Mint, TokenAccount, TokenInterface};

use super::{burn, ensure_ext, not_paused, transfer};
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

// ---------- pair two queue tickets (server) ----------

#[derive(Accounts)]
pub struct PairMatch<'info> {
    /// The game server's key. Queue tickets are matches whose `invited` is this key, so no player can
    /// join one directly: only the server can pair them, and only with another paid ticket.
    pub settle_authority: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump, has_one = settle_authority @ StonkError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(
        mut, seeds = [MATCH_SEED, &game.match_id.to_le_bytes()], bump = game.bump,
        constraint = game.status == MATCH_OPEN @ StonkError::MatchNotOpen,
        constraint = game.invited == config.settle_authority @ StonkError::NotInvited
    )]
    pub game: Box<Account<'info, Match>>,
    #[account(mut, seeds = [VAULT_SEED, game.key().as_ref()], bump = game.vault_bump)]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(
        mut, close = player_b,
        seeds = [MATCH_SEED, &other.match_id.to_le_bytes()], bump = other.bump,
        constraint = other.status == MATCH_OPEN @ StonkError::MatchNotOpen,
        constraint = other.invited == config.settle_authority @ StonkError::NotInvited,
        constraint = other.entry == game.entry @ StonkError::AccountMismatch,
        constraint = other.player_a != game.player_a @ StonkError::CannotJoinOwnMatch
    )]
    pub other: Box<Account<'info, Match>>,
    #[account(mut, seeds = [VAULT_SEED, other.key().as_ref()], bump = other.vault_bump)]
    pub other_vault: Box<InterfaceAccount<'info, TokenAccount>>,
    /// CHECK: must be other.player_a; becomes player B and gets the second ticket's rent back.
    #[account(mut, address = other.player_a @ StonkError::AccountMismatch)]
    pub player_b: UncheckedAccount<'info>,
    #[account(seeds = [PLAYER_SEED, other.player_a.as_ref()], bump = player_b_account.bump)]
    pub player_b_account: Box<Account<'info, Player>>,
    #[account(address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    pub token_program: Interface<'info, TokenInterface>,
}

/// Pay-to-queue: each player opens a queue ticket (a match with `invited` = the server key) and pays the
/// entry up front. The server pairs two tickets: the second ticket's stake moves into the first ticket's
/// escrow, its owner becomes player B, and the match goes active. A player can still `cancel_match` their
/// own ticket for a full refund at any time before it is paired.
pub fn pair_match(mut ctx: Context<PairMatch>) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    let a = &mut ctx.accounts;
    let id = a.other.match_id.to_le_bytes();
    let seeds: &[&[u8]] = &[MATCH_SEED, &id, &[a.other.bump]];
    let tp = a.token_program.to_account_info();
    let other = a.other.to_account_info();
    transfer(
        &tp,
        &a.stonk_mint.to_account_info(),
        &a.other_vault.to_account_info(),
        &a.vault.to_account_info(),
        &other,
        Some(&[seeds]),
        a.other_vault.amount,
        a.config.stonk_decimals,
    )?;
    close_vault(&tp, &a.other_vault.to_account_info(), &a.player_b.to_account_info(), &other, seeds)?;
    let b = a.other.player_a;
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

/// Everything a settlement touches.
struct Settle<'a, 'info> {
    config: &'a mut Account<'info, Config>,
    game: &'a Account<'info, Match>,
    pa: &'a mut Account<'info, Player>,
    pb: &'a mut Account<'info, Player>,
    vault: &'a mut InterfaceAccount<'info, TokenAccount>,
    mint: AccountInfo<'info>,
    a_token: AccountInfo<'info>,
    b_token: AccountInfo<'info>,
    treasury: AccountInfo<'info>,
    prizes: AccountInfo<'info>,
    rent_to: AccountInfo<'info>,
    payer: AccountInfo<'info>,
    token_program: AccountInfo<'info>,
    system_program: AccountInfo<'info>,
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

/// Records W-L-D, then: draw = both entries refunded; win = the winner is credited 2 x entry minus the
/// house take (45 of 50 STONK at default settings) as unclaimed winnings held in the prize pool, and the
/// house take goes to the treasury (or is partly burned, per `match_rake_burn_bps`). Closes the vault.
fn settle<'info>(s: Settle<'_, 'info>, result: u8) -> Result<()> {
    require!(result <= RESULT_DRAW, StonkError::BadResult);
    let id = s.game.match_id.to_le_bytes();
    let seeds: &[&[u8]] = &[MATCH_SEED, &id, &[s.game.bump]];
    let game = s.game.to_account_info();
    let vault = s.vault.to_account_info();
    let tp = &s.token_program;
    let mint = &s.mint;
    let dec = s.config.stonk_decimals;
    let entry = s.game.entry;

    for p in [&mut *s.pa, &mut *s.pb] {
        p.stonk_staked = p.stonk_staked.saturating_add(entry);
    }
    match result {
        RESULT_PLAYER_A => {
            s.pa.wins += 1;
            s.pb.losses += 1;
        }
        RESULT_PLAYER_B => {
            s.pb.wins += 1;
            s.pa.losses += 1;
        }
        _ => {
            s.pa.draws += 1;
            s.pb.draws += 1;
        }
    }

    let (winner, payout, burned, to_treasury) = if result == RESULT_DRAW {
        transfer(tp, mint, &vault, &s.a_token, &game, Some(&[seeds]), entry, dec)?;
        transfer(tp, mint, &vault, &s.b_token, &game, Some(&[seeds]), entry, dec)?;
        (Pubkey::default(), 0, 0, 0)
    } else {
        let (payout, burned, to_treasury) =
            split_match(entry, s.config.match_rake_bps, s.config.match_rake_burn_bps).ok_or_else(|| error!(StonkError::MathOverflow))?;
        transfer(tp, mint, &vault, &s.prizes, &game, Some(&[seeds]), payout, dec)?;
        let wp: &mut Account<'info, Player> = if result == RESULT_PLAYER_A { &mut *s.pa } else { &mut *s.pb };
        wp.stonk_won = wp.stonk_won.saturating_add(payout);
        let info = wp.to_account_info();
        ensure_ext(&info, &s.payer, &s.system_program)?;
        {
            let mut d = info.try_borrow_mut_data()?;
            let now = read_unclaimed(&d).checked_add(payout).ok_or_else(|| error!(StonkError::MathOverflow))?;
            write_unclaimed(&mut d, now);
        }
        burn(tp, mint, &vault, &game, Some(&[seeds]), burned)?;
        transfer(tp, mint, &vault, &s.treasury, &game, Some(&[seeds]), to_treasury, dec)?;
        s.config.record_burn(burned, BurnSource::Match)?;
        s.config.record_treasury(to_treasury)?;
        (wp.owner, payout, burned, to_treasury)
    };

    // Anything left over from rounding goes to the treasury so the vault can close.
    s.vault.reload()?;
    let dust = s.vault.amount;
    if dust > 0 {
        transfer(tp, mint, &vault, &s.treasury, &game, Some(&[seeds]), dust, dec)?;
        s.config.record_treasury(dust)?;
    }
    close_vault(tp, &vault, &s.rent_to, &game, seeds)?;
    s.config.matches_settled += 1;

    emit!(MatchSettled {
        match_id: s.game.match_id,
        result,
        winner,
        payout,
        burned,
        to_treasury,
        total_burned: s.config.total_burned,
    });
    Ok(())
}

#[derive(Accounts)]
pub struct SettleMatch<'info> {
    /// The game server's key. Pays the small rent top-up if the winner's account needs to grow.
    #[account(mut)]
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
    #[account(mut, seeds = [PRIZES_SEED], bump)]
    pub prizes: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
    pub system_program: Program<'info, System>,
}

/// The game server, which runs every live match itself, reports the result:
/// 0 = player A won, 1 = player B won, 2 = draw (both refunded). Players cannot report results.
pub fn settle_match(mut ctx: Context<SettleMatch>, result: u8) -> Result<()> {
    let a = &mut ctx.accounts;
    settle(
        Settle {
            mint: a.stonk_mint.to_account_info(),
            a_token: a.player_a_token.to_account_info(),
            b_token: a.player_b_token.to_account_info(),
            treasury: a.treasury.to_account_info(),
            prizes: a.prizes.to_account_info(),
            rent_to: a.player_a.to_account_info(),
            payer: a.settle_authority.to_account_info(),
            token_program: a.token_program.to_account_info(),
            system_program: a.system_program.to_account_info(),
            config: &mut a.config,
            game: &a.game,
            pa: &mut a.player_a_account,
            pb: &mut a.player_b_account,
            vault: &mut a.vault,
        },
        result,
    )
}

// ---------- claim winnings ----------

#[derive(Accounts)]
pub struct ClaimWinnings<'info> {
    pub owner: Signer<'info>,
    #[account(seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PLAYER_SEED, owner.key().as_ref()], bump = player.bump)]
    pub player: Box<Account<'info, Player>>,
    #[account(mut, seeds = [PRIZES_SEED], bump)]
    pub prizes: Box<InterfaceAccount<'info, TokenAccount>>,
    #[account(address = config.stonk_mint)]
    pub stonk_mint: Box<InterfaceAccount<'info, Mint>>,
    #[account(mut, token::mint = stonk_mint, token::authority = owner, token::token_program = token_program)]
    pub owner_token: Box<InterfaceAccount<'info, TokenAccount>>,
    pub token_program: Interface<'info, TokenInterface>,
}

#[event]
pub struct WinningsClaimed {
    pub owner: Pubkey,
    pub amount: u64,
}

/// Pay out all of the caller's unclaimed match winnings from the prize pool. Works while paused.
pub fn claim_winnings(ctx: Context<ClaimWinnings>) -> Result<()> {
    let a = &ctx.accounts;
    let info = a.player.to_account_info();
    let amount = read_unclaimed(&info.try_borrow_data()?);
    require!(amount > 0, StonkError::NoWinnings);
    write_unclaimed(&mut info.try_borrow_mut_data()?, 0);
    let seeds: &[&[u8]] = &[CONFIG_SEED, &[a.config.bump]];
    transfer(
        &a.token_program.to_account_info(),
        &a.stonk_mint.to_account_info(),
        &a.prizes.to_account_info(),
        &a.owner_token.to_account_info(),
        &a.config.to_account_info(),
        Some(&[seeds]),
        amount,
        a.config.stonk_decimals,
    )?;
    emit!(WinningsClaimed { owner: a.owner.key(), amount });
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
