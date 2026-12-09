use anchor_lang::prelude::*;

use crate::errors::StonkError;
use crate::state::*;

/// Lowercased username if it is valid (3-20 chars of a-z, 0-9, underscore; any letter case).
pub fn normalize_username(name: &str) -> Option<String> {
    let n = name.len();
    if !(MIN_USERNAME..=MAX_USERNAME).contains(&n) {
        return None;
    }
    if !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return None;
    }
    Some(name.to_ascii_lowercase())
}

#[derive(Accounts)]
#[instruction(username: String)]
pub struct CreatePlayer<'info> {
    #[account(mut)]
    pub owner: Signer<'info>,
    #[account(
        init, payer = owner, space = Player::SPACE + PLAYER_EXT_LEN,
        seeds = [PLAYER_SEED, owner.key().as_ref()], bump
    )]
    pub player: Box<Account<'info, Player>>,
    /// Username reservation. Seeds use the lowercased name, so "Jon" and "jon" collide.
    #[account(
        init, payer = owner, space = NameRecord::SPACE,
        seeds = [NAME_SEED, username.to_ascii_lowercase().as_bytes()], bump
    )]
    pub name_record: Box<Account<'info, NameRecord>>,
    pub system_program: Program<'info, System>,
}

#[event]
pub struct PlayerCreated {
    pub owner: Pubkey,
    pub username: String,
}

/// Create your Stonk Wars account. Needed before buying packs, trading or playing ranked matches.
pub fn create_player(ctx: Context<CreatePlayer>, username: String) -> Result<()> {
    normalize_username(&username).ok_or_else(|| error!(StonkError::BadUsername))?;
    let owner = ctx.accounts.owner.key();
    let p = &mut ctx.accounts.player;
    p.owner = owner;
    p.created_at = Clock::get()?.unix_timestamp;
    p.wins = 0;
    p.losses = 0;
    p.draws = 0;
    p.no_contests = 0;
    p.stonk_staked = 0;
    p.stonk_won = 0;
    p.packs_opened = 0;
    p.cards_owned = 0;
    p.cards = [0; MAX_CARDS];
    p.bump = ctx.bumps.player;
    p.username = username.clone();
    let n = &mut ctx.accounts.name_record;
    n.owner = owner;
    n.bump = ctx.bumps.name_record;
    emit!(PlayerCreated { owner, username });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::normalize_username;

    #[test]
    fn usernames() {
        assert_eq!(normalize_username("Jon_B3ast").as_deref(), Some("jon_b3ast"));
        assert!(normalize_username("ab").is_none());
        assert!(normalize_username("a".repeat(21).as_str()).is_none());
        assert!(normalize_username("bad name").is_none());
        assert!(normalize_username("émoji").is_none());
        assert!(normalize_username("abc").is_some());
    }
}
