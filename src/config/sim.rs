use laravel::config::Section;
use laravel::time::Timestamp;

#[derive(Debug, Clone, Section)]
pub struct Sim {
    #[env("SIM_SEED")]
    pub seed: Option<u64>,
    #[env("SIM_AGENTS")]
    pub agents: Option<u32>,
    /// The city's time zone, such as `America/Chicago`. Shops are busy by the city's clock; the
    /// light each player sees follows their own.
    #[env("SIM_TIMEZONE", default = "UTC")]
    pub timezone: String,
}

impl Sim {
    pub fn seed(&self) -> u64 {
        self.seed.unwrap_or(1)
    }

    pub fn agents(&self) -> u32 {
        self.agents.unwrap_or(100_000)
    }

    /// Whole hours on the city's own clock since 1970. The hour of the day is this modulo 24,
    /// and the day is this divided by 24.
    pub fn hour_at(&self, moment: Timestamp) -> laravel::Result<i64> {
        let offset = moment.in_tz(&self.timezone)?.offset().seconds();
        Ok((moment.as_second() + i64::from(offset)).div_euclid(3_600))
    }
}
