use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
pub struct StudyQueue {
    pub today: NaiveDate,
    pub topics: Vec<Topic>,
    pub records: Vec<Record>,
    pub projects: Vec<(Uuid, String)>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Topic {
    #[serde(default)]
    pub recall: Option<Recall>,
    pub course_id: Option<Uuid>,
    pub id: Uuid,
    pub title: String,
    pub category: String,
    pub study_stage: i16,
    pub study_until: Option<NaiveDate>,
    pub completed: bool,
    pub due_date: Option<NaiveDate>,
    pub estimate_minutes: Option<i32>,
    pub goal_id: Option<Uuid>,
    pub minutes: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Recall {
    Again,
    Hard,
    Remembered,
}

impl Recall {
    pub fn key(self) -> &'static str {
        match self {
            Self::Again => "again",
            Self::Hard => "hard",
            Self::Remembered => "remembered",
        }
    }
}

impl Topic {
    pub fn next(&self, today: NaiveDate, rating: Recall) -> Option<(i16, NaiveDate)> {
        if !self.completed || !(0..=5).contains(&self.study_stage) {
            return None;
        }
        let stage = match rating {
            Recall::Again => 0,
            Recall::Hard => (self.study_stage - 1).max(0),
            Recall::Remembered => (self.study_stage + 1).min(5),
        };
        let days = if matches!((self.recall, rating), (Some(Recall::Hard), Recall::Hard)) {
            1
        } else {
            [1, 3, 7, 14, 30, 60][stage as usize]
        };
        let proposed = today.checked_add_days(Days::new(days))?;
        let due = self.study_until.map_or(proposed, |end| end.min(proposed));
        (due > today).then_some((stage, due))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudyChange {
    Log(Entry),
    Start {
        course_id: Option<Uuid>,
        id: Uuid,
        title: String,
        subject: String,
        goal: Option<Uuid>,
        minutes: i32,
        date: NaiveDate,
        until: Option<NaiveDate>,
    },
    Review {
        id: Uuid,
        rating: Recall,
        due: NaiveDate,
    },
    Finish {
        id: Uuid,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn review_intervals_respect_last_available_day() {
        let d = NaiveDate::from_ymd_opt(2028, 2, 27).unwrap();
        let mut topic = Topic {
            recall: None,
            course_id: None,
            id: Uuid::nil(),
            title: String::new(),
            category: String::new(),
            study_stage: 1,
            study_until: None,
            completed: true,
            due_date: None,
            estimate_minutes: None,
            goal_id: None,
            minutes: 0,
        };
        assert_eq!(
            topic.next(d, Recall::Remembered),
            Some((2, NaiveDate::from_ymd_opt(2028, 3, 5).unwrap()))
        );
        assert_eq!(
            topic.next(d, Recall::Again),
            Some((0, d.succ_opt().unwrap()))
        );
        topic.study_stage = 4;
        topic.recall = Some(Recall::Hard);
        assert_eq!(
            topic.next(d, Recall::Hard),
            Some((3, d.succ_opt().unwrap()))
        );
        topic.study_until = NaiveDate::from_ymd_opt(2028, 2, 29);
        assert_eq!(
            topic.next(d, Recall::Remembered).unwrap().1,
            topic.study_until.unwrap()
        );
        assert!(topic
            .next(topic.study_until.unwrap(), Recall::Hard)
            .is_none());
        topic.completed = false;
        assert!(topic.next(d, Recall::Again).is_none());
    }
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Record {
    pub topics: i64,
    pub studied: i64,
    pub reviews: i64,
    pub minutes: i64,
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub revision: i32,
    pub steps: Vec<Step>,
    pub project_id: Option<Uuid>,
    pub goal_id: Option<Uuid>,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Step {
    pub stage: String,
    pub note: String,
    pub recorded_on: NaiveDate,
    pub task_id: Option<Uuid>,
    pub due_date: Option<NaiveDate>,
    pub completed: Option<bool>,
    pub start_time: Option<chrono::NaiveTime>,
    pub event_date: Option<NaiveDate>,
    pub focused: i64,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    pub title: String,
    pub kind: String,
    pub revision: i32,
    pub stage: String,
    pub note: String,
    pub project_id: Option<Uuid>,
    pub goal_id: Option<Uuid>,
    pub due: Option<NaiveDate>,
    pub time: Option<chrono::NaiveTime>,
}
pub const KINDS: [&str; 5] = ["Course", "Exam", "Certification", "Internship", "Job"];
pub fn stages(kind: &str) -> &'static [&'static str] {
    match kind {
        "Job" | "Internship" => &[
            "Interested",
            "Application deadline",
            "Applied",
            "Interview",
            "Follow-up",
            "Offer",
            "Accepted",
            "Declined",
            "Rejected",
            "Withdrawn",
        ],
        "Course" => &[
            "Planned",
            "Enrolled",
            "Studying",
            "Assignment",
            "Exam",
            "Completed",
            "Paused",
            "Withdrawn",
        ],
        "Exam" => &[
            "Preparing",
            "Registered",
            "Exam",
            "Passed",
            "Retake",
            "Cancelled",
        ],
        "Certification" => &["Preparing", "Exam", "Earned", "Renewal", "Expired"],
        _ => &[],
    }
}
impl Entry {
    pub fn valid(&self) -> bool {
        self.revision >= 0
            && !self.title.trim().is_empty()
            && self.title.chars().count() <= 140
            && self.note.chars().count() <= 500
            && stages(&self.kind).contains(&self.stage.as_str())
            && (self.due.is_some()
                || self.time.is_none()
                    && !matches!(
                        self.stage.as_str(),
                        "Interview"
                            | "Exam"
                            | "Application deadline"
                            | "Renewal"
                            | "Follow-up"
                            | "Assignment"
                    ))
    }
}
#[test]
fn stages_match_the_record() {
    assert!(!stages("Course").contains(&"Offer"));
    assert!(stages("Internship").contains(&"Interview"));
    assert!(stages("Unknown").is_empty());
}
