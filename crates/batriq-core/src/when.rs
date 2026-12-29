//! Time as it is written in the saved data.
use chrono::{DateTime, Datelike, Local, SecondsFormat, Timelike, Utc};

pub fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}
pub fn iso(ms: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(ms).unwrap_or_default().to_rfc3339_opts(SecondsFormat::Millis, true)
}
pub fn now() -> String {
    iso(now_ms())
}
/// The day it is on this computer, as `2026-12-25`.
pub fn day(at: i64) -> String {
    DateTime::<Utc>::from_timestamp_millis(at).unwrap_or_default().with_timezone(&Local).format("%Y-%m-%d").to_string()
}
/// The first day of the week, which is Sunday, or of the month, and of the one before it when `back` is 1.
pub fn first_day(at: i64, of: &str, back: u32) -> String {
    let d = DateTime::<Utc>::from_timestamp_millis(at).unwrap_or_default().with_timezone(&Local).date_naive();
    let d = match of {
        "week" => {
            d.checked_sub_days(chrono::Days::new(u64::from(d.weekday().num_days_from_sunday()) + 7 * u64::from(back)))
        }
        "month" => d.with_day(1).and_then(|d| d.checked_sub_months(chrono::Months::new(back))),
        _ => d.checked_sub_days(chrono::Days::new(back.into())),
    };
    d.unwrap_or_default().to_string()
}
/// When the next day, or the next month, begins here.
pub fn begins_next(at: i64, of: &str) -> i64 {
    let t = DateTime::<Utc>::from_timestamp_millis(at).unwrap_or_default().with_timezone(&Local).date_naive();
    let d = match of {
        "month" => t.with_day(1).and_then(|d| d.checked_add_months(chrono::Months::new(1))),
        _ => t.succ_opt(),
    };
    let d = d.unwrap_or(t);
    // where the clock jumps over midnight, the day begins later
    let mut hours = (0..4).filter_map(|h| d.and_hms_opt(h, 0, 0)?.and_local_timezone(Local).earliest());
    hours.next().map_or(at + 86_400_000, |t| t.timestamp_millis())
}
/// Milliseconds of a saved time. None when it is not a time.
pub fn ms(s: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(s).ok().map(|t| t.timestamp_millis())
}
/// As the owner reads it: the day and the hour, and the date too when it is more than six days away.
pub fn spoken(at: i64) -> String {
    const DAYS: [&str; 7] = ["الأحد", "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت"];
    const MONTHS: [&str; 12] =
        ["يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر", "نوفمبر", "ديسمبر"];
    let t = DateTime::<Utc>::from_timestamp_millis(at).unwrap_or_default().with_timezone(&Local);
    let day = DAYS[t.weekday().num_days_from_sunday() as usize];
    let hour = format!("{}:{:02} {}", t.hour12().1, t.minute(), if t.hour() < 12 { "ص" } else { "م" });
    if at - now_ms() > 6 * 86_400_000 {
        format!("{day}، {} {} في {hour}", t.day(), MONTHS[t.month0() as usize])
    } else {
        format!("{day} {hour}")
    }
}
/// The same hour of his day, a day, a week or a month later, and never in the past.
pub fn again(at: i64, every: &str, now: i64) -> Option<i64> {
    use chrono::{Days, Months};
    let t = DateTime::<Utc>::from_timestamp_millis(at)?.with_timezone(&Local);
    let step = |n: u32| {
        let day = t.naive_local();
        let next = match every {
            "day" => day.checked_add_days(Days::new(n.into())),
            "week" => day.checked_add_days(Days::new(u64::from(n) * 7)),
            "month" => day.checked_add_months(Months::new(n)),
            _ => None,
        }?;
        next.and_local_timezone(Local).earliest().map(|x| x.timestamp_millis())
    };
    (1..5000).map_while(step).find(|x| *x > now)
}
/// The hours they may work in, by the clock of this computer. The end may be before the beginning: then it is the next day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Hours {
    pub on: bool,
    /// Minutes of the day.
    pub from: u32,
    pub to: u32,
    /// Not on Friday and Saturday.
    pub week: bool,
}
impl Default for Hours {
    fn default() -> Hours {
        Hours { on: false, from: 8 * 60, to: 23 * 60, week: false }
    }
}
impl Hours {
    /// None: they may work now. Otherwise the time they may begin.
    pub fn shut(&self, now: i64) -> Option<i64> {
        use chrono::Days;
        if !self.on || (self.from == self.to && !self.week) {
            return None;
        }
        let t = DateTime::<Utc>::from_timestamp_millis(now)?.with_timezone(&Local);
        let off = |d: chrono::NaiveDate| self.week && d.weekday().num_days_from_sunday() >= 5;
        let at = |d: chrono::NaiveDate, m: u32| {
            let day = d.checked_add_days(Days::new(u64::from(m / 1440)))?;
            // an hour the clock jumps over begins with the next one
            let t = day.and_hms_opt(m % 1440 / 60, m % 60, 0)?;
            (0..3).find_map(|h| (t + chrono::Duration::hours(h)).and_local_timezone(Local).earliest())
        };
        let long = if self.to > self.from { self.to } else { self.to + 1440 };
        let today = t.date_naive();
        let days = (-1i64..9).filter_map(|n| today.checked_add_signed(chrono::Duration::days(n))).filter(|d| !off(*d));
        for d in days {
            let (a, b) = (at(d, self.from)?.timestamp_millis(), at(d, long)?.timestamp_millis());
            if now < a {
                return Some(a);
            }
            if now < b {
                return None;
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_next_one_is_at_the_same_hour_and_never_past() {
        const DAY: i64 = 86_400_000;
        let at = ms("2026-01-31T07:00:00.000Z").unwrap();
        assert_eq!(again(at, "day", at), Some(at + DAY));
        assert_eq!(again(at, "week", at + 8 * DAY), Some(at + 14 * DAY));
        // a month without a 31st
        assert_eq!(again(at, "month", at).map(iso).unwrap()[..10], *"2026-02-28");
        assert_eq!(again(at, "", at), None);
    }
    #[test]
    fn the_hours_he_set_hold_over_midnight_and_his_days_off() {
        // the clock of the computer, whatever its place is
        let at = |d: u32, h: u32, m: u32| {
            let t = chrono::NaiveDate::from_ymd_opt(2026, 1, d).unwrap().and_hms_opt(h, m, 0).unwrap();
            t.and_local_timezone(Local).unwrap().timestamp_millis()
        };
        let day = Hours { on: true, from: 8 * 60, to: 23 * 60, week: false };
        assert_eq!(day.shut(at(4, 8, 0)), None);
        assert_eq!(day.shut(at(4, 7, 59)), Some(at(4, 8, 0)));
        assert_eq!(day.shut(at(4, 23, 0)), Some(at(5, 8, 0)));
        let night = Hours { from: 22 * 60, to: 6 * 60, ..day };
        assert_eq!((night.shut(at(4, 23, 30)), night.shut(at(5, 5, 59))), (None, None));
        assert_eq!(night.shut(at(5, 6, 0)), Some(at(5, 22, 0)));
        // 2026-01-01 is a Thursday: after it comes Sunday the 4th
        let week = Hours { week: true, ..day };
        assert_eq!(week.shut(at(1, 23, 30)), Some(at(4, 8, 0)));
        assert_eq!(week.shut(at(2, 12, 0)), Some(at(4, 8, 0)));
        assert_eq!(Hours { on: false, ..week }.shut(at(2, 12, 0)), None);
    }
}
