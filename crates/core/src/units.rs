//! Sizes, spans of time and dates as `list` and `show` write them.

/// `8 GiB`, `4.5 GiB`, `512 MiB`.
pub(crate) fn mib(m: u64) -> String {
    if m >= 1024 {
        gib(m * 1024 * 1024)
    } else {
        format!("{m} MiB")
    }
}

/// `21.3 GiB`, `640 MiB`.
pub(crate) fn bytes(b: u64) -> String {
    if b >= 1 << 30 {
        gib(b)
    } else {
        format!("{} MiB", b >> 20)
    }
}

fn gib(b: u64) -> String {
    let tenths = (b * 10 + (1 << 29)) >> 30;
    if tenths.is_multiple_of(10) {
        format!("{} GiB", tenths / 10)
    } else {
        format!("{}.{} GiB", tenths / 10, tenths % 10)
    }
}

/// `640 MB`, `18.2 GB`: a download, as the ones who serve it count.
#[must_use]
pub fn size(bytes: u64) -> String {
    let mb = bytes / 1_000_000;
    if mb < 1000 {
        format!("{mb} MB")
    } else {
        format!("{}.{} GB", mb / 1000, mb % 1000 / 100)
    }
}

/// `45s`, `12m 03s`, `2h 05m`, `3d 4h`.
pub(crate) fn span(s: u64) -> String {
    match s {
        0..60 => format!("{s}s"),
        60..3600 => format!("{}m {:02}s", s / 60, s % 60),
        3600..86_400 => format!("{}h {:02}m", s / 3600, s % 3600 / 60),
        _ => format!("{}d {}h", s / 86_400, s % 86_400 / 3600),
    }
}

/// `2026-12-02 14:05 UTC` from seconds since the epoch.
pub(crate) fn date(t: u64) -> String {
    let (days, rest) = (t / 86_400, t % 86_400);
    // Days to a civil date, after Howard Hinnant's algorithm.
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + u64::from(m <= 2);
    format!(
        "{y}-{m:02}-{d:02} {:02}:{:02} UTC",
        rest / 3600,
        rest % 3600 / 60
    )
}
