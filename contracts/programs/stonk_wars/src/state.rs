use anchor_lang::prelude::*;

pub const CONFIG_SEED: &[u8] = b"config";
pub const CATALOG_SEED: &[u8] = b"catalog";
pub const PACK_SEED: &[u8] = b"pack";
pub const PLAYER_SEED: &[u8] = b"player";
pub const NAME_SEED: &[u8] = b"name";
pub const LISTING_SEED: &[u8] = b"listing";
pub const MATCH_SEED: &[u8] = b"match";
pub const VAULT_SEED: &[u8] = b"vault";
/// STONK token account (PDA, owned by the Config PDA) that holds match winnings until players claim them.
pub const PRIZES_SEED: &[u8] = b"prizes";

pub const BPS: u64 = 10_000;
pub const MAX_BASE_URI: usize = 128;
pub const MAX_CARD_NAME: usize = 32;
pub const MAX_CARDS: usize = 200;
pub const STARTER_SIZE: usize = 35;
pub const CARDS_PER_PACK: usize = 6;
pub const MAX_BOX_PACKS: u8 = 24;
pub const MAX_PACK_CARDS: usize = CARDS_PER_PACK * MAX_BOX_PACKS as usize;
pub const MIN_USERNAME: usize = 3;
pub const MAX_USERNAME: usize = 20;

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
        self.total_burned = self.total_burned.checked_add(amount).ok_or_else(|| error!(crate::errors::StonkError::MathOverflow))?;
        let bucket = match source {
            BurnSource::Mint => &mut self.burned_from_mints,
            BurnSource::Trade => &mut self.burned_from_trades,
            BurnSource::Match => &mut self.burned_from_matches,
        };
        *bucket = bucket.checked_add(amount).ok_or_else(|| error!(crate::errors::StonkError::MathOverflow))?;
        Ok(())
    }

    pub fn record_treasury(&mut self, amount: u64) -> Result<()> {
        self.total_to_treasury = self
            .total_to_treasury
            .checked_add(amount)
            .ok_or_else(|| error!(crate::errors::StonkError::MathOverflow))?;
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

/// A booster or box waiting for (or just past) its VRF reveal. On reveal the cards go straight into
/// the owner's Player inventory and stay listed here so the site can show what was pulled.
/// The owner closes it with `close_pack` (refunds the rent), or it is closed automatically by their next purchase.
#[account]
pub struct Pack {
    pub owner: Pubkey,
    pub kind: u8,
    pub nonce: u64,
    /// Legacy (ORAO version): seed of the VRF request.
    pub vrf_seed: [u8; 32],
    pub revealed: bool,
    /// Number of 6-card packs inside (1 for a booster, box_packs for a box).
    pub pack_count: u8,
    pub cards: Vec<u16>,
    pub created_at: i64,
    pub bump: u8,
}

impl Pack {
    pub fn space(pack_count: u8) -> usize {
        8 + 32 + 1 + 8 + 32 + 1 + 1 + 4 + pack_count as usize * CARDS_PER_PACK * 2 + 8 + 1
    }
}

/// A player's account: username, ranked record and card inventory. PDA ["player", wallet].
/// Fixed-size fields come first so the website can read them at fixed offsets; `username` is last.
#[account]
pub struct Player {
    pub owner: Pubkey,
    pub created_at: i64,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    /// Matches refunded by timeout (no result reported).
    pub no_contests: u32,
    pub stonk_staked: u64,
    pub stonk_won: u64,
    pub packs_opened: u32,
    pub cards_owned: u32,
    /// How many copies of each card id this player holds (not counting cards on the exchange).
    pub cards: [u16; MAX_CARDS],
    pub bump: u8,
    pub username: String,
}

impl Player {
    pub const SPACE: usize = 8 + 32 + 8 + 4 * 4 + 8 * 2 + 4 + 4 + 2 * MAX_CARDS + 1 + 4 + MAX_USERNAME;

    pub fn add_cards(&mut self, ids: &[u16]) -> Result<()> {
        for id in ids {
            let slot = self.cards.get_mut(*id as usize).ok_or_else(|| error!(crate::errors::StonkError::UnknownCard))?;
            *slot = slot.checked_add(1).ok_or_else(|| error!(crate::errors::StonkError::MathOverflow))?;
        }
        self.cards_owned = self.cards_owned.saturating_add(ids.len() as u32);
        Ok(())
    }

    pub fn add_card(&mut self, id: u16, qty: u16) -> Result<()> {
        let slot = self.cards.get_mut(id as usize).ok_or_else(|| error!(crate::errors::StonkError::UnknownCard))?;
        *slot = slot.checked_add(qty).ok_or_else(|| error!(crate::errors::StonkError::MathOverflow))?;
        self.cards_owned = self.cards_owned.saturating_add(qty as u32);
        Ok(())
    }

    pub fn remove_card(&mut self, id: u16, qty: u16) -> Result<()> {
        let slot = self.cards.get_mut(id as usize).ok_or_else(|| error!(crate::errors::StonkError::UnknownCard))?;
        *slot = slot.checked_sub(qty).ok_or_else(|| error!(crate::errors::StonkError::NotEnoughCards))?;
        self.cards_owned = self.cards_owned.saturating_sub(qty as u32);
        Ok(())
    }
}

/// Extension stored right after the Player struct (at byte Player::SPACE = 513).
/// [0] pending pack kind (0 none, 1 booster, 2 box), [1] packs inside, [2..10] target slot (u64 LE),
/// [10..16] reserved, [16..24] unclaimed match winnings (u64 LE, raw STONK), [24..32] reserved.
/// Older accounts are grown to the full length the first time they buy a booster or win a match.
pub const PLAYER_EXT_LEN: usize = 32;
/// Byte offset of the unclaimed match winnings (u64 LE) in a Player account, for the website.
pub const UNCLAIMED_OFFSET: usize = Player::SPACE + 16;

/// Unclaimed match winnings (0 if the account is too short to hold them yet).
pub fn read_unclaimed(data: &[u8]) -> u64 {
    if data.len() < UNCLAIMED_OFFSET + 8 {
        return 0;
    }
    u64::from_le_bytes(data[UNCLAIMED_OFFSET..UNCLAIMED_OFFSET + 8].try_into().unwrap())
}

/// Callers must grow the account to Player::SPACE + PLAYER_EXT_LEN first.
pub fn write_unclaimed(data: &mut [u8], amount: u64) {
    data[UNCLAIMED_OFFSET..UNCLAIMED_OFFSET + 8].copy_from_slice(&amount.to_le_bytes());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PendingPack {
    pub kind: u8,
    pub count: u8,
    pub target_slot: u64,
}

impl PendingPack {
    pub fn read(data: &[u8]) -> PendingPack {
        let o = Player::SPACE;
        if data.len() < o + 10 {
            return PendingPack::default();
        }
        PendingPack {
            kind: data[o],
            count: data[o + 1],
            target_slot: u64::from_le_bytes(data[o + 2..o + 10].try_into().unwrap()),
        }
    }

    pub fn write(&self, data: &mut [u8]) {
        let o = Player::SPACE;
        data[o] = self.kind;
        data[o + 1] = self.count;
        data[o + 2..o + 10].copy_from_slice(&self.target_slot.to_le_bytes());
    }
}

/// Reserves a username (lowercased). PDA ["name", lowercase username].
#[account]
pub struct NameRecord {
    pub owner: Pubkey,
    pub bump: u8,
}

impl NameRecord {
    pub const SPACE: usize = 8 + 32 + 1;
}

/// An exchange listing: `quantity` copies of one card at `price` STONK each.
/// The cards are taken out of the seller's inventory while listed. PDA ["listing", seller, nonce u64 LE].
#[account]
pub struct Listing {
    pub seller: Pubkey,
    pub card_id: u16,
    pub quantity: u16,
    /// Price per card, raw STONK units.
    pub price: u64,
    pub nonce: u64,
    pub created_at: i64,
    pub bump: u8,
}

impl Listing {
    pub const SPACE: usize = 8 + 32 + 2 + 2 + 8 + 8 + 8 + 1;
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

/// Byte offsets inside a Player account (8-byte discriminator included), for the website.
pub mod player_offsets {
    pub const OWNER: usize = 8;
    pub const CREATED_AT: usize = 40;
    pub const WINS: usize = 48;
    pub const LOSSES: usize = 52;
    pub const DRAWS: usize = 56;
    pub const NO_CONTESTS: usize = 60;
    pub const STONK_STAKED: usize = 64;
    pub const STONK_WON: usize = 72;
    pub const PACKS_OPENED: usize = 80;
    pub const CARDS_OWNED: usize = 84;
    /// 200 x u16 LE: copies owned of card id 0..199.
    pub const CARDS: usize = 88;
    pub const USERNAME_LEN: usize = 489;
    pub const USERNAME: usize = 493;
}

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

    #[test]
    fn player_offsets_are_stable() {
        use super::player_offsets as o;
        let mut cards = [0u16; MAX_CARDS];
        cards[0] = 0x0102;
        cards[199] = 0x0304;
        let p = Player {
            owner: Pubkey::new_from_array([7; 32]),
            created_at: 11,
            wins: 21,
            losses: 22,
            draws: 23,
            no_contests: 24,
            stonk_staked: 31,
            stonk_won: 32,
            packs_opened: 41,
            cards_owned: 42,
            cards,
            bump: 254,
            username: "jon".into(),
        };
        let mut b = Vec::new();
        anchor_lang::AccountSerialize::try_serialize(&p, &mut b).unwrap();
        let u32at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
        let u64at = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
        assert_eq!(&b[o::OWNER..o::OWNER + 32], &[7u8; 32]);
        assert_eq!(u64at(o::CREATED_AT), 11);
        assert_eq!(u32at(o::WINS), 21);
        assert_eq!(u32at(o::LOSSES), 22);
        assert_eq!(u32at(o::DRAWS), 23);
        assert_eq!(u32at(o::NO_CONTESTS), 24);
        assert_eq!(u64at(o::STONK_STAKED), 31);
        assert_eq!(u64at(o::STONK_WON), 32);
        assert_eq!(u32at(o::PACKS_OPENED), 41);
        assert_eq!(u32at(o::CARDS_OWNED), 42);
        assert_eq!(u16::from_le_bytes([b[o::CARDS], b[o::CARDS + 1]]), 0x0102);
        assert_eq!(u16::from_le_bytes([b[o::CARDS + 398], b[o::CARDS + 399]]), 0x0304);
        assert_eq!(u32at(o::USERNAME_LEN), 3);
        assert_eq!(&b[o::USERNAME..o::USERNAME + 3], b"jon");
        assert!(b.len() + MAX_USERNAME - 3 <= Player::SPACE);
    }
}
