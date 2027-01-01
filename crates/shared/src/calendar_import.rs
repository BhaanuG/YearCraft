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
const UNSUPPORTED:&str="Unsupported calendar property, time zone or repeat rule. Use single-day dates or events under 24 hours, with optional daily or weekly COUNT.";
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
fn recurrence(rule: Option<String>) -> Result<(u64, u64)> {
    let Some(rule) = rule else { return Ok((1, 1)) };
    let mut count = None;
    let mut days = None;
    let mut interval = None;
    for part in rule.split(';') {
        let (k, v) = part.split_once('=').ok_or(INVALID)?;
        match k {
            "FREQ" if days.is_none() => {
                days = Some(match v {
                    "DAILY" => 1,
                    "WEEKLY" => 7,
                    _ => return Err(UNSUPPORTED),
                })
            }
            "COUNT" if count.is_none() => count = Some(v.parse::<u64>().map_err(|_| INVALID)?),
            "INTERVAL" if interval.is_none() => {
                interval = Some(v.parse::<u64>().map_err(|_| INVALID)?)
            }
            _ => return Err(UNSUPPORTED),
        }
    }
    let count = count.ok_or(UNSUPPORTED)?;
    let interval = interval.unwrap_or(1);
    if !(1..=200).contains(&count) || !(1..=52).contains(&interval) {
        return Err(UNSUPPORTED);
    }
    Ok((count, days.ok_or(INVALID)? * interval))
}

fn normalize(
    fields: &mut HashMap<String, String>,
    shift: u64,
    target: Option<chrono_tz::Tz>,
) -> Result<()> {
    use chrono::TimeZone;
    let mut zones = Vec::new();
    for name in ["DTSTART", "DTEND"] {
        let tz_key = fields
            .keys()
            .find(|k| k.starts_with(&format!("{name};TZID=")))
            .cloned();
        let (source, value) = if let Some(k) = tz_key {
            if fields.contains_key(name) || fields.contains_key(&format!("{name};VALUE=DATE")) {
                return Err(INVALID);
            }
            let zone = k
                .split_once('=')
                .ok_or(INVALID)?
                .1
                .parse::<chrono_tz::Tz>()
                .map_err(|_| UNSUPPORTED)?;
            (Some(zone), fields.remove(&k).ok_or(INVALID)?)
        } else if let Some(v) = fields.remove(name) {
            match v.strip_suffix('Z') {
                Some(utc) => (Some(chrono_tz::UTC), utc.to_owned()),
                None => (None, v),
            }
        } else {
            continue;
        };
        zones.push(source);
        let local = NaiveDateTime::parse_from_str(&value, "%Y%m%dT%H%M%S")
            .map_err(|_| INVALID)?
            .checked_add_days(chrono::Days::new(shift))
            .ok_or(INVALID)?;
        let adjusted = if let Some(zone) = source {
            let destination = target.ok_or("Choose an IANA time zone for this file.")?;
            let instant = zone
                .from_local_datetime(&local)
                .single()
                .ok_or("Ambiguous or missing source time at a clock change.")?;
            let result = instant.with_timezone(&destination).naive_local();
            if destination.from_local_datetime(&result).single().is_none() {
                return Err("Ambiguous destination time at a clock change.");
            }
            result
        } else {
            local
        };
        fields.insert(
            name.to_owned(),
            adjusted.format("%Y%m%dT%H%M%S").to_string(),
        );
    }
    if fields.keys().any(|k| k.contains(";TZID=")) || zones.len() == 2 && zones[0] != zones[1] {
        return Err(UNSUPPORTED);
    }
    for name in ["DTSTART;VALUE=DATE", "DTEND;VALUE=DATE"] {
        if let Some(v) = fields.get_mut(name) {
            let day = NaiveDate::parse_from_str(v, "%Y%m%d")
                .map_err(|_| INVALID)?
                .checked_add_days(chrono::Days::new(shift))
                .ok_or(INVALID)?;
            *v = day.format("%Y%m%d").to_string()
        }
    }
    Ok(())
}
pub fn parse(raw: &str) -> Result<Vec<Event>> {
    parse_in(raw, "")
}
pub fn parse_in(raw: &str, zone: &str) -> Result<Vec<Event>> {
    let target = if zone.trim().is_empty() {
        None
    } else {
        Some(
            zone.trim()
                .parse::<chrono_tz::Tz>()
                .map_err(|_| "Choose a valid IANA zone, such as Asia/Kolkata.")?,
        )
    };
    let mut expanded = 0usize;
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
    let mut current: Option<HashMap<String, String>> = None;
    let mut version = false;
    for line in lines {
        match line {
            "BEGIN:VEVENT" if current.is_none() => current = Some(HashMap::new()),
            "END:VEVENT" => {
                let mut base = current.take().ok_or(INVALID)?;
                let (count, step) = recurrence(base.remove("RRULE"))?;
                expanded += base.values().map(String::len).sum::<usize>() * count as usize;
                if expanded > 1_048_576 {
                    return Err("Expanded event text exceeds 1 MiB.");
                }
                if events.len() + count as usize > 200 {
                    return Err("Import at most 200 events at once.");
                }
                for i in 0..count {
                    let mut fields = base.clone();
                    normalize(&mut fields, i * step, target)?;
                    let mut row = event(fields)?;
                    if row.uid.starts_with("urn:yearcraft:occurrence:") {
                        return Err(INVALID);
                    }
                    if i > 0 {
                        row.uid = format!("urn:yearcraft:occurrence:{i}:{}", row.uid)
                    }
                    if !ids.insert(row.uid.clone()) {
                        return Err("Repeated event ID in this file.");
                    }
                    events.push(row);
                }
            }
            "VERSION:2.0" if current.is_none() && !version => version = true,
            _ => {
                let (key, value) = line.split_once(':').ok_or(INVALID)?;
                if let Some(fields) = current.as_mut() {
                    match key {
                        k if k.starts_with("DTSTART;TZID=") || k.starts_with("DTEND;TZID=") => {
                            if fields.insert(k.into(), value.into()).is_some() {
                                return Err(INVALID);
                            }
                        }
                        "RRULE" | "UID" | "SUMMARY" | "DESCRIPTION" | "CATEGORIES" | "DTSTART"
                        | "DTEND" | "DTSTART;VALUE=DATE" | "DTEND;VALUE=DATE" => {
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
    fn weekly_clock_change_and_limits() {
        let raw="BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:a\nSUMMARY:Class\nDTSTART;TZID=America/New_York:20260301T090000\nDTEND;TZID=America/New_York:20260301T100000\nRRULE:FREQ=WEEKLY;COUNT=2\nEND:VEVENT\nEND:VCALENDAR";
        let rows = parse_in(raw, "UTC").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].times.unwrap().0.to_string(), "14:00:00");
        assert_eq!(rows[1].times.unwrap().0.to_string(), "13:00:00");
        assert_ne!(rows[0].uid, rows[1].uid);
        for invalid in [
            raw.replace("090000", "023000"),
            raw.replace("COUNT=2", "COUNT=201"),
            raw.replace(";COUNT=2", ""),
            raw.replace("20260301T090000", "20261101T013000")
                .replace("20260301T100000", "20261101T030000"),
        ] {
            assert!(parse_in(&invalid, "UTC").is_err());
        }
    }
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
