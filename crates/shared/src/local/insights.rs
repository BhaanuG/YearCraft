use super::*;
use crate::intelligence::*;
use std::collections::HashMap;

#[test]
fn ranking_requires_recent_decisions_and_linked_completion() {
    let now = Utc::now();
    let mut r = Repository {
        owner: Uuid::new_v4(),
        today: now.date_naive(),
        rows: Default::default(),
    };
    let category = InsightCategory::Finance;
    let score = |r: &Repository| {
        r.weights(&r.consent().unwrap(), now)
            .unwrap()
            .get(&category)
            .copied()
            .unwrap_or_default()
    };
    let mut task: TaskItem = input(
        r.tasks("POST", "/api/tasks", json!({"title":"Review budget"}))
            .unwrap(),
    )
    .unwrap();
    let id = task.id;
    for (i, days) in [91, -1, 0, 29, 60].into_iter().enumerate() {
        if i == 4 {
            assert_eq!(score(&r), 0);
        }
        r.put("feedback",i,json!({"payload":{"category":category},"generated_at":now-chrono::Duration::days(days),"status":"accepted","operation":"task","result_id":if i==2{id}else{Uuid::new_v4()}})).unwrap();
    }
    assert_eq!(score(&r), 3);
    task.completed = true;
    task.completed_at = Some(now);
    r.put("tasks", id, &task).unwrap();
    assert_eq!(score(&r), 5);
    let lines = r.task_outcomes(&r.consent().unwrap(), now).unwrap();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].contains("completed"));
    assert!(lines[1].contains("unavailable"));
    task.user_id = Uuid::new_v4();
    r.put("tasks", id, &task).unwrap();
    assert_eq!(score(&r), 3);
    assert!(r.task_outcomes(&r.consent().unwrap(), now).unwrap()[0].contains("unavailable"));
    task.user_id = r.owner;
    r.put("tasks", id, &task).unwrap();
    let mut prefs = r.consent().unwrap();
    prefs.scheduling_enabled = false;
    assert!(r.task_outcomes(&prefs, now).unwrap().is_empty());
    prefs.scheduling_enabled = true;
    prefs.habits_enabled = false;
    r.apply("PUT", "/api/intelligence/preferences", json!(prefs))
        .unwrap();
    assert_eq!(score(&r), 5);
    r.apply("PUT", "/api/day-plan", json!("reset")).unwrap();
    assert_eq!(score(&r), 0);
    assert!(r.task_outcomes(&prefs, now).unwrap().is_empty());
}

fn snoozed(row: &Value) -> bool {
    row["status"] == "snoozed"
        && input::<DateTime<Utc>>(row["generated_at"].clone())
            .is_ok_and(|at| Utc::now() - at < chrono::Duration::hours(24))
}
fn permitted(p: &IntelligencePreferences, category: InsightCategory) -> bool {
    p.enabled
        && match category {
            InsightCategory::Finance => p.finance_enabled,
            InsightCategory::Scheduling => p.scheduling_enabled,
            InsightCategory::Goal => p.goals_enabled,
            InsightCategory::Habit => p.habits_enabled,
            InsightCategory::Wellness => p.wellness_enabled,
        }
}

fn feedback_allowed(prefs: &IntelligencePreferences, v: &Value) -> bool {
    input(v["payload"]["category"].clone()).is_ok_and(|c| permitted(prefs, c))
        && (!matches!(v["operation"].as_str(), Some("task" | "event")) || prefs.scheduling_enabled)
}

impl Repository {
    fn action_snapshot(&self, row: &Value) -> Result<Value> {
        let id: Uuid = input(row["result_id"].clone())?;
        let source = &row["payload"]["sources"][0];
        let item = match row["operation"].as_str() {
            Some("task") => {
                let task: TaskItem = self.get("tasks", id)?;
                let plan: TaskPlan = self.get("plans", id)?;
                let goal: Uuid = input(source.clone())?;
                if task.completed
                    || task.focus_minutes != 0
                    || self
                        .rows
                        .get("timer|active")
                        .is_some_and(|v| v["task_id"] == json!(id))
                    || !self.get::<GoalLinks>("links", goal)?.tasks.contains(&id)
                    || self
                        .list::<GoalLinks>("links")?
                        .iter()
                        .any(|g| g.goal != goal && g.tasks.contains(&id))
                    || self
                        .list::<ProjectEdit>("projects")?
                        .iter()
                        .any(|p| p.tasks.contains(&id))
                    || self
                        .list::<FocusSession>("focus")?
                        .iter()
                        .any(|s| s.task_id == Some(id))
                    || self
                        .list::<TaskItem>("tasks")?
                        .iter()
                        .any(|t| t.parent_id == Some(id))
                    || self
                        .list::<TaskPlan>("plans")?
                        .iter()
                        .any(|p| p.prerequisite == Some(id))
                {
                    return Err("Task in use".into());
                }
                json!((task, plan))
            }
            Some("milestone") => {
                let g: GoalItem = self.get("goals", input::<Uuid>(source.clone())?)?;
                json!(g
                    .milestones
                    .iter()
                    .find(|m| m.id == id && !m.completed)
                    .ok_or("Milestone changed")?)
            }
            Some("deadline") if source == &json!(id) => {
                json!(self.get::<SavingsGoal>("savings", id)?)
            }
            Some("routine") if source == &json!(id) => {
                let prefix = format!("checkins|{id}:");
                let last = self.rows.iter().rfind(|(k, _)| k.starts_with(&prefix));
                json!((self.get::<HabitItem>("habits", id)?, last))
            }
            Some("event")
                if row["id"]
                    .as_str()
                    .is_some_and(|s| s.starts_with("schedule:block:")) =>
            {
                json!([
                    self.get::<CalendarEvent>("events", id)?,
                    self.get::<Uuid>("event_task", id)?
                ])
            }
            Some("event") => json!(self.get::<CalendarEvent>("events", id)?),
            _ => return Err("Unknown change".into()),
        };
        Ok(item)
    }
    fn can_reverse(&self, row: &Value) -> bool {
        row["undone"] == false
            && !row["snapshot"].is_null()
            && input::<DateTime<Utc>>(row["generated_at"].clone()).is_ok_and(|at| {
                (chrono::Duration::zero()..chrono::Duration::days(7)).contains(&(Utc::now() - at))
            })
            && self
                .action_snapshot(row)
                .is_ok_and(|current| current == row["snapshot"])
    }
    fn reverse(&mut self, key: &str) -> Result<Value> {
        let mut row: Value = self.get("feedback", key)?;
        if row["undone"] == true {
            return Ok(json!({}));
        }
        if !self.can_reverse(&row) {
            return Err("Change has expired or is in use".into());
        }
        let id: Uuid = input(row["result_id"].clone())?;
        let previous = row["previous_value"].as_str().unwrap_or_default();
        match row["operation"].as_str() {
            Some("task") => {
                self.tasks("DELETE", &format!("/api/tasks/{id}"), Value::Null)?;
            }
            Some("milestone") => {
                self.life(
                    "DELETE",
                    &format!("/api/goals/milestones/{id}"),
                    Value::Null,
                )?;
            }
            Some("event") => {
                self.life("DELETE", &format!("/api/calendar/events/{id}"), Value::Null)?;
            }
            Some("deadline") => {
                let mut g: SavingsGoal = self.get("savings", id)?;
                g.target_date = Some(previous.parse().map_err(|_| "Invalid original date")?);
                self.put("savings", id, g)?;
            }
            Some("routine") => {
                let mut h: HabitItem = self.get("habits", id)?;
                let target = previous.parse().map_err(|_| "Invalid previous target")?;
                if !(1..=7).contains(&target) {
                    return Err("Invalid previous target".into());
                }
                h.target_per_week = target;
                self.put("habits", id, h)?;
            }
            _ => return Err("Unknown change".into()),
        }
        row["undone"] = json!(true);
        self.put("feedback", key, row)
    }
    fn linked_task(&self, feedback: &Value) -> Result<Option<&Value>> {
        let id = input::<Uuid>(feedback["result_id"].clone())?;
        Ok(self
            .rows
            .get(&format!("tasks|{id}"))
            .filter(|t| t["user_id"] == json!(self.owner)))
    }

    pub(super) fn task_outcomes(
        &self,
        prefs: &IntelligencePreferences,
        now: DateTime<Utc>,
    ) -> Result<Vec<String>> {
        if !prefs.enabled || !prefs.scheduling_enabled {
            return Ok(vec![]);
        }
        let mut lines = Vec::new();
        for (_, v) in self
            .rows
            .range("feedback|".to_owned()..)
            .take_while(|(k, _)| k.starts_with("feedback|"))
        {
            let Some(status @ ("accepted" | "modified")) = v["status"].as_str() else {
                continue;
            };
            if v["operation"] != "task"
                || !permitted(prefs, input(v["payload"]["category"].clone())?)
            {
                continue;
            }
            let at = input::<DateTime<Utc>>(v["generated_at"].clone())?;
            if at > now || now - at >= chrono::Duration::days(90) {
                continue;
            }
            let outcome = if v["undone"] == true {
                "undone"
            } else {
                match self.linked_task(v)? {
                    Some(t) if t["completed"] == true => "completed",
                    Some(t) if t["completed"] == false => "open",
                    _ => "current status unavailable",
                }
            };
            let name = v["result_name"].as_str().unwrap_or("Task");
            lines.push((
                std::cmp::Reverse(at),
                format!("{name} · {status} · task created · {outcome}"),
            ));
        }
        lines.sort();
        Ok(lines.into_iter().take(10).map(|(_, s)| s).collect())
    }

    fn weights(
        &self,
        prefs: &IntelligencePreferences,
        now: DateTime<Utc>,
    ) -> Result<HashMap<InsightCategory, i64>> {
        let mut groups = HashMap::new();
        if !prefs.enabled || !self.options()?.adaptive {
            return Ok(groups);
        }
        let mut counts: HashMap<InsightCategory, [i64; 8]> = HashMap::new();
        let reset = self
            .rows
            .get("prefs|reset")
            .cloned()
            .map(input::<DateTime<Utc>>)
            .transpose()?;
        for (_, v) in self
            .rows
            .range("feedback|".to_owned()..)
            .take_while(|(k, _)| k.starts_with("feedback|"))
        {
            let category = input(v["payload"]["category"].clone())?;
            if !permitted(prefs, category)
                || v["undone"] == true
                || (v["operation"] == "task" && !prefs.scheduling_enabled)
            {
                continue;
            }
            let at = input::<DateTime<Utc>>(v["generated_at"].clone())?;
            let age = now - at;
            if at > now || age >= chrono::Duration::days(90) || reset.is_some_and(|d| at <= d) {
                continue;
            }
            let index = match v["status"].as_str() {
                Some("accepted" | "modified") => 0,
                Some("dismissed") => 1,
                Some("snoozed") => 2,
                _ => continue,
            };
            let offset = if age <= chrono::Duration::days(30) {
                0
            } else {
                4
            };
            let group = counts.entry(category).or_default();
            group[offset + index] += 1;
            if index == 0
                && v["operation"] == "task"
                && self.linked_task(v)?.is_some_and(|t| t["completed"] == true)
            {
                group[offset + 3] += 1;
            }
        }
        for (category, samples) in counts {
            groups.insert(category, planning::recent_weight(samples));
        }
        Ok(groups)
    }
    fn recommendations(&self) -> Result<Vec<Recommendation>> {
        let prefs = self
            .rows
            .get("prefs|intelligence")
            .cloned()
            .map(input::<IntelligencePreferences>)
            .transpose()?
            .unwrap_or_default();
        if !prefs.enabled {
            return Ok(Vec::new());
        }
        let today = self.today;
        let overdue: Vec<_> = if prefs.scheduling_enabled {
            self.list::<TaskItem>("tasks")?
                .into_iter()
                .filter(|t| !t.completed && t.due_date.is_some_and(|d| d < today))
                .map(|t| (t.id, t.title))
                .collect()
        } else {
            vec![]
        };
        let goals = if prefs.goals_enabled {
            self.list("goals")?
        } else {
            vec![]
        };
        let habits = if prefs.habits_enabled {
            self.habits(today)?
        } else {
            vec![]
        };
        let savings = if prefs.finance_enabled {
            self.list("savings")?
        } else {
            vec![]
        };
        let mut previous_surplus = None;
        let mut context = None;
        if prefs.finance_enabled && !savings.is_empty() {
            let transactions = self.list::<FinancialTransaction>("transactions")?;
            let mut history = Vec::new();
            for n in (1..=6).rev() {
                let month = today
                    .with_day(1)
                    .and_then(|d| d.checked_sub_months(chrono::Months::new(n)))
                    .ok_or("Invalid date")?;
                let mut income = None;
                let mut expenses = None;
                for t in transactions
                    .iter()
                    .filter(|t| t.occurred_on.with_day(1) == Some(month))
                {
                    let total = if t.is_income {
                        &mut income
                    } else {
                        &mut expenses
                    };
                    *total.get_or_insert(Decimal::ZERO) += t.amount;
                }
                let net = income.zip(expenses).map(|(i, e)| i - e);
                if n == 1 {
                    previous_surplus = net;
                }
                history.push((month, net));
            }
            context = accuracy::monthly(&history, today);
        }
        let health: BTreeMap<_, _> = if prefs.wellness_enabled {
            self.list::<HealthLog>("health")?
                .into_iter()
                .filter(|h| (0..14).contains(&(today - h.logged_on).num_days()))
                .map(|h| (h.logged_on, h))
                .collect()
        } else {
            BTreeMap::new()
        };
        let sleep: Vec<_> = health
            .values()
            .filter_map(|h| h.sleep_hours.map(|v| (h.id, v)))
            .collect();
        let avg_sleep_hours = (sleep.len() >= 5)
            .then(|| sleep.iter().map(|v| v.1).sum::<Decimal>() / Decimal::from(sleep.len()));
        let currency = self
            .rows
            .get("locale|default")
            .and_then(|v| v["currency"].as_str())
            .unwrap_or("INR");
        let mut out = generate_recommendations(&IntelligenceInput {
            today,
            currency,
            prefs: &prefs,
            overdue: &overdue,
            goals: &goals,
            habits: &habits,
            savings: &savings,
            previous_surplus,
            sleep_sample_count: sleep.len(),
            avg_sleep_hours,
        });
        if prefs.finance_enabled {
            cash::add_cash_evidence(&mut out, &self.book()?, currency);
        }
        self.planning_insights(&prefs, &goals, &mut out)?;
        for r in &mut out {
            // Preserve the original decision for retry-safe undo. A fresh action
            // must never be addressable through an older history entry.
            let base = r.key.clone();
            let mut version = 1;
            while self
                .rows
                .get(&format!("feedback|{}", r.key))
                .is_some_and(|v| v["undone"] == true)
            {
                version += 1;
                r.key = format!("{base}:v{version}");
            }
            if r.category == InsightCategory::Wellness {
                r.sources = sleep.iter().map(|v| v.0).collect();
                let pairs: Vec<_> = health
                    .values()
                    .filter_map(|b| {
                        let a = health.get(&b.logged_on.checked_sub_days(chrono::Days::new(7))?)?;
                        Some((
                            a.id,
                            b.id,
                            a.sleep_hours,
                            b.sleep_hours,
                            a.water_glasses,
                            b.water_glasses,
                            a.steps,
                            b.steps,
                        ))
                    })
                    .collect();
                add_weekday_evidence(r, &pairs);
            }
            if matches!(r.action, RecommendationAction::CashReview { .. })
                && !prefs.scheduling_enabled
            {
                r.suggested_action_label = "Open Finances".into();
                r.action = RecommendationAction::OpenModule {
                    href: "/Finances".into(),
                    label: "Open Finances".into(),
                };
            }
            if r.key.starts_with("fin:deadline:") {
                if let Some(id) = r.sources.first() {
                    if let Some(note) = self.pace_note(*id, currency)? {
                        r.supporting_data.push_str(&note);
                    }
                }
                if let Some(o) = &context {
                    r.supporting_data.push_str(&format!(" Estimated monthly net {} from six observed months. Three rolling months gave median MAE {}, last-month MAE {}. Limited evidence, not available cash.",format_money(o.central,currency),o.median.mae.round_dp(2),o.last.mae.round_dp(2)));
                }
            }
        }
        let weights = self.weights(&prefs, Utc::now())?;
        let score = |r: &Recommendation| weights.get(&r.category).copied().unwrap_or_default();
        out.sort_by_key(|r| std::cmp::Reverse((r.urgency, score(r))));
        for r in &mut out {
            let n = score(r);
            if n != 0 {
                r.assumptions.push_str(&format!(" Within this urgency level your last 90 days of feedback adjust category priority by {n:+} (maximum ±5). Recent decisions and completed linked tasks receive extra weight. Completion does not prove goal achievement."));
            }
        }
        Ok(out)
    }

    pub(super) fn insights(&mut self, m: &str, path: &str, b: Value) -> Result<Value> {
        match (m, path) {
            ("GET", "/api/preferences/custom-targets") => Ok(self
                .rows
                .get("prefs|custom")
                .cloned()
                .unwrap_or_else(|| json!([]))),
            ("PUT", "/api/preferences/custom-targets") => {
                let custom: Vec<(String, String, String)> = input(b)?;
                if custom.len() > 100 {
                    return Err("Too many targets".into());
                }
                self.put("prefs", "custom", custom)
            }
            ("GET", "/api/preferences") => Ok(self
                .rows
                .get("prefs|profile")
                .cloned()
                .unwrap_or(Value::Null)),
            ("PUT", "/api/preferences") => {
                let mut profile=self.rows.get("prefs|profile").cloned().unwrap_or_else(||json!({"user_id":self.owner,"display_name":"","year_word":"","primary_color":"#35654d","secondary_color":"#edf4ed","theme_mode":"system","scene_preference":"auto","reduced_motion":false,"timezone":self.zone().map_or_else(|_|"UTC".to_string(),|z|z.to_string()),"onboarding_completed":false,"notifications_enabled":false,"hidden_home":[]}));
                for (field, v) in b.as_object().ok_or("Invalid preferences")? {
                    if !v.is_null() && field != "user_id" && profile.get(field).is_some() {
                        profile[field] = v.clone();
                    }
                }
                let p: UserPreferences = input(profile)?;
                validation::validate_hex_color(&p.primary_color).map_err(|e| e.to_string())?;
                validation::validate_hex_color(&p.secondary_color).map_err(|e| e.to_string())?;
                self.put("prefs", "profile", p)
            }
            ("GET", "/api/preferences/targets") => Ok(self
                .rows
                .get("prefs|targets")
                .cloned()
                .unwrap_or_else(|| json!(PersonalTargets::default()))),
            ("PUT", "/api/preferences/targets") => {
                self.put("prefs", "targets", input::<PersonalTargets>(b)?)
            }
            ("GET", "/api/preferences/environment") => Ok(self
                .rows
                .get("environment|default")
                .cloned()
                .unwrap_or_else(|| json!(environment::EnvironmentPreferences::default()))),
            ("PUT", "/api/preferences/environment") => {
                let p: environment::EnvironmentPreferences = input(b)?;
                p.timezone
                    .parse::<chrono_tz::Tz>()
                    .map_err(|_| "Invalid timezone")?;
                self.put("environment", "default", p)
            }
            ("GET", "/api/intelligence/preferences") => Ok(self
                .rows
                .get("prefs|intelligence")
                .cloned()
                .unwrap_or_else(|| json!(IntelligencePreferences::default()))),
            ("PUT", "/api/intelligence/preferences") => {
                let prefs: IntelligencePreferences = input(b)?;
                let old = self.consent()?;
                if (old.finance_enabled && !prefs.finance_enabled)
                    || (old.habits_enabled && !prefs.habits_enabled)
                    || (old.scheduling_enabled && !prefs.scheduling_enabled)
                {
                    self.rows.retain(|k, _| !k.starts_with("feedback|linked:"));
                }
                self.rows
                    .retain(|k, v| !k.starts_with("feedback|") || feedback_allowed(&prefs, v));
                self.put("prefs", "intelligence", prefs)
            }
            ("GET", "/api/intelligence/recommendations") => {
                let mut items = self.recommendations()?;
                items.retain(|r| {
                    let Some(v) = self.rows.get(&format!("feedback|{}", r.key)) else {
                        return true;
                    };
                    match v["status"].as_str() {
                        Some("dismissed" | "accepted" | "modified") => false,
                        Some("snoozed") => !snoozed(v),
                        _ => true,
                    }
                });
                Ok(json!(items))
            }
            ("GET", "/api/intelligence/history") => {
                let mut history = self.list::<Value>("feedback")?;
                let prefs = self.consent()?;
                history.retain(|item| feedback_allowed(&prefs, item));
                for item in &mut history {
                    item["reversible"] = json!(self.can_reverse(item));
                }
                history.sort_by_key(|v| {
                    std::cmp::Reverse(v["generated_at"].as_str().unwrap_or_default().to_string())
                });
                Ok(json!({"history":history,"reviews":self.reviews()?}))
            }
            ("PUT", "/api/intelligence/feedback") => {
                let key = b["rec_key"].as_str().ok_or("Missing suggestion")?;
                let status = b["status"].as_str().ok_or("Missing decision")?;
                let old = self.rows.get(&format!("feedback|{key}"));
                let prefs = self.consent()?;
                if old.is_some_and(|v| !feedback_allowed(&prefs, v)) {
                    return Err("This suggestion is disabled".into());
                }
                if status == "undo" {
                    return self.reverse(key);
                }
                if let Some(item) = old.filter(|v| {
                    v["request"] == b && v["undone"] == false && v["operation"].is_string()
                }) {
                    return if self.action_snapshot(item)? == item["snapshot"] {
                        Ok(json!({}))
                    } else {
                        Err("Action changed".into())
                    };
                }
                if old.is_some_and(snoozed) {
                    return Err("Suggestion snoozed".into());
                }
                let rec = self
                    .recommendations()?
                    .into_iter()
                    .find(|r| r.key == key)
                    .ok_or("Suggestion no longer applies")?;
                if old.is_some_and(|v| {
                    matches!(
                        v["status"].as_str(),
                        Some("accepted" | "modified" | "dismissed")
                    )
                }) {
                    return Err("Already handled".into());
                }
                let mut result = json!({"id":key,"status":status,"day":self.today,"generated_at":Utc::now(),"payload":rec,"undone":false,"reversible":false});
                let source = rec.sources.first().copied();
                let choice = b["title"].as_str().unwrap_or_default().trim();
                match status {
                    "accepted" => {
                        let RecommendationAction::CreateTask { title, due_date } = rec.action
                        else {
                            return Err("Open the linked module to take this action".into());
                        };
                        let prefs = self
                            .rows
                            .get("prefs|intelligence")
                            .cloned()
                            .map(input::<IntelligencePreferences>)
                            .transpose()?
                            .unwrap_or_default();
                        if !prefs.scheduling_enabled {
                            return Err("Task access is disabled".into());
                        }
                        let name = b["title"].as_str().unwrap_or(&title);
                        let task = self.tasks(
                            "POST",
                            "/api/tasks",
                            json!({"title":name,"due_date":due_date}),
                        )?;
                        result["result_name"] = task["title"].clone();
                        result["operation"] = json!("task");
                        result["result_id"] = task["id"].clone();
                        self.link_task(source.ok_or("Missing goal")?, input(task["id"].clone())?)?;
                        if name != title {
                            result["status"] = json!("modified");
                        }
                    }
                    "milestone"
                        if rec.category == InsightCategory::Goal
                            && matches!(rec.action, RecommendationAction::CreateTask { .. }) =>
                    {
                        let goal = source.ok_or("Missing goal")?;
                        let title =
                            validation::validate_title(choice, 200).map_err(|e| e.to_string())?;
                        let item = self.life(
                            "POST",
                            &format!("/api/goals/{goal}/milestones"),
                            json!({"title":title}),
                        )?;
                        result["result_id"] = item["id"].clone();
                        result["result_name"] = item["title"].clone();
                    }
                    "deadline"
                        if rec.category == InsightCategory::Finance
                            && rec.key.starts_with("fin:deadline:") =>
                    {
                        let mut goal: SavingsGoal =
                            self.get("savings", source.ok_or("Missing savings goal")?)?;
                        let previous = goal.target_date.ok_or("Missing deadline")?;
                        let date = choice.parse::<NaiveDate>().map_err(|_| "Invalid date")?;
                        if date <= previous.max(self.today) || date.year() > 9999 {
                            return Err("Choose a later deadline".into());
                        }
                        result["previous_value"] = json!(previous);
                        result["result_name"] = json!(goal.title);
                        result["result_id"] = json!(goal.id);
                        goal.target_date = Some(date);
                        self.put("savings", goal.id, goal)?;
                    }
                    "routine" if rec.category == InsightCategory::Habit => {
                        let mut h: HabitItem =
                            self.get("habits", source.ok_or("Missing habit")?)?;
                        let days = choice.parse::<i16>().map_err(|_| "Invalid weekly target")?;
                        if !h.active || !(1..h.target_per_week).contains(&days) {
                            return Err("Choose a smaller positive target".into());
                        }
                        result["previous_value"] = json!(h.target_per_week.to_string());
                        result["result_name"] = json!(h.name);
                        result["result_id"] = json!(h.id);
                        h.target_per_week = days;
                        self.put("habits", h.id, h)?;
                    }
                    "event"
                        if prefs.scheduling_enabled
                            && matches!(rec.action, RecommendationAction::Schedule { .. }) =>
                    {
                        let RecommendationAction::Schedule { starts, minutes } = rec.action else {
                            unreachable!()
                        };
                        if !starts.iter().any(|s| s == choice) {
                            return Err(
                                "This time is no longer available. Refresh the plan.".into()
                            );
                        }
                        let start = chrono::NaiveDateTime::parse_from_str(choice, "%Y-%m-%dT%H:%M")
                            .map_err(|_| "Invalid time")?;
                        let task: TaskItem = self.get("tasks", source.ok_or("Missing task")?)?;
                        let item=self.life("POST","/api/calendar/events",json!({"title":task.title.chars().take(200).collect::<String>(),"event_date":start.date(),"start_time":start.time(),"end_time":(start+chrono::Duration::minutes(minutes.into())).time(),"all_day":false,"category":"focus"}))?;
                        self.put("event_task", input::<Uuid>(item["id"].clone())?, task.id)?;
                        result["result_id"] = item["id"].clone();
                        result["result_name"] = item["title"].clone();
                    }
                    "event"
                        if prefs.scheduling_enabled
                            && (rec.key.starts_with("sched:overdue:")
                                || matches!(
                                    rec.action,
                                    RecommendationAction::CashReview { .. }
                                )) =>
                    {
                        let date = choice.parse::<NaiveDate>().map_err(|_| "Invalid date")?;
                        if !(0..=365).contains(&(date - self.today).num_days()) {
                            return Err("Choose a date within one year".into());
                        }
                        let title = if rec.category == InsightCategory::Finance {
                            "Review financial plan"
                        } else {
                            "Review overdue tasks"
                        };
                        let item = self.life(
                            "POST",
                            "/api/calendar/events",
                            json!({"title":title,"event_date":date,"all_day":true}),
                        )?;
                        result["result_id"] = item["id"].clone();
                        result["result_name"] = item["title"].clone();
                    }
                    "viewed" | "snoozed" | "dismissed" => {}
                    _ => {
                        return Err(
                            "This change requires manual confirmation in the linked module".into(),
                        )
                    }
                }
                if result["result_id"].is_string() {
                    if status != "accepted" {
                        result["operation"] = json!(status);
                        result["status"] = json!("modified");
                    }
                    result["request"] = b.clone();
                    result["snapshot"] = self.action_snapshot(&result)?;
                }
                self.put("feedback", key, result)
            }
            ("GET", "/api/dashboard") => {
                let zone = self.zone()?;
                let tasks = self.list::<TaskItem>("tasks")?;
                let goals = self.list::<GoalItem>("goals")?;
                let habits = self.habits(self.today)?;
                let mut events = self.list::<CalendarEvent>("events")?;
                events.retain(|e| e.event_date >= self.today);
                events.sort_by_key(|e| (e.event_date, e.start_time));
                events.truncate(5);
                let mut income = Decimal::ZERO;
                let mut expenses = Decimal::ZERO;
                for t in self
                    .list::<FinancialTransaction>("transactions")?
                    .into_iter()
                    .filter(|t| {
                        t.occurred_on.with_day(1) == self.today.with_day(1)
                            && t.occurred_on <= self.today
                    })
                {
                    if t.is_income {
                        income += t.amount
                    } else {
                        expenses += t.amount
                    }
                }
                let health = self
                    .rows
                    .get(&format!("health|{}", self.today))
                    .cloned()
                    .map(input::<HealthLog>)
                    .transpose()?;
                let profile = self
                    .rows
                    .get("prefs|profile")
                    .cloned()
                    .map(input::<UserPreferences>)
                    .transpose()?;
                let locale = self.dispatch("GET", "/api/preferences/locale", Value::Null)?;
                let progress = goals
                    .iter()
                    .map(|g| g.progress as usize)
                    .sum::<usize>()
                    .checked_div(goals.len())
                    .unwrap_or_default();
                Ok(
                    json!({"hidden_home":profile.as_ref().map(|v|v.hidden_home.clone()).unwrap_or_default(),"onboarding_completed":profile.as_ref().is_some_and(|v|v.onboarding_completed),"open_tasks":tasks.iter().filter(|t|!t.completed).count(),"completed_tasks_today":tasks.iter().filter(|t|t.completed_at.is_some_and(|at|at.with_timezone(&zone).date_naive()==self.today)).count(),"active_habits":habits.len(),"habits_done_today":habits.iter().filter(|h|h.completed_today).count(),"upcoming_events":events,"overall_goal_progress":progress,"active_goals":goals.iter().filter(|g|g.progress<100).count(),"finance_summary":FinanceSummary{total_income:income,total_expenses:expenses,net_balance:income-expenses},"water_today":health.as_ref().map_or(0,|h|h.water_glasses),"steps_today":health.as_ref().map_or(0,|h|h.steps),"sleep_hours_today":health.and_then(|h|h.sleep_hours),"latest_journal_excerpt":null,"currency":locale["currency"],"planning_year":locale["planning_year"]}),
                )
            }
            _ => self.extras(m, path, b),
        }
    }
}
