//! Deterministic natural-language date & recurrence parser for quick task capture.
//! Zero external dependencies; runs identically on SSR, WASM, and unit tests.

use chrono::{Datelike, Duration, NaiveDate, Weekday};

/// Result of parsing a quick-capture task string against the user's local `reference_date`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTaskInput {
    pub clean_title: String,
    pub due_date: Option<NaiveDate>,
    pub recurrence: Option<String>,
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    };
    next.and_then(|d| d.pred_opt())
        .map(|d| d.day())
        .unwrap_or(30)
}

fn parse_weekday(word: &str) -> Option<Weekday> {
    match word {
        "monday" | "mon" => Some(Weekday::Mon),
        "tuesday" | "tue" | "tues" => Some(Weekday::Tue),
        "wednesday" | "wed" => Some(Weekday::Wed),
        "thursday" | "thu" | "thurs" => Some(Weekday::Thu),
        "friday" | "fri" => Some(Weekday::Fri),
        "saturday" | "sat" => Some(Weekday::Sat),
        "sunday" | "sun" => Some(Weekday::Sun),
        _ => None,
    }
}

fn next_weekday_after(from: NaiveDate, target: Weekday) -> NaiveDate {
    let cur = from.weekday().num_days_from_monday() as i64;
    let dst = target.num_days_from_monday() as i64;
    let mut delta = dst - cur;
    if delta <= 0 {
        delta += 7;
    }
    from + Duration::days(delta)
}

fn strip_phrase(original: &str, phrase_lower: &str) -> String {
    let lower = original.to_ascii_lowercase();
    if let Some(pos) = lower.find(phrase_lower) {
        let mut out = String::with_capacity(original.len());
        out.push_str(&original[..pos]);
        out.push_str(&original[pos + phrase_lower.len()..]);
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    } else {
        original.trim().to_string()
    }
}

/// Parse common natural-language date expressions from a task title.
/// Falls back gracefully: if no expression is recognized, preserves the original title.
pub fn parse_task_input(raw: &str, reference_date: NaiveDate) -> ParsedTaskInput {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return ParsedTaskInput {
            clean_title: String::new(),
            due_date: None,
            recurrence: None,
        };
    }

    let lower = trimmed.to_ascii_lowercase();

    // 1. Last day of each/this month
    for phrase in [
        "the last day of each month",
        "last day of each month",
        "the last day of the month",
        "last day of month",
    ] {
        if lower.contains(phrase) {
            let d = days_in_month(reference_date.year(), reference_date.month());
            let due = NaiveDate::from_ymd_opt(reference_date.year(), reference_date.month(), d);
            let rec = if phrase.contains("each") {
                Some("monthly:last_day".to_string())
            } else {
                None
            };
            let clean = strip_phrase(trimmed, phrase);
            return ParsedTaskInput {
                clean_title: if clean.is_empty() {
                    trimmed.to_string()
                } else {
                    clean
                },
                due_date: due,
                recurrence: rec,
            };
        }
    }

    // 2. Daily / weekly recurrence
    for (phrase, rec) in [
        ("every morning", "daily"),
        ("every evening", "daily"),
        ("every day", "daily"),
        ("daily", "daily"),
    ] {
        if lower.contains(phrase) {
            let clean = strip_phrase(trimmed, phrase);
            return ParsedTaskInput {
                clean_title: if clean.is_empty() {
                    trimmed.to_string()
                } else {
                    clean
                },
                due_date: Some(reference_date),
                recurrence: Some(rec.to_string()),
            };
        }
    }

    // 3. "every <weekday>" / "next <weekday>"
    let words: Vec<&str> = lower.split_whitespace().collect();
    for pair in words.windows(2) {
        if pair[0] == "every" {
            if let Some(wd) = parse_weekday(pair[1]) {
                let phrase = format!("every {}", pair[1]);
                let clean = strip_phrase(trimmed, &phrase);
                return ParsedTaskInput {
                    clean_title: if clean.is_empty() {
                        trimmed.to_string()
                    } else {
                        clean
                    },
                    due_date: Some(next_weekday_after(reference_date, wd)),
                    recurrence: Some(format!("weekly:{}", pair[1])),
                };
            }
        }
        if pair[0] == "next" {
            if let Some(wd) = parse_weekday(pair[1]) {
                let phrase = format!("next {}", pair[1]);
                let clean = strip_phrase(trimmed, &phrase);
                return ParsedTaskInput {
                    clean_title: if clean.is_empty() {
                        trimmed.to_string()
                    } else {
                        clean
                    },
                    due_date: Some(next_weekday_after(reference_date, wd)),
                    recurrence: None,
                };
            }
        }
    }

    // 4. "in N days"
    for win in words.windows(3) {
        if win[0] == "in" && (win[2] == "days" || win[2] == "day") {
            if let Ok(n) = win[1].parse::<i64>() {
                if (0..=3650).contains(&n) {
                    let phrase = format!("in {} {}", win[1], win[2]);
                    let clean = strip_phrase(trimmed, &phrase);
                    return ParsedTaskInput {
                        clean_title: if clean.is_empty() {
                            trimmed.to_string()
                        } else {
                            clean
                        },
                        due_date: Some(reference_date + Duration::days(n)),
                        recurrence: None,
                    };
                }
            }
        }
    }

    // 5. Tomorrow / Today (with optional time-of-day words)
    for phrase in [
        "tomorrow morning",
        "tomorrow afternoon",
        "tomorrow evening",
        "tomorrow night",
        "tomorrow",
    ] {
        if lower.contains(phrase) {
            let clean = strip_phrase(trimmed, phrase);
            return ParsedTaskInput {
                clean_title: if clean.is_empty() {
                    trimmed.to_string()
                } else {
                    clean
                },
                due_date: Some(reference_date + Duration::days(1)),
                recurrence: None,
            };
        }
    }
    for phrase in ["today morning", "today evening", "tonight", "today"] {
        if lower.contains(phrase) {
            let clean = strip_phrase(trimmed, phrase);
            return ParsedTaskInput {
                clean_title: if clean.is_empty() {
                    trimmed.to_string()
                } else {
                    clean
                },
                due_date: Some(reference_date),
                recurrence: None,
            };
        }
    }

    ParsedTaskInput {
        clean_title: trimmed.to_string(),
        due_date: None,
        recurrence: None,
    }
}

pub fn capture_task(text: &str, today: NaiveDate, inbox: bool) -> crate::CreateTaskRequest {
    let p = parse_task_input(text, today);
    let recurrence = p
        .recurrence
        .as_deref()
        .and_then(|rule| match rule {
            "daily" => Some("daily"),
            "monthly:last_day" => Some("month_end"),
            s if s.starts_with("weekly:") => Some("weekly"),
            _ => None,
        })
        .map(str::to_owned);
    crate::CreateTaskRequest {
        title: p.clean_title,
        notes: None,
        recurrence,
        priority: Some(1),
        due_date: p.due_date.or_else(|| (!inbox).then_some(today)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ref_date() -> NaiveDate {
        // Wednesday, 30 December 2026
        NaiveDate::from_ymd_opt(2026, 12, 30).unwrap()
    }

    #[test]
    fn parses_tomorrow_morning_and_cleans_title() {
        let p = parse_task_input("Submit report tomorrow morning", ref_date());
        assert_eq!(p.clean_title, "Submit report");
        assert_eq!(p.due_date, NaiveDate::from_ymd_opt(2026, 12, 31));
        assert_eq!(p.recurrence, None);
    }

    #[test]
    fn parses_every_monday_recurrence() {
        let p = parse_task_input("Team sync every Monday", ref_date());
        assert_eq!(p.clean_title, "Team sync");
        assert_eq!(p.due_date, NaiveDate::from_ymd_opt(2027, 1, 4));
        assert_eq!(p.recurrence.as_deref(), Some("weekly:monday"));
    }

    #[test]
    fn parses_next_friday_across_year_boundary() {
        let p = parse_task_input("Review budget next Friday", ref_date());
        assert_eq!(p.clean_title, "Review budget");
        assert_eq!(p.due_date, NaiveDate::from_ymd_opt(2027, 1, 1));
    }

    #[test]
    fn parses_last_day_of_month_in_leap_february() {
        let feb = NaiveDate::from_ymd_opt(2028, 2, 10).unwrap();
        let p = parse_task_input("Pay rent last day of each month", feb);
        assert_eq!(p.clean_title, "Pay rent");
        assert_eq!(p.due_date, NaiveDate::from_ymd_opt(2028, 2, 29));
        assert_eq!(p.recurrence.as_deref(), Some("monthly:last_day"));
    }

    #[test]
    fn parses_in_n_days() {
        let p = parse_task_input("Follow up in 5 days", ref_date());
        assert_eq!(p.clean_title, "Follow up");
        assert_eq!(p.due_date, NaiveDate::from_ymd_opt(2027, 1, 4));
    }

    #[test]
    fn plain_title_is_preserved() {
        let p = parse_task_input("Buy groceries", ref_date());
        assert_eq!(p.clean_title, "Buy groceries");
        assert_eq!(p.due_date, None);
    }
}
