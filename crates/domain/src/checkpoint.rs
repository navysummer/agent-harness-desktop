//! Checkpoints (P2-11): named snapshots of a session file that can be
//! forked back into a live session at any time.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkpoint {
    /// Millisecond epoch id; also the snapshot file stem.
    pub id: u64,
    /// The session file that was snapshotted.
    pub session_file: String,
    /// The snapshot file path (absolute).
    pub snapshot_path: String,
}

#[must_use]
pub fn checkpoint_label(id: u64) -> String {
    // Compact UTC timestamp, same civil-date math as the runs page.
    let secs = id / 1000;
    let days = secs / 86_400;
    let day_secs = secs % 86_400;
    let (hour, minute, second) = (day_secs / 3600, (day_secs % 3600) / 60, day_secs % 60);
    let shifted_days = days + 719_468;
    let era = shifted_days / 146_097;
    let day_of_era = shifted_days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let shifted_year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = if month <= 2 {
        shifted_year + 1
    } else {
        shifted_year
    };
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}")
}
