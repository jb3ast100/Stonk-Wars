pub mod admin;
pub mod exchange;
pub mod matches;
pub mod packs;

pub use admin::*;
pub use exchange::*;
pub use matches::*;
pub use packs::*;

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

/// Reads owner and collection straight from a Metaplex Core asset account:
/// byte 0 = Key (1 = AssetV1), 1..33 = owner, 33 = update-authority tag (2 = Collection), 34..66 = collection.
pub(crate) fn core_asset_owner_and_collection(asset: &AccountInfo) -> Result<(Pubkey, Option<Pubkey>)> {
    require_keys_eq!(*asset.owner, mpl_core::ID, StonkError::NotStonkCard);
    let data = asset.try_borrow_data()?;
    require!(data.len() >= 66 && data[0] == 1, StonkError::NotStonkCard);
    let owner = Pubkey::try_from(&data[1..33]).map_err(|_| error!(StonkError::NotStonkCard))?;
    let collection = if data[33] == 2 {
        Some(Pubkey::try_from(&data[34..66]).map_err(|_| error!(StonkError::NotStonkCard))?)
    } else {
        None
    };
    Ok((owner, collection))
}
