pub const MAX_REASON_LENGTH: usize = 512;

#[cfg(any(
    feature = "gateway",
    feature = "custom-clients",
    feature = "http-interactions",
    feature = "tasks"
))]
pub mod duration {
    use jiff::SignedDuration;

    pub const SECOND: SignedDuration = SignedDuration::from_secs(1);
    pub const MINUTE: SignedDuration = SignedDuration::from_mins(1);
    pub const HOUR: SignedDuration = SignedDuration::from_hours(1);
    pub const DAY: SignedDuration = SignedDuration::from_hours(24);
}
