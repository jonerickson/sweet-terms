pub mod books;
pub mod figures;
pub mod leasing;
pub mod notes;
pub mod shops;

/// Why something a player asked for was not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Taken,
    StillOffended,
    LastWordGiven,
    TooManyLeases,
    CannotAffordDeposit,
    NotLetYet,
    NotYours,
    AlreadyTrading,
    NoShop,
    CannotAffordFitOut,
    NoOption,
    OptionLapsed,
    AlreadyRenewed,
    CannotAffordSurvey,
    NothingCounted,
}

impl Refusal {
    pub const fn message(self) -> &'static str {
        match self {
            Self::Taken => "Somebody else holds the lease on this parcel.",
            Self::StillOffended => "The landlord is not taking your calls today. Try again tomorrow.",
            Self::LastWordGiven => "The landlord has given their last word. Sign it or walk away.",
            Self::TooManyLeases => "You already hold five leases, which is as many as anyone may.",
            Self::CannotAffordDeposit => "You cannot cover the deposit.",
            Self::NotLetYet => "Parcels of this kind are let from a later season.",
            Self::NotYours => "You do not hold the lease on this parcel.",
            Self::AlreadyTrading => "There is already a shop here.",
            Self::NoShop => "There is no shop here to change.",
            Self::CannotAffordFitOut => "You cannot cover the fit-out.",
            Self::NoOption => "This lease has no option to renew.",
            Self::OptionLapsed => "The option to renew has lapsed.",
            Self::AlreadyRenewed => "You have already taken up the option.",
            Self::CannotAffordSurvey => "You cannot cover the surveyor's fee.",
            Self::NothingCounted => "Nobody has been counted past this door yet. Try again in an hour.",
        }
    }
}
