use anchor_lang::prelude::*;

pub const CONFIG_SEED: &[u8] = b"config";
pub const CATALOG_SEED: &[u8] = b"catalog";
pub const PACK_SEED: &[u8] = b"pack";
pub const CARD_SEED: &[u8] = b"card";
pub const LISTING_SEED: &[u8] = b"listing";
pub const MATCH_SEED: &[u8] = b"match";
pub const VAULT_SEED: &[u8] = b"vault";

pub const BPS: u64 = 10_000;
pub const MAX_BASE_URI: usize = 128;
pub const MAX_CARD_NAME: usize = 32;
pub const MAX_CARDS: usize = 200;
pub const STARTER_SIZE: usize = 35;
pub const CARDS_PER_PACK: usize = 6;
pub const MAX_BOX_PACKS: u8 = 24;
pub const MAX_PACK_CARDS: usize = CARDS_PER_PACK * MAX_BOX_PACKS as usize;

/// Rarity codes, stored on-chain and written into each card's Attributes plugin.
pub const COMMON: u8 = 0;
pub const UNCOMMON: u8 = 1;
pub const RARE: u8 = 2;
pub const EPIC: u8 = 3;
pub const LEGENDARY: u8 = 4;

pub fn rarity_name(r: u8) -> &'static str {
    match r {
        COMMON => "Common",
        UNCOMMON => "Uncommon",
        RARE => "Rare",
        EPIC => "Epic",
        _ => "Legendary",
    }
}

/// Global settings and the running totals the website reads.
/// Homepage burn counter = `total_burned` (raw token units; divide by 10^decimals).
#[account]
pub struct Config {
    pub admin: Pubkey,
    /// Game-server key that reports match results.
    pub settle_authority: Pubkey,
    pub stonk_mint: Pubkey,
    pub stonk_decimals: u8,
    /// STONK token account that receives the treasury share of every fee.
    pub treasury: Pubkey,
    /// Metaplex Core collection every card is minted into (default key until created).
    pub collection: Pubkey,

    // Prices, in raw STONK units.
    pub starter_price: u64,
    pub booster_price: u64,
    pub box_price: u64,
    pub box_packs: u8,

    /// Share of every mint payment that is burned (5000 = 50%). The rest goes to the treasury.
    pub mint_burn_bps: u16,
    /// Exchange fee taken out of the sale price (1000 = 10%).
    pub trade_fee_bps: u16,
    /// Share of the exchange fee that is burned (5000 = half the fee).
    pub trade_fee_burn_bps: u16,

    /// Entry fee each player pays for a live match, raw units.
    pub match_entry: u64,
    /// House take out of the pot (1000 = 10%).
    pub match_rake_bps: u16,
    /// Share of the house take that is burned (0 = all to treasury).
    pub match_rake_burn_bps: u16,
    /// After this many seconds an unsettled live match can be refunded by either player.
    pub match_timeout_secs: i64,

    pub paused: bool,

    // ---- Running totals (raw units) ----
    pub total_burned: u64,
    pub burned_from_mints: u64,
    pub burned_from_trades: u64,
    pub burned_from_matches: u64,
    pub total_to_treasury: u64,
    pub starters_sold: u64,
    pub boosters_sold: u64,
    pub boxes_sold: u64,
    pub cards_minted: u64,
    pub trades: u64,
    pub trade_volume: u64,
    pub matches_settled: u64,

    pub base_uri: String,
    pub bump: u8,
}

impl Config {
    pub const SPACE: usize = 8
        + 32 * 5
        + 1
        + 8 * 3
        + 1
        + 2 * 3
        + 8
        + 2 * 2
        + 8
        + 1
        + 8 * 12
        + 4
        + MAX_BASE_URI
        + 1
        + 64; // headroom for future fields

    pub fn record_burn(&mut self, amount: u64, source: BurnSource) -> Result<()> {
        self.total_burned = self.total_burned.checked_add(amount).ok_or(error!(crate::errors::StonkError::MathOverflow))?;
        let bucket = match source {
            BurnSource::Mint => &mut self.burned_from_mints,
            BurnSource::Trade => &mut self.burned_from_trades,
            BurnSource::Match => &mut self.burned_from_matches,
        };
        *bucket = bucket.checked_add(amount).ok_or(error!(crate::errors::StonkError::MathOverflow))?;
        Ok(())
    }

    pub fn record_treasury(&mut self, amount: u64) -> Result<()> {
        self.total_to_treasury = self
            .total_to_treasury
            .checked_add(amount)
            .ok_or(error!(crate::errors::StonkError::MathOverflow))?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub enum BurnSource {
    Mint,
    Trade,
    Match,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, Debug, PartialEq, Eq)]
pub struct CardDef {
    pub rarity: u8,
    pub name: String,
}

/// The card list. A card's id is its index in `cards`.
#[account]
pub struct Catalog {
    pub cards: Vec<CardDef>,
    /// The fixed 35-card starter deck, as card ids.
    pub starter: Vec<u16>,
    /// Booster wild-slot odds in basis points: [Uncommon, Rare, Epic, Legendary]. Must sum to 10000.
    pub wild_odds_bps: [u16; 4],
    pub bump: u8,
}

impl Catalog {
    pub const SPACE: usize =
        8 + 4 + MAX_CARDS * (1 + 4 + MAX_CARD_NAME) + 4 + STARTER_SIZE * 2 + 2 * 4 + 1 + 32;
}

pub const PACK_STARTER: u8 = 0;
pub const PACK_BOOSTER: u8 = 1;
pub const PACK_BOX: u8 = 2;

/// A purchase that has been paid for. Cards are fixed at reveal and then minted in batches.
#[account]
pub struct Pack {
    pub owner: Pubkey,
    pub kind: u8,
    pub nonce: u64,
    /// Seed of the ORAO VRF request (the pack's own address).
    pub vrf_seed: [u8; 32],
    pub revealed: bool,
    /// Number of 6-card packs inside (1 for a booster, box_packs for a box, 0 for a starter).
    pub pack_count: u8,
    pub cards: Vec<u16>,
    pub claimed: u16,
    pub created_at: i64,
    pub bump: u8,
}

impl Pack {
    pub const SPACE: usize = 8 + 32 + 1 + 8 + 32 + 1 + 1 + 4 + MAX_PACK_CARDS * 2 + 2 + 8 + 1 + 16;
}

/// An exchange listing. The card is held by this account until sold or cancelled.
#[account]
pub struct Listing {
    pub seller: Pubkey,
    pub asset: Pubkey,
    pub price: u64,
    pub created_at: i64,
    pub bump: u8,
}

impl Listing {
    pub const SPACE: usize = 8 + 32 + 32 + 8 + 8 + 1 + 16;
}

pub const MATCH_OPEN: u8 = 0;
pub const MATCH_ACTIVE: u8 = 1;

pub const RESULT_PLAYER_A: u8 = 0;
pub const RESULT_PLAYER_B: u8 = 1;
pub const RESULT_DRAW: u8 = 2;

/// Escrow for one live PvP match.
#[account]
pub struct Match {
    pub match_id: u64,
    pub player_a: Pubkey,
    /// Default key until someone joins. If `invited` is set, only that wallet can join.
    pub player_b: Pubkey,
    pub invited: Pubkey,
    /// Entry fee locked in at creation, raw units.
    pub entry: u64,
    pub status: u8,
    pub created_at: i64,
    pub started_at: i64,
    pub bump: u8,
    pub vault_bump: u8,
}

impl Match {
    pub const SPACE: usize = 8 + 8 + 32 * 3 + 8 + 1 + 8 + 8 + 1 + 1 + 16;
}

/// Byte offset of `Config.total_burned` in the account data (8-byte discriminator included).
/// The website reads the burn counter from this offset without an Anchor client.
pub const TOTAL_BURNED_OFFSET: usize = 221;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_burned_offset_is_stable() {
        let cfg = Config {
            admin: Pubkey::default(),
            settle_authority: Pubkey::default(),
            stonk_mint: Pubkey::default(),
            stonk_decimals: 6,
            treasury: Pubkey::default(),
            collection: Pubkey::default(),
            starter_price: 1,
            booster_price: 2,
            box_price: 3,
            box_packs: 24,
            mint_burn_bps: 5000,
            trade_fee_bps: 1000,
            trade_fee_burn_bps: 5000,
            match_entry: 4,
            match_rake_bps: 1000,
            match_rake_burn_bps: 0,
            match_timeout_secs: 7200,
            paused: false,
            total_burned: 0xA1A2_A3A4_A5A6_A7A8,
            burned_from_mints: 0xB1,
            burned_from_trades: 0xB2,
            burned_from_matches: 0xB3,
            total_to_treasury: 0xC1,
            starters_sold: 0,
            boosters_sold: 0,
            boxes_sold: 0,
            cards_minted: 0,
            trades: 0,
            trade_volume: 0,
            matches_settled: 0,
            base_uri: "x".into(),
            bump: 255,
        };
        let mut buf = Vec::new();
        anchor_lang::AccountSerialize::try_serialize(&cfg, &mut buf).unwrap();
        let read = |o: usize| u64::from_le_bytes(buf[o..o + 8].try_into().unwrap());
        assert_eq!(read(TOTAL_BURNED_OFFSET), 0xA1A2_A3A4_A5A6_A7A8);
        assert_eq!(read(TOTAL_BURNED_OFFSET + 8), 0xB1);
        assert_eq!(read(TOTAL_BURNED_OFFSET + 16), 0xB2);
        assert_eq!(read(TOTAL_BURNED_OFFSET + 24), 0xB3);
        assert_eq!(read(TOTAL_BURNED_OFFSET + 32), 0xC1);
        assert!(buf.len() <= Config::SPACE);
    }
}
