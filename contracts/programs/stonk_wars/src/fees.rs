//! Fee splits. Pure functions so the numbers can be unit tested.

use crate::state::BPS;

fn bps_of(amount: u64, bps: u16) -> Option<u64> {
    let v = (amount as u128).checked_mul(bps as u128)? / BPS as u128;
    u64::try_from(v).ok()
}

/// Mint payment -> (burned, to treasury).
pub fn split_mint(price: u64, burn_bps: u16) -> Option<(u64, u64)> {
    let burn = bps_of(price, burn_bps)?;
    Some((burn, price.checked_sub(burn)?))
}

/// Exchange sale -> (to seller, burned, to treasury). The fee comes out of the price.
pub fn split_trade(price: u64, fee_bps: u16, fee_burn_bps: u16) -> Option<(u64, u64, u64)> {
    let fee = bps_of(price, fee_bps)?;
    let burn = bps_of(fee, fee_burn_bps)?;
    let treasury = fee.checked_sub(burn)?;
    Some((price.checked_sub(fee)?, burn, treasury))
}

/// Settled match -> (to winner, burned, to treasury).
pub fn split_match(entry: u64, rake_bps: u16, rake_burn_bps: u16) -> Option<(u64, u64, u64)> {
    let pot = entry.checked_mul(2)?;
    let rake = bps_of(pot, rake_bps)?;
    let burn = bps_of(rake, rake_burn_bps)?;
    Some((pot.checked_sub(rake)?, burn, rake.checked_sub(burn)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    const D: u64 = 1_000_000; // 6 decimals

    #[test]
    fn mint_splits_half_and_half() {
        assert_eq!(split_mint(100 * D, 5000), Some((50 * D, 50 * D)));
        assert_eq!(split_mint(20 * D, 5000), Some((10 * D, 10 * D)));
        assert_eq!(split_mint(432 * D, 5000), Some((216 * D, 216 * D)));
        // Odd raw amounts never lose a unit.
        let (b, t) = split_mint(7, 5000).unwrap();
        assert_eq!(b + t, 7);
    }

    #[test]
    fn trade_fee_is_ten_percent_half_burned() {
        assert_eq!(split_trade(100 * D, 1000, 5000), Some((90 * D, 5 * D, 5 * D)));
        let (s, b, t) = split_trade(33, 1000, 5000).unwrap();
        assert_eq!(s + b + t, 33);
    }

    #[test]
    fn match_pays_45_and_house_takes_5() {
        // Jon's choice: the whole house take goes to the treasury.
        assert_eq!(split_match(25 * D, 1000, 0), Some((45 * D, 0, 5 * D)));
        // A 50/50 split is one setting away.
        assert_eq!(split_match(25 * D, 1000, 5000), Some((45 * D, 2_500_000, 2_500_000)));
    }
}
