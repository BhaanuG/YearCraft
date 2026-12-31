use chrono::{Datelike, Days, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const KINDS: [&str; 8] = [
    "Birthday",
    "Anniversary",
    "Document expiry",
    "Warranty",
    "Renewal",
    "Shopping",
    "Travel",
    "Household",
];
#[derive(Clone, Serialize, Deserialize, PartialEq)]
pub struct Occasion {
    pub id: Uuid,
    pub owner: Uuid,
    pub kind: String,
    pub title: String,
    pub date: NaiveDate,
    pub years: u32,
    pub lead: u64,
    pub checklist: Vec<String>,
}
impl Occasion {
    pub fn preview(&self) -> Result<Vec<(NaiveDate, NaiveDate)>, &'static str> {
        if !KINDS.contains(&self.kind.as_str())
            || self.title.trim().is_empty()
            || self.title.chars().count() > 140
            || self.title.contains('\0')
        {
            return Err("Choose a type and a short title.");
        }
        if !(1..=10).contains(&self.years)
            || self.lead > 365
            || self.checklist.len() > 20
            || self.checklist.len() * self.years as usize > 50
            || self
                .checklist
                .iter()
                .any(|s| s.trim().is_empty() || s.chars().count() > 160 || s.contains('\0'))
        {
            return Err("Use 1–10 years, up to 365 days of notice and 20 checklist lines up to 160 characters. Limit the plan to 50 checklist tasks.");
        }
        (0..self.years)
            .map(|i| {
                let year = self.date.year() + i as i32;
                if !(1..=9999).contains(&year) {
                    return Err("Check the date range.");
                }
                let date = self
                    .date
                    .with_year(year)
                    .or_else(|| NaiveDate::from_ymd_opt(year, 2, 28))
                    .ok_or("Invalid date.")?;
                let due = date
                    .checked_sub_days(Days::new(self.lead))
                    .filter(|d| d.year() > 0)
                    .ok_or("Check the notice period.")?;
                Ok((date, due))
            })
            .collect()
    }
}
#[test]
fn leap_anniversaries_do_not_drift() {
    let mut v = Occasion {
        id: Uuid::nil(),
        owner: Uuid::nil(),
        kind: "Birthday".into(),
        title: "Test".into(),
        date: NaiveDate::from_ymd_opt(2028, 2, 29).unwrap(),
        years: 5,
        lead: 1,
        checklist: vec![],
    };
    let rows = v.preview().unwrap();
    assert_eq!(rows[1].0.day(), 28);
    assert_eq!(rows[1].1.day(), 27);
    assert_eq!(rows[4].0.day(), 29);
    v.checklist = vec!["A".into(); 11];
    assert!(v.preview().is_err());
}
