use chrono::{DateTime, Duration, Local, LocalResult, TimeZone, Timelike};

pub const MAX_HOURS: u32 = 99;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub target_ms: i64,
    pub total_ms: i64,
}

impl Schedule {
    pub fn remaining_ms(&self, now_ms: i64) -> i64 {
        (self.target_ms - now_ms).max(0)
    }

    pub fn remaining_secs(&self, now_ms: i64) -> u64 {
        ((self.remaining_ms(now_ms) + 999) / 1000) as u64
    }

    pub fn fraction_remaining(&self, now_ms: i64) -> f32 {
        if self.total_ms <= 0 {
            return 0.0;
        }
        (self.remaining_ms(now_ms) as f32 / self.total_ms as f32).clamp(0.0, 1.0)
    }

    pub fn target_local(&self) -> Option<DateTime<Local>> {
        single_local(self.target_ms)
    }
}

pub fn timer_total_ms(hours: u32, minutes: u32, seconds: u32) -> Option<i64> {
    if hours > MAX_HOURS || minutes > 59 || seconds > 59 {
        return None;
    }
    let total = hours as i64 * 3_600_000 + minutes as i64 * 60_000 + seconds as i64 * 1_000;
    (total > 0).then_some(total)
}

pub fn timer_schedule(
    now: DateTime<Local>,
    hours: u32,
    minutes: u32,
    seconds: u32,
) -> Option<Schedule> {
    let total_ms = timer_total_ms(hours, minutes, seconds)?;
    Some(Schedule {
        target_ms: now.timestamp_millis() + total_ms,
        total_ms,
    })
}

pub fn next_occurrence(now: DateTime<Local>, hour: u32, minute: u32) -> Option<DateTime<Local>> {
    if hour > 23 || minute > 59 {
        return None;
    }
    let today = now.date_naive();
    for days in 0..=2 {
        let naive = (today + Duration::days(days)).and_hms_opt(hour, minute, 0)?;
        let Some(candidate) = resolve_local(naive) else {
            continue;
        };
        if candidate > now {
            return Some(candidate);
        }
    }
    None
}

pub fn clock_schedule(now: DateTime<Local>, hour: u32, minute: u32) -> Option<Schedule> {
    let target = next_occurrence(now, hour, minute)?;
    let total_ms = (target.timestamp_millis() - now.timestamp_millis()).max(1);
    Some(Schedule {
        target_ms: target.timestamp_millis(),
        total_ms,
    })
}

pub fn format_hms(total_secs: u64) -> String {
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    format!("{hours:02}:{minutes:02}:{seconds:02}")
}

pub fn format_duration(total_secs: u64) -> String {
    let hours = total_secs / 3600;
    let minutes = (total_secs % 3600) / 60;
    let seconds = total_secs % 60;
    let mut parts = Vec::new();
    if hours > 0 {
        parts.push(format!("{hours} ч"));
    }
    if minutes > 0 {
        parts.push(format!("{minutes} мин"));
    }
    if seconds > 0 {
        parts.push(format!("{seconds} сек"));
    }
    parts.join(" ")
}

pub fn format_clock(time: &DateTime<Local>) -> String {
    format!("{:02}:{:02}", time.hour(), time.minute())
}

pub fn describe_target(target: DateTime<Local>, now: DateTime<Local>) -> String {
    let clock = format_clock(&target);
    let target_date = target.date_naive();
    let today = now.date_naive();
    if target_date == today {
        format!("сегодня в {clock}")
    } else if Some(target_date) == today.succ_opt() {
        format!("завтра в {clock}")
    } else {
        format!("{} в {clock}", target.format("%d.%m"))
    }
}

fn resolve_local(naive: chrono::NaiveDateTime) -> Option<DateTime<Local>> {
    match Local.from_local_datetime(&naive) {
        LocalResult::Single(dt) => Some(dt),
        LocalResult::Ambiguous(a, b) => Some(if a <= b { a } else { b }),
        LocalResult::None => None,
    }
}

fn single_local(ms: i64) -> Option<DateTime<Local>> {
    match Local.timestamp_millis_opt(ms) {
        LocalResult::Single(dt) => Some(dt),
        LocalResult::Ambiguous(a, b) => Some(if a <= b { a } else { b }),
        LocalResult::None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(y: i32, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(y, mo, d, h, mi, s)
            .single()
            .expect("test timestamp must be unambiguous in local timezone")
    }

    #[test]
    fn timer_duration_adds_up_and_rejects_zero_and_out_of_range() {
        assert_eq!(timer_total_ms(1, 2, 3), Some(3_723_000));
        assert_eq!(timer_total_ms(0, 0, 0), None);
        assert_eq!(timer_total_ms(0, 60, 0), None);
        assert_eq!(timer_total_ms(0, 0, 60), None);
        assert_eq!(timer_total_ms(100, 0, 0), None);
    }

    #[test]
    fn timer_schedule_starts_from_now() {
        let now = local(2026, 12, 15, 22, 0, 0);
        let schedule = timer_schedule(now, 0, 30, 0).unwrap();
        assert_eq!(schedule.total_ms, 1_800_000);
        assert_eq!(schedule.target_ms, now.timestamp_millis() + 1_800_000);
    }

    #[test]
    fn next_occurrence_is_today_when_time_is_ahead() {
        let now = local(2026, 12, 15, 10, 0, 0);
        let target = next_occurrence(now, 23, 30).unwrap();
        assert_eq!(target, local(2026, 12, 15, 23, 30, 0));
    }

    #[test]
    fn next_occurrence_is_tomorrow_when_time_has_passed_or_is_now() {
        let now = local(2026, 12, 15, 10, 0, 0);
        let target = next_occurrence(now, 7, 0).unwrap();
        assert_eq!(target, local(2026, 12, 16, 7, 0, 0));

        let now = local(2026, 12, 15, 23, 30, 0);
        let target = next_occurrence(now, 23, 30).unwrap();
        assert_eq!(target, local(2026, 12, 16, 23, 30, 0));
    }

    #[test]
    fn next_occurrence_rejects_invalid_clock_values() {
        let now = local(2026, 12, 15, 10, 0, 0);
        assert!(next_occurrence(now, 24, 0).is_none());
        assert!(next_occurrence(now, 10, 60).is_none());
    }

    #[test]
    fn clock_schedule_targets_the_next_occurrence() {
        let now = local(2026, 12, 15, 23, 29, 59) + Duration::milliseconds(400);
        let schedule = clock_schedule(now, 23, 30).unwrap();
        assert_eq!(
            schedule.target_ms,
            local(2026, 12, 15, 23, 30, 0).timestamp_millis()
        );
        assert_eq!(schedule.total_ms, 600);
    }

    #[test]
    fn remaining_values_are_clamped() {
        let schedule = Schedule {
            target_ms: 10_000,
            total_ms: 10_000,
        };
        assert_eq!(schedule.remaining_ms(4_000), 6_000);
        assert_eq!(schedule.remaining_secs(4_200), 6);
        assert_eq!(schedule.remaining_secs(4_001), 6);
        assert_eq!(schedule.remaining_secs(4_000), 6);
        assert_eq!(schedule.remaining_secs(12_000), 0);
        assert_eq!(schedule.remaining_ms(12_000), 0);
        assert_eq!(schedule.fraction_remaining(5_000), 0.5);
        assert_eq!(schedule.fraction_remaining(20_000), 0.0);
    }

    #[test]
    fn formatting_is_human_readable() {
        assert_eq!(format_hms(0), "00:00:00");
        assert_eq!(format_hms(3_661), "01:01:01");
        assert_eq!(format_hms(359_999), "99:59:59");
        assert_eq!(format_duration(45), "45 сек");
        assert_eq!(format_duration(1_800), "30 мин");
        assert_eq!(format_duration(5_400), "1 ч 30 мин");
        assert_eq!(format_duration(3_661), "1 ч 1 мин 1 сек");
        assert_eq!(format_duration(3_605), "1 ч 5 сек");
    }

    #[test]
    fn target_description_uses_today_and_tomorrow() {
        let now = local(2026, 12, 15, 10, 0, 0);
        assert_eq!(
            describe_target(local(2026, 12, 15, 23, 30, 0), now),
            "сегодня в 23:30"
        );
        assert_eq!(
            describe_target(local(2026, 12, 16, 7, 5, 0), now),
            "завтра в 07:05"
        );
        assert_eq!(
            describe_target(local(2026, 12, 20, 7, 5, 0), now),
            "20.12 в 07:05"
        );
    }
}
