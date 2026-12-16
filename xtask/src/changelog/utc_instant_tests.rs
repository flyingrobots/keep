use super::{ReleaseDate, UtcInstant};

#[test]
fn a_github_timestamp_round_trips_and_orders_by_time() {
    let earlier = UtcInstant::parse("2026-12-05T21:01:44Z");
    let later = UtcInstant::parse("2026-12-05T21:01:45Z");
    assert_eq!(
        earlier.map(|instant| instant.to_string()).as_deref(),
        Some("2026-12-05T21:01:44Z")
    );
    assert!(earlier.is_some() && earlier < later);
}

#[test]
fn every_noncanonical_or_impossible_timestamp_is_refused() {
    for text in [
        "",
        "2026-12-05 21:01:44Z",
        "2026-12-05T21:01:44",
        "2026-12-05T21:01:44+00:00",
        "2026-12-05T21:01:44.000Z",
        "2026-13-05T21:01:44Z",
        "2026-02-29T00:00:00Z",
        "2026-12-05T24:00:00Z",
        "2026-12-05T23:60:00Z",
        "2026-12-05T23:59:60Z",
        "1969-12-31T23:59:59Z",
        "+026-12-05T21:01:44Z",
    ] {
        assert_eq!(UtcInstant::parse(text), None, "{text}");
    }
}

#[test]
fn a_leap_day_is_a_date_only_in_a_leap_year() {
    assert!(ReleaseDate::parse("2028-02-29").is_some());
    assert!(ReleaseDate::parse("2000-02-29").is_some());
    assert_eq!(ReleaseDate::parse("2100-02-29"), None);
}

#[test]
fn days_since_the_epoch_name_the_civil_date() {
    for (days, expected) in [
        (0, "1970-01-01"),
        (59, "1970-03-01"),
        (11_016, "2000-02-29"),
        (20_803, "2026-12-16"),
    ] {
        assert_eq!(
            ReleaseDate::from_days_since_epoch(days)
                .map(|date| date.to_string())
                .as_deref(),
            Some(expected)
        );
    }
}
