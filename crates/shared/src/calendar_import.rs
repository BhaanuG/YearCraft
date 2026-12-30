use chrono::{NaiveDate, NaiveDateTime};
use std::collections::{HashMap, HashSet};

pub struct Event {
    pub uid: String,
    pub title: String,
    pub description: Option<String>,
    pub category: String,
    pub date: NaiveDate,
    pub times: Option<(chrono::NaiveTime, Option<chrono::NaiveTime>)>,
}
type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "Invalid calendar. Check the event IDs, titles, dates and times.";
const UNSUPPORTED:&str="Use single-day dates or floating local times. Recurrence, zones, alarms and multi-day events cannot be imported.";
fn decode(s: &str) -> Result<String> {
    let mut chars = s.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' {
            match chars.next() {
                Some('n' | 'N') => '\n',
                Some(v @ ('\\' | ',' | ';')) => v,
                _ => return Err(INVALID),
            }
        } else {
            c
        });
    }
    Ok(out)
}
fn event(mut fields: HashMap<String, String>) -> Result<Event> {
    let uid = fields.remove("UID").ok_or(INVALID)?;
    let title = decode(fields.get("SUMMARY").ok_or(INVALID)?)?;
    let category = fields
        .get("CATEGORIES")
        .map(|v| decode(v))
        .transpose()?
        .unwrap_or_else(|| "general".into());
    let description = fields.get("DESCRIPTION").map(|v| decode(v)).transpose()?;
    if uid.trim().is_empty()
        || uid.len() > 512
        || title.trim().is_empty()
        || title.chars().count() > 200
        || category.trim().is_empty()
        || category.chars().count() > 80
    {
        return Err(INVALID);
    }
    let (date, times) = if let Some(d) = fields.get("DTSTART;VALUE=DATE") {
        if fields.contains_key("DTSTART") || fields.contains_key("DTEND") {
            return Err(INVALID);
        }
        let date = NaiveDate::parse_from_str(d, "%Y%m%d").map_err(|_| INVALID)?;
        if let Some(end) = fields.get("DTEND;VALUE=DATE") {
            if date.succ_opt()
                != Some(NaiveDate::parse_from_str(end, "%Y%m%d").map_err(|_| INVALID)?)
            {
                return Err(UNSUPPORTED);
            }
        }
        (date, None)
    } else {
        if fields.contains_key("DTEND;VALUE=DATE") {
            return Err(INVALID);
        }
        let parse =
            |s: &String| NaiveDateTime::parse_from_str(s, "%Y%m%dT%H%M%S").map_err(|_| UNSUPPORTED);
        let start = parse(fields.get("DTSTART").ok_or(INVALID)?)?;
        let end = fields.get("DTEND").map(parse).transpose()?;
        if (category == "reminder") != end.is_none()
            || end.is_some_and(|e| e <= start || e - start >= chrono::Duration::days(1))
        {
            return Err("Timed events need an end within 24 hours. Reminders take only a start.");
        }
        (start.date(), Some((start.time(), end.map(|e| e.time()))))
    };
    Ok(Event {
        uid,
        title,
        category,
        description,
        date,
        times,
    })
}
pub fn parse(raw: &str) -> Result<Vec<Event>> {
    if raw.len() > 262144 || raw.contains('\0') {
        return Err("Choose a UTF-8 calendar up to 256 KiB.");
    }
    let text = raw
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace("\n ", "")
        .replace("\n\t", "");
    if text.contains('\r') {
        return Err(INVALID);
    }
    let mut lines = text.trim_end().lines();
    if lines.next() != Some("BEGIN:VCALENDAR") || lines.next_back() != Some("END:VCALENDAR") {
        return Err(INVALID);
    }
    let mut events = Vec::new();
    let mut ids = HashSet::new();
    let mut current = None;
    let mut version = false;
    for line in lines {
        match line {
            "BEGIN:VEVENT" if current.is_none() => current = Some(HashMap::new()),
            "END:VEVENT" => {
                let row = event(current.take().ok_or(INVALID)?)?;
                if !ids.insert(row.uid.clone()) {
                    return Err("Repeated event ID in this file.");
                }
                if events.len() >= 200 {
                    return Err("Import at most 200 events at once.");
                }
                events.push(row);
            }
            "VERSION:2.0" if current.is_none() && !version => version = true,
            _ => {
                let (key, value) = line.split_once(':').ok_or(INVALID)?;
                if let Some(fields) = current.as_mut() {
                    match key {
                        "UID" | "SUMMARY" | "DESCRIPTION" | "CATEGORIES" | "DTSTART" | "DTEND"
                        | "DTSTART;VALUE=DATE" | "DTEND;VALUE=DATE" => {
                            if fields.insert(key.into(), value.into()).is_some() {
                                return Err(INVALID);
                            }
                        }
                        "DTSTAMP" | "CREATED" | "LAST-MODIFIED" | "SEQUENCE" | "STATUS"
                            if value != "CANCELLED" => {}
                        _ => return Err(UNSUPPORTED),
                    }
                } else if !matches!(key, "PRODID" | "CALSCALE" | "X-WR-CALNAME")
                    || key == "CALSCALE" && value != "GREGORIAN"
                {
                    return Err(UNSUPPORTED);
                }
            }
        }
    }
    if current.is_some() || !version || events.is_empty() {
        return Err(INVALID);
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overnight_and_rejections() {
        let raw="BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:abc\nSUMMARY:Read\\, ch\n apter\nDTSTART:20280229T230000\nDTEND:20280301T010000\nEND:VEVENT\nEND:VCALENDAR";
        let row = parse(raw).unwrap().remove(0);
        assert_eq!(row.title, "Read, chapter");
        assert_eq!(row.date.to_string(), "2028-02-29");
        for change in [
            "DTSTART;TZID=Asia/Kolkata",
            "RRULE",
            "DTSTART;VALUE=DATE",
            "BEGIN:VALARM\nDTSTART",
        ] {
            assert!(parse(&raw.replace("DTSTART", change)).is_err());
        }
        assert!(parse(&raw.replace("20280301", "20280302")).is_err());
        assert!(parse(&raw.replace("20280229", "20270229")).is_err());
    }
}
