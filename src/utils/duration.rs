use jiff::tz::Offset;
use jiff::{SignedDuration, Span, SpanRelativeTo, SpanRound, Timestamp, Unit};
use std::str::FromStr;

pub fn parse_duration(input: &str) -> Option<SignedDuration> {
    let span = Span::from_str(input.trim()).ok()?;
    if span.is_negative() {
        return None;
    }
    span.to_duration(Offset::UTC.to_datetime(Timestamp::now()))
        .ok()
}

pub fn format_duration(seconds: i64, created_at_ms: i64) -> String {
    let span = Span::new().try_seconds(seconds).and_then(|span| {
        if let Ok(created_at) = Timestamp::from_millisecond(created_at_ms) {
            span.round(
                SpanRound::new()
                    .largest(Unit::Year)
                    .relative(Offset::UTC.to_datetime(created_at)),
            )
        } else {
            span.round(
                SpanRound::new()
                    .largest(Unit::Day)
                    .relative(SpanRelativeTo::days_are_24_hours()),
            )
        }
    });

    match span {
        Ok(span) => span.to_friendly(),
        Err(_) => format!("{:#}", SignedDuration::from_secs(seconds)),
    }
}
