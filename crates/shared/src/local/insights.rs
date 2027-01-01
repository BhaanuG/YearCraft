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

impl Repository {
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
        let sleep: Vec<_> = if prefs.wellness_enabled {
            self.list::<HealthLog>("health")?
                .into_iter()
                .filter(|h| (0..14).contains(&(today - h.logged_on).num_days()))
                .filter_map(|h| h.sleep_hours.map(|v| (h.id, v)))
                .collect()
        } else {
            vec![]
        };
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
        for r in &mut out {
            if r.category == InsightCategory::Wellness {
                r.sources = sleep.iter().map(|v| v.0).collect();
            }
            if r.category == InsightCategory::Finance {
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
                self.rows.retain(|k, v| {
                    !k.starts_with("feedback|")
                        || (input(v["payload"]["category"].clone())
                            .is_ok_and(|c| permitted(&prefs, c))
                            && (v["operation"] != "task" || prefs.scheduling_enabled))
                });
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
                        Some("snoozed") => v["day"] != json!(self.today),
                        _ => true,
                    }
                });
                Ok(json!(items))
            }
            ("GET", "/api/intelligence/history") => {
                let mut history = self.list::<Value>("feedback")?;
                history.sort_by_key(|v| {
                    std::cmp::Reverse(v["generated_at"].as_str().unwrap_or_default().to_string())
                });
                Ok(json!({"history":history,"reviews":self.reviews()?}))
            }
            ("PUT", "/api/intelligence/feedback") => {
                let key = b["rec_key"].as_str().ok_or("Missing suggestion")?;
                let status = b["status"].as_str().ok_or("Missing decision")?;
                let rec = self
                    .recommendations()?
                    .into_iter()
                    .find(|r| r.key == key)
                    .ok_or("Suggestion no longer applies")?;
                let old = self.rows.get(&format!("feedback|{key}"));
                if old.is_some_and(|v| {
                    matches!(
                        v["status"].as_str(),
                        Some("accepted" | "modified" | "dismissed")
                    )
                }) {
                    return Err("Already handled".into());
                }
                let mut result = json!({"id":key,"status":status,"day":self.today,"generated_at":Utc::now(),"payload":rec,"undone":false,"reversible":false});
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
                        if name != title {
                            result["status"] = json!("modified");
                        }
                    }
                    "viewed" | "snoozed" | "dismissed" => {}
                    _ => {
                        return Err(
                            "This change requires manual confirmation in the linked module".into(),
                        )
                    }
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
