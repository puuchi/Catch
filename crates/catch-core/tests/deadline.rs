use catch_core::todos::validate_deadline;

#[test]
fn deadlines_support_valid_dates_and_offset_timestamps_without_loosening_dates() {
    for date in [
        "2026-11-21",
        "2024-02-29",
        "2026-11-21T09:30:00+08:00",
        "2026-11-21T01:30:00.000Z",
    ] {
        assert!(validate_deadline(date).is_ok(), "{date}");
    }
    for date in [
        "",
        "2026-02-29",
        "2026-02-30",
        "2026-11-21T09:30",
        "2026-11-21T09:30:00",
        "2026-11-21T25:00:00Z",
    ] {
        assert!(validate_deadline(date).is_err(), "{date}");
    }
    assert!(catch_core::todos::calendar_date("2026-11-21T09:30:00+08:00").is_err());
}
