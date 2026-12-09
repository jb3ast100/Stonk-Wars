pub mod admin;
pub mod exchange;
pub mod matches;
pub mod packs;
pub mod players;

pub use admin::*;
pub use exchange::*;
pub use matches::*;
pub use packs::*;
pub use players::*;

use anchor_lang::prelude::*;
use anchor_spl::token_interface::{self, Burn, TransferChecked};

use crate::errors::StonkError;
use crate::state::Config;

/// Burn `amount` from `from`, signed by `authority` (a wallet, or a PDA when `signer` is set).
pub(crate) fn burn<'info>(
    token_program: &AccountInfo<'info>,
    mint: &AccountInfo<'info>,
    from: &AccountInfo<'info>,
    authority: &AccountInfo<'info>,
    signer: Option<&[&[&[u8]]]>,
    amount: u64,
) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    let accounts = Burn { mint: mint.clone(), from: from.clone(), authority: authority.clone() };
    let ctx = match signer {
        Some(s) => CpiContext::new_with_signer(token_program.key(), accounts, s),
        None => CpiContext::new(token_program.key(), accounts),
    };
    token_interface::burn(ctx, amount)
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn transfer<'info>(
    token_program: &AccountInfo<'info>,
    mint: &AccountInfo<'info>,
    from: &AccountInfo<'info>,
    to: &AccountInfo<'info>,
    authority: &AccountInfo<'info>,
    signer: Option<&[&[&[u8]]]>,
    amount: u64,
    decimals: u8,
) -> Result<()> {
    if amount == 0 {
        return Ok(());
    }
    let accounts = TransferChecked {
        from: from.clone(),
        mint: mint.clone(),
        to: to.clone(),
        authority: authority.clone(),
    };
    let ctx = match signer {
        Some(s) => CpiContext::new_with_signer(token_program.key(), accounts, s),
        None => CpiContext::new(token_program.key(), accounts),
    };
    token_interface::transfer_checked(ctx, amount, decimals)
}

pub(crate) fn not_paused(cfg: &Config) -> Result<()> {
    require!(!cfg.paused, StonkError::Paused);
    Ok(())
}

