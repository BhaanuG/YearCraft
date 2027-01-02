use super::*;
use crate::{
    intelligence::IntelligencePreferences,
    planning::{DayPlan, Options, PlanChange, Review},
};
use rust_decimal::MathematicalOps;
#[derive(Serialize, Deserialize)]
pub(super) struct Pace {
    goal: Uuid,
    issued_on: NaiveDate,
    horizon: NaiveDate,
    observations: usize,
    target: Decimal,
    prediction: Forecast,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Forecast {
    month: NaiveDate,
    issued: DateTime<Utc>,
    estimate: Decimal,
    baseline: Decimal,
    // Older archives only recorded the selected model. Never reconstruct a
    // missing candidate using history that may have changed since issuance.
    #[serde(default)]
    candidate: Option<Decimal>,
    model: String,
    actual: Option<Decimal>,
}
fn error_totals(mut errors: impl Iterator<Item = Decimal>) -> Option<(Decimal, Decimal)> {
    errors.try_fold((Decimal::ZERO, Decimal::ZERO), |(abs, squares), e| {
        Some((
            abs.checked_add(e.abs())?,
            squares.checked_add(e.checked_mul(e)?)?,
        ))
    })
}
fn net(rows: &[FinancialTransaction], month: NaiveDate) -> Option<Decimal> {
    let mut income = None;
    let mut expense = None;
    for t in rows
        .iter()
        .filter(|t| t.occurred_on.with_day(1) == Some(month))
    {
        let total = if t.is_income {
            &mut income
        } else {
            &mut expense
        };
        *total.get_or_insert(Decimal::ZERO) += t.amount;
    }
    Some(income? - expense?)
}
impl Repository {
    pub(super) fn pace_note(&self, id: Uuid, currency: &str) -> Result<Option<String>> {
        let Some(value) = self.rows.get(&format!("pace|{id}")) else {
            return Ok(None);
        };
        let p: Pace = input(value.clone())?;
        if p.issued_on > self.today || p.horizon <= self.today {
            return Ok(None);
        }
        let quality = if p.observations < 3 {
            "Insufficient data to establish a pattern"
        } else {
            "Limited evidence"
        };
        Ok(Some(format!(" Original estimate on {} for {}: {} from {} dated contribution(s). {}. Assumes the same contribution pace, at least 30 days of exposure and no withdrawals. This is not available cash.",p.issued_on,p.horizon,format_money(p.prediction.estimate,currency),p.observations,quality)))
    }
    fn maintain_pace(&mut self) -> Result<()> {
        let goals = self
            .list::<SavingsGoal>("savings")?
            .into_iter()
            .map(|g| (g.id, g))
            .collect::<BTreeMap<_, _>>();
        for mut p in self.list::<Pace>("pace")? {
            let key = format!("pace|{}", p.goal);
            let Some(g) = goals
                .get(&p.goal)
                .filter(|g| g.target_date == Some(p.horizon) && g.target_amount == p.target)
            else {
                self.rows.remove(&key);
                continue;
            };
            let age = (self.today - p.horizon).num_days();
            if age > 400 {
                self.rows.remove(&key);
            } else if (0..=3).contains(&age) && p.prediction.actual.is_none() {
                p.prediction.actual = Some(g.current_amount);
                self.put("pace", g.id, p)?;
            }
        }
        let mut history = BTreeMap::new();
        // Older vaults stored amounts without dates. They count toward balances only.
        for (key, value) in self
            .rows
            .range("contribution_day|".to_string()..)
            .take_while(|(k, _)| k.starts_with("contribution_day|"))
        {
            let date = input::<NaiveDate>(value.clone())?;
            if !(0..180).contains(&(self.today - date).num_days()) {
                continue;
            }
            let (goal, amount): (Uuid, Decimal) =
                self.get("contributed", &key["contribution_day|".len()..])?;
            let row = history.entry(goal).or_insert((date, Decimal::ZERO, 0usize));
            row.0 = row.0.min(date);
            row.1 = row
                .1
                .checked_add(amount)
                .ok_or("Contribution total exceeds precision")?;
            row.2 += 1;
        }
        for (id, (first, total, observations)) in history {
            let Some(g) = goals.get(&id) else { continue };
            let Some(horizon) = g.target_date.filter(|d| *d > self.today) else {
                continue;
            };
            if self.rows.contains_key(&format!("pace|{id}")) {
                continue;
            }
            let elapsed = Decimal::from((self.today - first).num_days().max(30));
            let remaining = Decimal::from((horizon - self.today).num_days());
            let estimate = total
                .checked_mul(remaining)
                .and_then(|v| v.checked_div(elapsed))
                .and_then(|v| g.current_amount.checked_add(v))
                .ok_or("Forecast exceeds precision")?
                .round_dp_with_strategy(2, rust_decimal::RoundingStrategy::MidpointAwayFromZero);
            self.put(
                "pace",
                id,
                Pace {
                    goal: id,
                    issued_on: self.today,
                    horizon,
                    observations,
                    target: g.target_amount,
                    prediction: Forecast {
                        month: horizon,
                        issued: Utc::now(),
                        estimate,
                        baseline: g.current_amount,
                        candidate: None,
                        actual: None,
                        model: "savings-pace-v1".into(),
                    },
                },
            )?;
        }
        Ok(())
    }
    pub(super) fn consent(&self) -> Result<IntelligencePreferences> {
        self.rows
            .get("prefs|intelligence")
            .cloned()
            .map(input)
            .transpose()
            .map(Option::unwrap_or_default)
    }
    pub(super) fn options(&self) -> Result<Options> {
        Ok(self
            .rows
            .get("prefs|options")
            .cloned()
            .map(input)
            .transpose()?
            .unwrap_or(Options {
                adaptive: true,
                alerts: true,
                push: false,
                quiet_start: 22,
                quiet_end: 7,
            }))
    }
    pub(super) fn maintain(&mut self, path: &str) -> Result<()> {
        if path.starts_with("/api/tasks")
            || path.starts_with("/api/focus-sessions")
            || matches!(
                path,
                "/api/planning"
                    | "/api/intelligence/preferences"
                    | "/api/day-plan"
                    | "/api/local/checkpoint"
                    | "/api/study"
                    | "/api/intelligence/feedback"
            )
        {
            self.record_effort(Utc::now())?;
        }
        let prefs = self.consent()?;
        // Keep boundaries only. Recalculate evidence from consented records so
        // erasure and corrections also affect previously opened reviews.
        if !prefs.enabled || !prefs.scheduling_enabled {
            self.rows.remove("checkpoint|review_dates");
        } else if path == "/api/local/checkpoint" {
            let periods = self.review_periods()?;
            self.put("checkpoint", "review_dates", periods)?;
        }
        if !prefs.enabled || !prefs.finance_enabled {
            self.rows
                .retain(|k, _| !k.starts_with("predictions|") && !k.starts_with("pace|"));
            self.rows.remove("checkpoint|monthly");
            return Ok(());
        }
        if path == "/api/local/checkpoint"
            && self.rows.get("checkpoint|monthly") == Some(&json!(self.today))
        {
            return Ok(());
        }
        if !path.starts_with("/api/finances/")
            && !matches!(
                path,
                "/api/local/checkpoint"
                    | "/api/intelligence/preferences"
                    | "/api/cash"
                    | "/api/intelligence/feedback"
            )
        {
            return Ok(());
        }
        self.maintain_pace()?;
        let first = self.today.with_day(1).ok_or("Invalid planning month")?;
        let transactions = self.list::<FinancialTransaction>("transactions")?;
        let mut past = Vec::new();
        for mut f in self.list::<Forecast>("predictions")? {
            if (first - f.month).num_days() > 400 {
                self.rows.remove(&format!("predictions|{}", f.month));
                continue;
            }
            if f.month >= first {
                continue;
            }
            f.actual = net(&transactions, f.month);
            self.put("predictions", f.month, &f)?;
            if let (Some(actual), Some(candidate)) = (f.actual, f.candidate) {
                past.push((candidate - actual, f.baseline - actual));
            }
        }
        // A partial current month is never retrospectively counted as a forward forecast.
        if self.today == first
            && !self.rows.contains_key(&format!("predictions|{first}"))
            && !transactions.iter().any(|t| t.occurred_on >= first)
        {
            let mut history = Vec::new();
            for n in (1..=6).rev() {
                let d = first
                    .checked_sub_months(chrono::Months::new(n))
                    .ok_or("Invalid month")?;
                history.push((d, net(&transactions, d)));
            }
            if let Some(outlook) = accuracy::monthly(&history, first) {
                let baseline = history[5].1.ok_or("Missing monthly observations")?;
                let improved = past.len() < 3
                    || error_totals(past.iter().map(|p| p.0))
                        .zip(error_totals(past.iter().map(|p| p.1)))
                        .is_some_and(|(a, b)| a.0 < b.0 && a.1 <= b.1);
                let use_median = improved && outlook.median_won;
                self.put(
                    "predictions",
                    first,
                    Forecast {
                        month: first,
                        issued: Utc::now(),
                        baseline,
                        candidate: accuracy::median3(&history),
                        actual: None,
                        estimate: if use_median {
                            outlook.central
                        } else {
                            baseline
                        },
                        model: if use_median {
                            "median-3-v1"
                        } else {
                            "last-month-v1"
                        }
                        .into(),
                    },
                )?;
            }
        }
        self.put("checkpoint", "monthly", self.today)?;
        Ok(())
    }
    fn scores(&self) -> Result<Value> {
        let prefs = self.consent()?;
        let mut summaries = Vec::new();
        if prefs.enabled && prefs.finance_enabled {
            let rows = self.list::<Forecast>("predictions")?;
            if !rows.is_empty() {
                summaries.push(self.summary(&rows, false)?);
            }
            let pace = self
                .list::<Pace>("pace")?
                .into_iter()
                .filter(|p| p.issued_on <= self.today)
                .map(|p| p.prediction)
                .collect::<Vec<_>>();
            if !pace.is_empty() {
                summaries.push(self.summary(&pace, true)?);
            }
        }
        Ok(json!({"summaries":summaries}))
    }
    fn summary(&self, rows: &[Forecast], savings: bool) -> Result<Value> {
        let errors = rows
            .iter()
            .filter_map(|r| r.actual.map(|v| r.estimate - v))
            .collect::<Vec<_>>();
        let n = errors.len();
        let mut summary = json!({"category":"monthly_net","unit":self.rows.get("locale|default").and_then(|v|v["currency"].as_str()).unwrap_or("INR"),"model_version":"rolling-v1","evaluated_count":n,"pending_count":rows.iter().filter(|r|r.month.with_day(1)==self.today.with_day(1)).count(),"expired_count":rows.iter().filter(|r|r.actual.is_none()&&r.month<self.today.with_day(1).unwrap_or(self.today)).count(),"evidence_quality":accuracy::EvidenceQuality::from_samples(n).label()});
        if savings {
            summary["category"] = json!("savings");
            summary["model_version"] = json!("savings-pace-v1");
            let expired = rows
                .iter()
                .filter(|r| r.actual.is_none() && (self.today - r.month).num_days() > 3)
                .count();
            summary["expired_count"] = json!(expired);
            summary["pending_count"] = json!(rows.len() - n - expired);
        }
        if n >= 3 {
            let count = Decimal::from(n);
            let (absolute, sum) =
                error_totals(errors.iter().copied()).ok_or("Error exceeds precision")?;
            let (baseline, _) =
                error_totals(rows.iter().filter_map(|r| r.actual.map(|v| r.baseline - v)))
                    .ok_or("Error exceeds precision")?;
            summary["baseline_mae"] = json!((baseline / count).round_dp(2));
            summary["mae"] = json!((absolute / count).round_dp(2));
            summary["bias"] = json!((errors.iter().copied().sum::<Decimal>() / count).round_dp(2));
            summary["rmse"] = json!((sum / count).sqrt().map(|v| v.round_dp(2)));
        }
        Ok(summary)
    }
    fn review(&self, period: &str, start: NaiveDate, end: NaiveDate) -> Result<Review> {
        let zone = self.zone()?;
        let prefs = self.consent()?;
        let inside =
            |at: DateTime<Utc>| (start..end).contains(&at.with_timezone(&zone).date_naive());
        let mut r = Review {
            period: period.into(),
            starts_on: start,
            ends_before: end,
            completed_tasks: 0,
            focus_minutes: 0,
            milestones: None,
            details: Default::default(),
            reflection: self
                .rows
                .get(&format!("reflection|{period}:{start}"))
                .and_then(|v| v.as_str())
                .unwrap_or_default()
                .into(),
        };
        if prefs.enabled && prefs.scheduling_enabled {
            let mut effort = BTreeMap::new();
            for s in self.list::<FocusSession>("focus")? {
                if s.mode == "break" || s.actual_minutes <= 0 || s.ended_at < s.started_at {
                    continue;
                }
                if inside(s.started_at) {
                    r.focus_minutes += i64::from(s.actual_minutes);
                }
                if let Some(id) = s.task_id {
                    effort
                        .entry(id)
                        .or_insert_with(Vec::new)
                        .push((s.ended_at, i64::from(s.actual_minutes)));
                }
            }
            let mut completed = HashSet::new();
            let mut high = 0;
            let mut open = 0;
            let mut errors = Vec::new();
            for t in self.list::<TaskItem>("tasks")? {
                if !t.completed && t.due_date.is_some_and(|day| (start..end).contains(&day)) {
                    open += 1;
                }
                let Some(at) = t.completed_at.filter(|&at| t.completed && inside(at)) else {
                    continue;
                };
                completed.insert(t.id);
                high += i64::from(t.priority == 2);
                if let (Some(estimate), Some(sessions)) = (
                    self.get::<TaskPlan>("plans", t.id)?.estimate_minutes,
                    effort.get(&t.id),
                ) {
                    let actual: i64 = sessions
                        .iter()
                        .filter(|(end, _)| *end <= at)
                        .map(|(_, minutes)| minutes)
                        .sum();
                    if actual > 0 {
                        errors.push(actual.abs_diff(i64::from(estimate)));
                    }
                }
            }
            r.completed_tasks = completed.len() as i64;
            if open > 0 {
                r.details
                    .insert("Due in period and still open".into(), open.to_string());
            }
            if !completed.is_empty() {
                let projects = self
                    .list::<ProjectEdit>("projects")?
                    .iter()
                    .filter(|p| p.tasks.iter().any(|id| completed.contains(id)))
                    .count();
                r.details
                    .insert("Projects with completed tasks".into(), projects.to_string());
                r.details
                    .insert("High priority completions".into(), high.to_string());
            }
            if errors.len() >= 3 {
                let middle = (errors.len() - 1) / 2;
                r.details.insert(
                    "Median absolute estimate error in minutes".into(),
                    errors.select_nth_unstable(middle).1.to_string(),
                );
            }
        }
        if prefs.enabled && prefs.finance_enabled {
            let mut net = None;
            for t in self
                .list::<FinancialTransaction>("transactions")?
                .into_iter()
                .filter(|t| (start..end).contains(&t.occurred_on))
            {
                let balance = net.get_or_insert(Decimal::ZERO);
                *balance = balance
                    .checked_add(if t.is_income { t.amount } else { -t.amount })
                    .ok_or("Review total exceeds supported range")?;
            }
            if let Some(amount) = net {
                r.details
                    .insert("Net recorded flow".into(), amount.to_string());
            }
        }
        if prefs.enabled && prefs.wellness_enabled {
            let sleep: Vec<_> = self
                .list::<HealthLog>("health")?
                .into_iter()
                .filter(|h| (start..end).contains(&h.logged_on))
                .filter_map(|h| h.sleep_hours)
                .collect();
            if sleep.len() >= 5 {
                let avg = sleep.iter().sum::<Decimal>() / Decimal::from(sleep.len());
                r.details.insert(
                    "Average sleep hours".into(),
                    avg.round_dp_with_strategy(
                        2,
                        rust_decimal::RoundingStrategy::MidpointAwayFromZero,
                    )
                    .to_string(),
                );
                r.details
                    .insert("Nights recorded".into(), sleep.len().to_string());
            }
        }
        if prefs.enabled && prefs.goals_enabled {
            let reached = self
                .list::<GoalItem>("goals")?
                .iter()
                .filter(|g| g.completed_at.is_some_and(inside))
                .count();
            if reached > 0 {
                r.details
                    .insert("Goals reached".into(), reached.to_string());
            }
            r.milestones = Some(
                self.list::<GoalItem>("goals")?
                    .iter()
                    .flat_map(|g| &g.milestones)
                    .filter(|m| m.completed && m.completed_at.is_some_and(inside))
                    .count() as i64,
            );
        }
        if prefs.enabled && prefs.habits_enabled {
            let checkins = self.list::<ToggleHabitRequest>("checkins")?;
            let completed = checkins
                .iter()
                .filter(|r| (start..end).contains(&r.logged_on) && r.completed && !r.skipped)
                .count();
            if completed > 0 {
                r.details
                    .insert("Habit completions".into(), completed.to_string());
            }
        }
        Ok(r)
    }
    fn review_periods(&self) -> Result<Vec<(String, NaiveDate, NaiveDate)>> {
        let day = self.today;
        let first = day.with_day(1).ok_or("Invalid month")?;
        let monday = day - chrono::Duration::days(day.weekday().num_days_from_monday().into());
        let quarter = first
            .with_month(1 + day.month0() / 3 * 3)
            .ok_or("Invalid quarter")?;
        let year = first.with_month(1).ok_or("Invalid year")?;
        let mut periods: Vec<(String, NaiveDate, NaiveDate)> = self
            .rows
            .get("checkpoint|review_dates")
            .cloned()
            .map(input)
            .transpose()?
            .unwrap_or_default();
        periods.extend([
            ("weekly".into(), monday - chrono::Duration::weeks(1), monday),
            ("monthly".into(), first - chrono::Months::new(1), first),
            (
                "quarterly".into(),
                quarter - chrono::Months::new(3),
                quarter,
            ),
            ("annual".into(), year - chrono::Months::new(12), year),
        ]);
        // Reflections saved before the date index was introduced remain accessible.
        for key in self
            .rows
            .keys()
            .filter_map(|k| k.strip_prefix("reflection|"))
        {
            let (period, date) = key.split_once(':').ok_or("Invalid review reference")?;
            let start: NaiveDate = date.parse().map_err(|_| "Invalid review date")?;
            let end = match period {
                "weekly" => start.checked_add_days(chrono::Days::new(7)),
                "monthly" => start.checked_add_months(chrono::Months::new(1)),
                "quarterly" => start.checked_add_months(chrono::Months::new(3)),
                "annual" => start.checked_add_months(chrono::Months::new(12)),
                _ => None,
            }
            .ok_or("Invalid review period")?;
            periods.push((period.into(), start, end));
        }
        periods.retain(|(_, start, end)| start < end && *end <= day);
        periods.sort_by_key(|(_, start, end)| std::cmp::Reverse((*end, *start)));
        periods.dedup();
        periods.truncate(100);
        Ok(periods)
    }
    pub(super) fn reviews(&self) -> Result<Vec<Review>> {
        let mut reviews = vec![];
        for (period, start, end) in self.review_periods()? {
            let r = self.review(&period, start, end)?;
            if r.completed_tasks != 0
                || r.focus_minutes != 0
                || r.milestones.unwrap_or_default() != 0
                || !r.details.is_empty()
                || !r.reflection.is_empty()
            {
                reviews.push(r);
            }
        }
        Ok(reviews)
    }
    pub(super) fn day(&mut self, m: &str, path: &str, b: Value) -> Result<Value> {
        match (m, path) {
            ("PUT", "/api/local/checkpoint") => Ok(Value::Null),
            ("GET", "/api/intelligence/predictions") => self.scores(),
            ("PUT", "/api/day-plan") => {
                match input::<PlanChange>(b)? {
                    PlanChange::Options(o)
                        if (0..24).contains(&o.quiet_start)
                            && (0..24).contains(&o.quiet_end)
                            && !o.push =>
                    {
                        self.put("prefs", "options", o)?;
                    }
                    PlanChange::Reset => {
                        self.rows.retain(|k, _| !k.starts_with("feedback|"));
                        self.put("prefs", "reset", Utc::now())?;
                    }
                    PlanChange::Reflect {
                        period,
                        starts_on,
                        text,
                    } if text.len() <= 10000
                        && self
                            .reviews()?
                            .iter()
                            .any(|r| r.period == period && r.starts_on == starts_on) =>
                    {
                        self.put("reflection", format!("{period}:{starts_on}"), text)?;
                    }
                    _ => return Err("Unavailable notification or invalid preference".into()),
                }
                Ok(json!({}))
            }
            ("GET", "/api/day-plan") => {
                let prefs = self.consent()?;
                let mut d = DayPlan {
                    options: self.options()?,
                    today: self.today,
                    brief: vec![],
                    notices: vec![],
                    reviews: self.reviews()?,
                    today_free: None,
                    week_free: None,
                    workload: 0,
                    unknown: 0,
                    quiet: false,
                    outcomes: self.task_outcomes(&prefs, Utc::now())?,
                    targets: vec![],
                };
                if prefs.enabled && prefs.scheduling_enabled {
                    let mut tasks = self.list::<TaskItem>("tasks")?;
                    tasks.sort_by_key(|t| {
                        (
                            t.due_date.is_none(),
                            t.due_date,
                            std::cmp::Reverse(t.priority),
                        )
                    });
                    if d.options.adaptive {
                        if let Some(summary) = self
                            .rows
                            .get("effort_summary|minutes")
                            .and_then(Value::as_str)
                        {
                            d.outcomes.push(summary.to_owned());
                        }
                    }
                    let events = self.list::<CalendarEvent>("events")?;
                    let now = Utc::now().with_timezone(&self.zone()?);
                    let hours = self
                        .rows
                        .get("hours|default")
                        .cloned()
                        .map(input::<Hours>)
                        .transpose()?;
                    if let Some(h) = hours {
                        let mut total = 0;
                        for i in 0..7 {
                            let day = self.today + chrono::Duration::days(i);
                            let mut free = 0;
                            if h.weekdays
                                .contains(&day.weekday().number_from_monday().to_string())
                            {
                                let start = day.and_time(h.starts).max(now.naive_local());
                                let end = (day
                                    + chrono::Duration::days(i64::from(h.ends <= h.starts)))
                                .and_time(h.ends);
                                let mut busy = events
                                    .iter()
                                    .filter_map(|e| {
                                        let from =
                                            e.event_date.and_time(e.start_time.unwrap_or_default());
                                        let until = if e.all_day {
                                            e.event_date.succ_opt()?.and_time(NaiveTime::MIN)
                                        } else {
                                            let t = e.end_time?;
                                            (e.event_date
                                                + chrono::Duration::days(i64::from(
                                                    t <= from.time(),
                                                )))
                                            .and_time(t)
                                        };
                                        (from < end && until > start)
                                            .then_some((from.max(start), until.min(end)))
                                    })
                                    .collect::<Vec<_>>();
                                busy.sort();
                                let mut cursor = start;
                                for (from, to) in busy.into_iter().chain([(end, end)]) {
                                    free +=
                                        ((from - cursor).num_minutes() - i64::from(h.pause)).max(0);
                                    cursor = cursor.max(to);
                                }
                            }
                            if i == 0 {
                                d.today_free = Some(free)
                            }
                            total += free;
                        }
                        d.week_free = Some(total);
                    }
                    // The scenario compares all open work against the user's chosen horizon.
                    let mut remaining = BTreeMap::new();
                    for task in tasks.iter().filter(|t| !t.completed) {
                        let p: TaskPlan = self.get("plans", task.id)?;
                        let learned = if p.estimate_minutes.is_none() && d.options.adaptive {
                            self.effort_minutes(task.id)?
                        } else {
                            None
                        };
                        let minutes = p
                            .estimate_minutes
                            .map(i64::from)
                            .or(learned)
                            .filter(|m| *m > task.focus_minutes)
                            .map(|m| m - task.focus_minutes);
                        d.workload += minutes.unwrap_or_default();
                        d.unknown += i64::from(minutes.is_none());
                        remaining.insert(task.id, minutes);
                        if d.brief.len() < 3 {
                            let blocked = p
                                .prerequisite
                                .is_some_and(|id| tasks.iter().any(|t| t.id == id && !t.completed));
                            d.brief.push(format!(
                                "{}{}{}",
                                task.title,
                                if blocked { " · prerequisite open" } else { "" },
                                learned
                                    .map(|v| format!(" · estimated {v} min from logged focus"))
                                    .unwrap_or_default()
                            ));
                        }
                    }
                    let mut groups = BTreeMap::<String, HashSet<Uuid>>::new();
                    for project in self.list::<ProjectEdit>("projects")? {
                        groups
                            .entry(format!("Project · {}", project.name))
                            .or_default()
                            .extend(project.tasks);
                    }
                    if prefs.goals_enabled {
                        for links in self.list::<GoalLinks>("links")? {
                            if let Some(goal) = self
                                .rows
                                .get(&format!("goals|{}", links.goal))
                                .and_then(|v| v["title"].as_str())
                            {
                                groups
                                    .entry(format!("Goal · {goal}"))
                                    .or_default()
                                    .extend(links.tasks);
                            }
                        }
                    }
                    for (label, ids) in groups {
                        let mut minutes = 0;
                        let mut missing = 0;
                        for value in ids.iter().filter_map(|id| remaining.get(id)) {
                            minutes += value.unwrap_or_default();
                            missing += i64::from(value.is_none());
                        }
                        if minutes > 0 || missing > 0 {
                            d.targets.push((label, minutes, missing));
                        }
                    }
                }
                if prefs.enabled && prefs.habits_enabled {
                    if let Some(h) = self.habits(self.today)?.iter().find(|h| h.needs_checkin()) {
                        d.brief.push(format!("Habit · {}", h.name))
                    }
                }
                Ok(json!(d))
            }
            _ => Err("This action is unavailable in local mode. No data was sent.".into()),
        }
    }
}
