//! Same-title logged effort. Keep forecasts fixed and derive outcomes from live sessions.
use super::*;
use std::cmp::Reverse;

#[test]
fn compare_only_forward_logged_effort() {
    let now = Utc::now();
    let mut repo = Repository {
        owner: Uuid::new_v4(),
        today: now.date_naive(),
        rows: Default::default(),
    };
    let new_task = |r: &mut Repository| {
        let task = r
            .tasks(
                "POST",
                "/api/tasks",
                json!({"title":"Practice","due_date":r.today}),
            )
            .unwrap();
        input::<TaskItem>(task).unwrap()
    };
    let finish = |r: &mut Repository, mut task: TaskItem, minutes: i32, at: DateTime<Utc>| {
        let id = Uuid::new_v4();
        let start = at - chrono::Duration::minutes(i64::from(minutes));
        r.put(
            "focus",
            id,
            FocusSession {
                id,
                user_id: r.owner,
                task_id: Some(task.id),
                local_start: start.naive_utc(),
                today: false,
                interruptions: 0,
                mode: "pomodoro".into(),
                planned_minutes: 25,
                actual_minutes: minutes,
                started_at: start,
                ended_at: at,
                notes: String::new(),
            },
        )
        .unwrap();
        task.completed = true;
        task.completed_at = Some(at);
        task.focus_minutes = i64::from(minutes);
        r.put("tasks", task.id, task).unwrap();
        id
    };
    let cutoff = now - chrono::Duration::days(1);
    for (days, m) in [(4, 10), (3, 20), (2, 40)] {
        let t = new_task(&mut repo);
        finish(&mut repo, t, m, now - chrono::Duration::days(days));
    }
    let pending = (0..3).map(|_| new_task(&mut repo)).collect::<Vec<_>>();
    repo.record_effort(cutoff).unwrap();
    let mut last = Uuid::nil();
    for (i, t) in pending.into_iter().enumerate() {
        assert_eq!(repo.effort_minutes(t.id).unwrap(), Some(20));
        last = finish(
            &mut repo,
            t,
            25,
            cutoff + chrono::Duration::hours(1 + i as i64),
        );
    }
    repo.record_effort(now).unwrap();
    let summary = repo.rows["effort_summary|minutes"].as_str().unwrap();
    assert!(summary.contains("MAE 5.0 min vs 15.0 min"));
    assert!(summary.contains("RMSE 5.0 min"));
    assert!(summary.contains("bias -5.0 min"));
    repo.rows.get_mut(&format!("focus|{last}")).unwrap()["started_at"] =
        json!(cutoff - chrono::Duration::minutes(1));
    repo.record_effort(now).unwrap();
    assert!(!repo.rows.contains_key("effort_summary|minutes"));
    repo.apply("PUT", "/api/day-plan", json!("reset")).unwrap();
    assert!(!repo.rows.keys().any(|k| k.starts_with("effort|")));
}

#[test]
fn latest_wins_when_median_is_less_reliable() {
    let mut history = History::default();
    let now = Utc::now();
    for (days, m) in [(3, 10), (2, 15), (1, 25)] {
        history.observations.push((
            now - chrono::Duration::days(days),
            Reverse(Uuid::new_v4()),
            m,
        ));
    }
    history.paired = vec![(-10, -1), (-9, 2), (-12, 0)];
    assert_eq!(history.estimate(now).unwrap().predicted, 25);
}

#[derive(Serialize, Deserialize)]
pub(super) struct Estimate {
    issued: DateTime<Utc>,
    model: String,
    samples: usize,
    median: i64,
    latest: i64,
    predicted: i64,
}

#[derive(Default)]
struct History {
    observations: Vec<(DateTime<Utc>, Reverse<Uuid>, i64)>,
    paired: Vec<(i64, i64)>,
}
impl History {
    fn estimate(mut self, issued: DateTime<Utc>) -> Option<Estimate> {
        let samples = self.observations.len();
        if samples < 3 {
            return None;
        }
        let latest = self.observations.iter().max()?.2;
        self.observations.sort_unstable_by_key(|v| v.2);
        let median = self.observations[(samples - 1) / 2].2;
        let totals = |median: bool| {
            self.paired
                .iter()
                .fold((0i128, 0i128), |(abs, sq), &(a, b)| {
                    let e = i128::from(if median { a } else { b });
                    (abs + e.abs(), sq + e * e)
                })
        };
        let (a, b) = totals(true);
        let (c, d) = totals(false);
        let predicted = if self.paired.len() >= 3 && (a >= c || b > d) {
            latest
        } else {
            median
        };
        (1..=1440).contains(&predicted).then_some(Estimate {
            issued,
            model: "same-title-focus-v1".into(),
            samples,
            median,
            latest,
            predicted,
        })
    }
}

impl Repository {
    pub(super) fn record_effort(&mut self, now: DateTime<Utc>) -> Result<()> {
        let prefs = self.consent()?;
        self.rows.remove("effort_summary|minutes");
        if !prefs.enabled || !prefs.scheduling_enabled || !self.options()?.adaptive {
            self.rows.retain(|k, _| !k.starts_with("effort|"));
            return Ok(());
        }
        let reset = self
            .rows
            .get("prefs|reset")
            .cloned()
            .map(input::<DateTime<Utc>>)
            .transpose()?;
        let since = reset
            .unwrap_or(DateTime::<Utc>::MIN_UTC)
            .max(now - chrono::Duration::days(180));
        let mut expired = Vec::new();
        for (key, v) in self
            .rows
            .range("effort|".to_owned()..)
            .take_while(|(k, _)| k.starts_with("effort|"))
        {
            let e: Estimate = input(v.clone())?;
            if e.issued <= since
                || e.issued > now
                || e.samples < 3
                || !(1..=1440).contains(&e.predicted)
                || !(1..=259200).contains(&e.latest)
                || !(1..=259200).contains(&e.median)
            {
                expired.push(key.clone());
            }
        }
        for key in expired {
            self.rows.remove(&key);
        }
        let mut history = BTreeMap::<String, History>::new();
        let mut sessions = BTreeMap::<Uuid, Vec<FocusSession>>::new();
        for s in self.list::<FocusSession>("focus")? {
            if s.user_id == self.owner && s.mode != "break" && s.actual_minutes > 0 {
                if let Some(id) = s.task_id {
                    sessions.entry(id).or_default().push(s);
                }
            }
        }
        let mut open = Vec::new();
        let mut errors = Vec::new();
        for t in self.list::<TaskItem>("tasks")? {
            let label = t.title.trim().to_lowercase();
            if t.user_id != self.owner || label.is_empty() {
                continue;
            }
            if !t.completed {
                if !sessions.contains_key(&t.id)
                    && !self.rows.contains_key(&format!("effort|{}", t.id))
                    && self
                        .get::<TaskPlan>("plans", t.id)?
                        .estimate_minutes
                        .is_none()
                {
                    open.push((t.due_date.is_none(), t.due_date, t.id, label));
                }
                continue;
            }
            let Some(at) = t.completed_at.filter(|d| *d > since && *d <= now) else {
                continue;
            };
            let Some(rows) = sessions.get(&t.id) else {
                continue;
            };
            if rows
                .iter()
                .any(|s| s.started_at <= since || s.ended_at < s.started_at || s.ended_at > at)
            {
                continue;
            }
            let observed = rows
                .iter()
                .map(|s| i64::from(s.actual_minutes))
                .sum::<i64>();
            let h = history.entry(label).or_default();
            h.observations.push((at, Reverse(t.id), observed));
            if let Some(v) = self.rows.get(&format!("effort|{}", t.id)) {
                let e: Estimate = input(v.clone())?;
                if at > e.issued && rows.iter().all(|s| s.started_at >= e.issued) {
                    h.paired.push((e.median - observed, e.latest - observed));
                    errors.push((e.predicted - observed, e.latest - observed));
                }
            }
        }
        let models = history
            .into_iter()
            .filter_map(|(k, h)| h.estimate(now).map(|e| (k, e)))
            .collect::<BTreeMap<_, _>>();
        open.sort_unstable();
        for (id, e) in open
            .into_iter()
            .filter_map(|(_, _, id, label)| models.get(&label).map(|e| (id, e)))
            .take(100)
        {
            self.put("effort", id, e)?;
        }
        if errors.len() >= 3 {
            let n = Decimal::from(errors.len());
            let mut a = Decimal::ZERO;
            let mut b = Decimal::ZERO;
            let mut sq = Decimal::ZERO;
            let mut bias = Decimal::ZERO;
            for (e, last) in errors {
                let v = Decimal::from(e);
                a += v.abs();
                b += Decimal::from(last).abs();
                sq += v * v;
                bias += v;
            }
            use rust_decimal::MathematicalOps;
            let rmse = (sq / n).sqrt().ok_or("Invalid effort error")?;
            self.put("effort_summary","minutes",format!("Recorded focus only · {n} completed estimates over 180 days. MAE {:.1} min vs {:.1} min for latest completion. RMSE {:.1} min. Signed bias {:+.1} min (positive means overestimate). Unrecorded work is unknown.",a/n,b/n,rmse,bias/n))?;
        }
        Ok(())
    }
    pub(super) fn effort_minutes(&self, id: Uuid) -> Result<Option<i64>> {
        self.rows
            .get(&format!("effort|{id}"))
            .cloned()
            .map(input::<Estimate>)
            .transpose()
            .map(|v| v.map(|e| e.predicted))
    }
}
