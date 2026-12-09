//! Turns a 64-byte VRF output into the cards of a booster or box.
//! Kept free of Solana types so it can be unit tested on a normal machine.

use crate::state::{CardDef, COMMON, EPIC, LEGENDARY, RARE, UNCOMMON};

/// SplitMix64 stream seeded from all 64 bytes of VRF output.
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(randomness: &[u8; 64]) -> Self {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        for chunk in randomness.chunks_exact(8) {
            let mut w = [0u8; 8];
            w.copy_from_slice(chunk);
            state ^= u64::from_le_bytes(w);
            state = mix(state);
        }
        Self { state }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.state)
    }

    /// Uniform in 0..n (n > 0). Uses 128-bit multiply, so bias is far below anything observable.
    pub fn below(&mut self, n: u64) -> u64 {
        ((self.next_u64() as u128 * n as u128) >> 64) as u64
    }
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Card ids grouped by rarity.
pub struct Buckets {
    pub by_rarity: [Vec<u16>; 5],
}

impl Buckets {
    pub fn new(cards: &[CardDef]) -> Self {
        let mut by_rarity: [Vec<u16>; 5] = Default::default();
        for (id, c) in cards.iter().enumerate() {
            if (c.rarity as usize) < 5 {
                by_rarity[c.rarity as usize].push(id as u16);
            }
        }
        Self { by_rarity }
    }

    pub fn has_all(&self) -> bool {
        self.by_rarity.iter().all(|b| !b.is_empty())
    }

    fn pick(&self, rarity: u8, rng: &mut Rng) -> u16 {
        let b = &self.by_rarity[rarity as usize];
        b[rng.below(b.len() as u64) as usize]
    }
}

/// Wild slot: odds are [Uncommon, Rare, Epic, Legendary] in basis points summing to 10000.
pub fn wild_rarity(roll_bps: u64, odds: &[u16; 4]) -> u8 {
    let mut acc = 0u64;
    let tiers = [UNCOMMON, RARE, EPIC, LEGENDARY];
    for (i, t) in tiers.iter().enumerate() {
        acc += odds[i] as u64;
        if roll_bps < acc {
            return *t;
        }
    }
    LEGENDARY
}

/// One booster: slots 1-4 Common, slot 5 Uncommon, slot 6 wild.
pub fn open_booster(b: &Buckets, odds: &[u16; 4], rng: &mut Rng, out: &mut Vec<u16>) {
    for _ in 0..4 {
        out.push(b.pick(COMMON, rng));
    }
    out.push(b.pick(UNCOMMON, rng));
    let r = wild_rarity(rng.below(10_000), odds);
    out.push(b.pick(r, rng));
}

pub fn open_packs(b: &Buckets, odds: &[u16; 4], randomness: &[u8; 64], packs: u8) -> Vec<u16> {
    let mut rng = Rng::new(randomness);
    let mut out = Vec::with_capacity(packs as usize * 6);
    for _ in 0..packs {
        open_booster(b, odds, &mut rng, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Vec<CardDef> {
        // Same pyramid as the Master Card List: 40 C, 30 U, 15 R, 6 E, 9 L.
        let mut v = vec![];
        for (r, n) in [(COMMON, 40), (UNCOMMON, 30), (RARE, 15), (EPIC, 6), (LEGENDARY, 9)] {
            for _ in 0..n {
                v.push(CardDef { rarity: r, name: String::new() });
            }
        }
        v
    }

    #[test]
    fn booster_layout() {
        let cards = catalog();
        let b = Buckets::new(&cards);
        let odds = [5400, 3700, 500, 400];
        for seed in 0..500u32 {
            let mut r = [0u8; 64];
            r[..4].copy_from_slice(&seed.to_le_bytes());
            let p = open_packs(&b, &odds, &r, 1);
            assert_eq!(p.len(), 6);
            for i in 0..4 {
                assert_eq!(cards[p[i] as usize].rarity, COMMON);
            }
            assert_eq!(cards[p[4] as usize].rarity, UNCOMMON);
            assert!(cards[p[5] as usize].rarity >= UNCOMMON);
        }
    }

    #[test]
    fn wild_odds_match_spec() {
        let cards = catalog();
        let b = Buckets::new(&cards);
        let odds = [5400, 3700, 500, 400];
        let mut counts = [0u32; 5];
        let n = 200_000u32;
        let mut r = [7u8; 64];
        r[0] = 1;
        let mut rng = Rng::new(&r);
        for _ in 0..n {
            let mut out = vec![];
            open_booster(&b, &odds, &mut rng, &mut out);
            counts[cards[out[5] as usize].rarity as usize] += 1;
        }
        let pct = |c: u32| c as f64 * 100.0 / n as f64;
        assert!((pct(counts[1]) - 54.0).abs() < 0.5);
        assert!((pct(counts[2]) - 37.0).abs() < 0.5);
        assert!((pct(counts[3]) - 5.0).abs() < 0.3);
        assert!((pct(counts[4]) - 4.0).abs() < 0.3);
    }

    #[test]
    fn box_is_24_packs() {
        let b = Buckets::new(&catalog());
        let p = open_packs(&b, &[5400, 3700, 500, 400], &[3u8; 64], 24);
        assert_eq!(p.len(), 144);
    }

    #[test]
    fn different_randomness_different_cards() {
        let b = Buckets::new(&catalog());
        let o = [5400, 3700, 500, 400];
        assert_ne!(open_packs(&b, &o, &[1u8; 64], 4), open_packs(&b, &o, &[2u8; 64], 4));
    }

    #[test]
    fn wild_boundaries() {
        let o = [5400, 3700, 500, 400];
        assert_eq!(wild_rarity(0, &o), UNCOMMON);
        assert_eq!(wild_rarity(5399, &o), UNCOMMON);
        assert_eq!(wild_rarity(5400, &o), RARE);
        assert_eq!(wild_rarity(9099, &o), RARE);
        assert_eq!(wild_rarity(9100, &o), EPIC);
        assert_eq!(wild_rarity(9599, &o), EPIC);
        assert_eq!(wild_rarity(9600, &o), LEGENDARY);
        assert_eq!(wild_rarity(9999, &o), LEGENDARY);
    }
}
