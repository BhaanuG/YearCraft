use chrono::{Days, NaiveDate};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
pub struct StudyQueue {
    pub today: NaiveDate,
    pub topics: Vec<Topic>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Topic {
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

#[derive(Clone, Copy, Serialize, Deserialize)]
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
        if !self.completed {
            return None;
        }
        let stage = match rating {
            Recall::Again => 0,
            Recall::Hard => (self.study_stage - 1).max(0),
            Recall::Remembered => (self.study_stage + 1).min(5),
        };
        let days = [1, 3, 7, 14, 30, 60][stage as usize];
        let proposed = today.checked_add_days(Days::new(days))?;
        let due = self.study_until.map_or(proposed, |end| end.min(proposed));
        (due > today).then_some((stage, due))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudyChange {
    Start {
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
