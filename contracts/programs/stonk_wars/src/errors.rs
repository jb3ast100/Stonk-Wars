use anchor_lang::prelude::*;

#[error_code]
pub enum StonkError {
    #[msg("The dApp is paused")]
    Paused,
    #[msg("Math overflow")]
    MathOverflow,
    #[msg("A basis-point value is above 10000")]
    InvalidBps,
    #[msg("Wild-slot odds must add up to 10000")]
    InvalidOdds,
    #[msg("Base URI is too long")]
    UriTooLong,
    #[msg("Card name is too long")]
    NameTooLong,
    #[msg("Too many cards in the catalog")]
    CatalogFull,
    #[msg("Card ids must be written in order without gaps")]
    CatalogGap,
    #[msg("Unknown card id")]
    UnknownCard,
    #[msg("Invalid rarity")]
    InvalidRarity,
    #[msg("The starter deck must have exactly 35 cards")]
    BadStarter,
    #[msg("The catalog has no card of a rarity a pack needs")]
    EmptyRarity,
    #[msg("Box must hold between 1 and 24 packs")]
    BadBoxSize,
    #[msg("The card collection has not been created yet")]
    NoCollection,
    #[msg("The card collection already exists")]
    CollectionExists,
    #[msg("This pack has already been revealed")]
    AlreadyRevealed,
    #[msg("This pack has not been revealed yet")]
    NotRevealed,
    #[msg("The pack's block has not finished yet. Try again in a second")]
    RandomnessNotReady,
    #[msg("Wrong randomness account for this pack")]
    WrongRandomnessAccount,
    #[msg("Nothing left to claim, or asked for zero cards")]
    NothingToClaim,
    #[msg("Card account does not match the next card in this pack")]
    WrongCardAccount,
    #[msg("Not enough card accounts passed")]
    MissingCardAccounts,
    #[msg("Price must be above zero")]
    ZeroPrice,
    #[msg("The listing price changed")]
    PriceChanged,
    #[msg("This NFT is not a Stonk Wars card")]
    NotStonkCard,
    #[msg("You do not own this card")]
    NotOwner,
    #[msg("Account mismatch")]
    AccountMismatch,
    #[msg("Match is not open")]
    MatchNotOpen,
    #[msg("Match is not in progress")]
    MatchNotActive,
    #[msg("You cannot join your own match")]
    CannotJoinOwnMatch,
    #[msg("This match is invite-only")]
    NotInvited,
    #[msg("Unknown match result")]
    BadResult,
    #[msg("The match has not timed out yet")]
    NotTimedOut,
    #[msg("Only a player in this match can do that")]
    NotAPlayer,
    #[msg("Only the admin can do that")]
    Unauthorized,
    #[msg("Usernames are 3 to 20 characters: letters, numbers and underscore")]
    BadUsername,
    #[msg("You don't have enough copies of that card")]
    NotEnoughCards,
    #[msg("Quantity must be at least 1")]
    ZeroQuantity,
    #[msg("Not enough cards left in this listing")]
    ListingTooSmall,
    #[msg("This pack still has a reveal pending")]
    PackNotRevealed,
    #[msg("Open your pending pack before buying another")]
    PackPending,
    #[msg("No pack is waiting to be opened")]
    NoPendingPack,
    #[msg("Test randomness is only available in test builds")]
    TestRngDisabled,
    #[msg("You have no winnings to claim")]
    NoWinnings,
}
