use chrono::{Duration, NaiveDateTime};
use std::fmt::Write;
use yearcraft_shared::CalendarEvent;

// RFC 5545 uses byte limits, including the continuation space.
fn line(out: &mut String, text: &str) {
    let mut width = 0;
    for c in text.chars() {
        if width + c.len_utf8() > 75 {
            out.push_str("\r\n ");
            width = 1;
        }
        out.push(c);
        width += c.len_utf8();
    }
    out.push_str("\r\n");
}
fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace(';', "\\;")
        .replace(',', "\\,")
        .replace("\r\n", "\n")
        .replace(['\r', '\n'], "\\n")
}

pub fn export(events: Vec<CalendarEvent>, stamp: NaiveDateTime) -> String {
    let mut out =
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//YearCraft//Calendar//EN\r\n".to_string();
    for e in events {
        let _ = write!(
            out,
            "BEGIN:VEVENT\r\nUID:{}@yearcraft\r\nDTSTAMP:{}Z\r\n",
            e.id,
            stamp.format("%Y%m%dT%H%M%S")
        );
        line(&mut out, &format!("SUMMARY:{}", escape(&e.title)));
        if let Some(description) = e.description {
            line(&mut out, &format!("DESCRIPTION:{}", escape(&description)))
        }
        line(&mut out, &format!("CATEGORIES:{}", escape(&e.category)));
        if let Some(start) = e.start_time.filter(|_| !e.all_day) {
            let _ = write!(
                out,
                "DTSTART:{}\r\n",
                e.event_date.and_time(start).format("%Y%m%dT%H%M%S")
            );
            if let Some(end) = e.end_time {
                let finish = e.event_date.and_time(end) + Duration::days(i64::from(end <= start));
                let _ = write!(out, "DTEND:{}\r\n", finish.format("%Y%m%dT%H%M%S"));
            }
        } else {
            let _ = write!(
                out,
                "DTSTART;VALUE=DATE:{}\r\n",
                e.event_date.format("%Y%m%d")
            );
        }
        out.push_str("END:VEVENT\r\n");
    }
    out.push_str("END:VCALENDAR\r\n");
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fold_and_escape() {
        let title = format!("{}; X, Y\r\nEND:VEVENT", "山".repeat(80));
        let mut out = String::new();
        line(&mut out, &escape(&title));
        assert!(out.split("\r\n").all(|s| s.len() <= 75));
        assert_eq!(
            out.replace("\r\n ", ""),
            format!("{}\\; X\\, Y\\nEND:VEVENT\r\n", "山".repeat(80))
        );
    }
}
