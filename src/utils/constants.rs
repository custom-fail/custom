pub const MAX_REASON_LENGTH: usize = 512;

pub mod duration {
    pub const SECOND: usize = 1000;
    pub const MINUTE: usize = SECOND * 60;
    pub const HOUR: usize = MINUTE * 60;
    pub const DAY: usize = HOUR * 24;
}
