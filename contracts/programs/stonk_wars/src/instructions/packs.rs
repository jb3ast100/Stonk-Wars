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
pub struct BuyPacks<'info> {
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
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

/// Grow an older Player account to Player::SPACE + PLAYER_EXT_LEN bytes (payer covers the few lamports of extra rent).
pub(crate) fn ensure_ext<'info>(player: &AccountInfo<'info>, payer: &AccountInfo<'info>, system: &AccountInfo<'info>) -> Result<()> {
    let want = Player::SPACE + PLAYER_EXT_LEN;
    if player.data_len() >= want {
        return Ok(());
    }
    let need = Rent::get()?.minimum_balance(want).saturating_sub(player.lamports());
    if need > 0 {
        anchor_lang::system_program::transfer(
            CpiContext::new(
                system.key(),
                anchor_lang::system_program::Transfer { from: payer.clone(), to: player.clone() },
            ),
            need,
        )?;
    }
    player.resize(want)?;
    Ok(())
}

/// Buy one booster (`is_box = false`) or one booster box (`is_box = true`).
/// The cards are drawn from the hash of the block this purchase lands in, which nobody knows yet,
/// so call `reveal` in a later transaction (one block later is enough).
pub fn buy_packs(mut ctx: Context<BuyPacks>, is_box: bool) -> Result<()> {
    not_paused(&ctx.accounts.config)?;
    let a = &mut ctx.accounts;
    let player_info = a.player.to_account_info();
    ensure_ext(&player_info, &a.buyer.to_account_info(), &a.system_program.to_account_info())?;
    require!(PendingPack::read(&player_info.try_borrow_data()?).kind == 0, StonkError::PackPending);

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

    let slot = Clock::get()?.slot;
    PendingPack { kind, count, target_slot: slot }.write(&mut player_info.try_borrow_mut_data()?);

    emit!(Purchased {
        buyer: a.buyer.key(),
        pack: a.player.key(),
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
    #[account(mut, seeds = [PLAYER_SEED, player.owner.as_ref()], bump = player.bump)]
    pub player: Box<Account<'info, Player>>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump)]
    pub config: Box<Account<'info, Config>>,
    #[account(seeds = [CATALOG_SEED], bump = catalog.bump)]
    pub catalog: Box<Account<'info, Catalog>>,
    /// CHECK: the SlotHashes sysvar, checked by address and read raw (it is too big to deserialize).
    #[account(address = anchor_lang::pubkey!("SysvarS1otHashes111111111111111111111111111"))]
    pub slot_hashes: UncheckedAccount<'info>,
}

#[event]
pub struct Revealed {
    pub pack: Pubkey,
    pub owner: Pubkey,
    pub cards: Vec<u16>,
}

#[event]
pub struct RevealRetargeted {
    pub player: Pubkey,
    pub new_target_slot: u64,
}

/// Find `slot` in the raw SlotHashes data: u64 count, then (slot u64, hash [u8; 32]) newest first.
pub fn find_slot_hash(data: &[u8], slot: u64) -> Option<[u8; 32]> {
    if data.len() < 8 {
        return None;
    }
    let n = u64::from_le_bytes(data[0..8].try_into().ok()?) as usize;
    for i in 0..n {
        let o = 8 + i * 40;
        if o + 40 > data.len() {
            return None;
        }
        let s = u64::from_le_bytes(data[o..o + 8].try_into().ok()?);
        if s == slot {
            let mut h = [0u8; 32];
            h.copy_from_slice(&data[o + 8..o + 40]);
            return Some(h);
        }
        if s < slot {
            return None;
        }
    }
    None
}

fn open_pending(
    player_key: Pubkey,
    player_info: &AccountInfo,
    player: &mut Player,
    config: &mut Config,
    catalog: &Catalog,
    pending: PendingPack,
    randomness: &[u8; 64],
) -> Result<()> {
    let buckets = Buckets::new(&catalog.cards);
    require!(buckets.has_all(), StonkError::EmptyRarity);
    let cards = open_packs(&buckets, &catalog.wild_odds_bps, randomness, pending.count);
    player.add_cards(&cards)?;
    player.packs_opened += pending.count as u32;
    config.cards_minted += cards.len() as u64;
    PendingPack::default().write(&mut player_info.try_borrow_mut_data()?);
    emit!(Revealed { pack: player_key, owner: player.owner, cards });
    Ok(())
}

/// Open the pending booster or box. Anyone can call it; the result is fixed by the block hash.
/// If the block is too old to look up (about 3 minutes), it re-targets the current block instead,
/// so call it again.
pub fn reveal(mut ctx: Context<Reveal>) -> Result<()> {
    let a = &mut ctx.accounts;
    let player_key = a.player.key();
    let player_info = a.player.to_account_info();
    let pending = PendingPack::read(&player_info.try_borrow_data()?);
    require!(pending.kind != 0, StonkError::NoPendingPack);
    let now = Clock::get()?.slot;
    require!(now > pending.target_slot, StonkError::RandomnessNotReady);

    let hash = {
        let data = a.slot_hashes.try_borrow_data()?;
        find_slot_hash(&data, pending.target_slot)
    };
    let Some(hash) = hash else {
        // Too old (or skipped slot): pick a new, still-unknown block.
        PendingPack { target_slot: now, ..pending }.write(&mut player_info.try_borrow_mut_data()?);
        emit!(RevealRetargeted { player: player_key, new_target_slot: now });
        return Ok(());
    };
    let mut randomness = [0u8; 64];
    randomness[..32].copy_from_slice(&hash);
    randomness[32..].copy_from_slice(player_key.as_ref());
    randomness[..4].iter_mut().zip(a.player.packs_opened.to_le_bytes()).for_each(|(x, y)| *x ^= y);
    open_pending(player_key, &player_info, &mut a.player, &mut a.config, &a.catalog, pending, &randomness)
}

#[derive(Accounts)]
pub struct RevealTest<'info> {
    pub admin: Signer<'info>,
    #[account(mut, seeds = [CONFIG_SEED], bump = config.bump, has_one = admin @ StonkError::Unauthorized)]
    pub config: Box<Account<'info, Config>>,
    #[account(mut, seeds = [PLAYER_SEED, player.owner.as_ref()], bump = player.bump)]
    pub player: Box<Account<'info, Player>>,
    #[account(seeds = [CATALOG_SEED], bump = catalog.bump)]
    pub catalog: Box<Account<'info, Catalog>>,
}

/// Local tests only: admin supplies the randomness. Always fails in a normal (deployable) build.
#[allow(unused_variables, unused_mut)]
pub fn reveal_test(mut ctx: Context<RevealTest>, randomness: [u8; 64]) -> Result<()> {
    #[cfg(feature = "test-rng")]
    {
        let a = &mut ctx.accounts;
        let player_key = a.player.key();
        let player_info = a.player.to_account_info();
        let pending = PendingPack::read(&player_info.try_borrow_data()?);
        require!(pending.kind != 0, StonkError::NoPendingPack);
        return open_pending(player_key, &player_info, &mut a.player, &mut a.config, &a.catalog, pending, &randomness);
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

/// Close a revealed pack account left over from the previous (ORAO) version and get its rent back.
pub fn close_pack(_ctx: Context<ClosePack>) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sysvar(entries: &[(u64, u8)]) -> Vec<u8> {
        let mut d = (entries.len() as u64).to_le_bytes().to_vec();
        for (s, h) in entries {
            d.extend_from_slice(&s.to_le_bytes());
            d.extend_from_slice(&[*h; 32]);
        }
        d
    }

    #[test]
    fn finds_slot_hashes_newest_first() {
        let d = sysvar(&[(105, 5), (104, 4), (102, 2)]);
        assert_eq!(find_slot_hash(&d, 105), Some([5; 32]));
        assert_eq!(find_slot_hash(&d, 102), Some([2; 32]));
        assert_eq!(find_slot_hash(&d, 103), None, "skipped slot");
        assert_eq!(find_slot_hash(&d, 106), None, "not produced yet");
        assert_eq!(find_slot_hash(&d, 90), None, "expired");
        assert_eq!(find_slot_hash(&d[..30], 104), None, "truncated data");
        assert_eq!(find_slot_hash(&[], 1), None);
    }

    #[test]
    fn pending_pack_round_trips_after_player_data() {
        let mut d = vec![7u8; Player::SPACE + PLAYER_EXT_LEN];
        let p = PendingPack { kind: PACK_BOX, count: 24, target_slot: 123_456_789 };
        p.write(&mut d);
        assert_eq!(PendingPack::read(&d), p);
        assert!(d[..Player::SPACE].iter().all(|b| *b == 7), "player bytes untouched");
        assert_eq!(PendingPack::read(&d[..Player::SPACE]), PendingPack::default(), "old accounts read as empty");
    }
}
