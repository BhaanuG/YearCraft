//! A transaction is short-lived. The caller publishes only the encrypted write set on success.
use crate::*;
mod analysis;
mod effort;
mod extras;
mod insights;
mod learn;
mod life;
mod scheduling;
use chrono::Datelike;
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashSet};
type Result<T> = std::result::Result<T, String>;
pub type Records = BTreeMap<String, Value>;

pub struct Repository {
    pub owner: Uuid,
    pub today: NaiveDate,
    pub rows: Records,
}

fn input<T: DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|_| "Invalid local record or incompatible version".into())
}

impl Repository {
    fn list<T: DeserializeOwned>(&self, kind: &str) -> Result<Vec<T>> {
        let prefix = format!("{kind}|");
        self.rows
            .range(prefix.clone()..)
            .take_while(|(k, _)| k.starts_with(&prefix))
            .map(|(_, v)| input(v.clone()))
            .collect()
    }
    fn get<T: DeserializeOwned>(&self, kind: &str, id: impl std::fmt::Display) -> Result<T> {
        input(
            self.rows
                .get(&format!("{kind}|{id}"))
                .ok_or("Record missing. Refresh and try again.")?
                .clone(),
        )
    }
    fn put(
        &mut self,
        kind: &str,
        id: impl std::fmt::Display,
        item: impl Serialize,
    ) -> Result<Value> {
        let value = serde_json::to_value(item).map_err(|_| "Could not encode local record")?;
        self.rows.insert(format!("{kind}|{id}"), value.clone());
        Ok(value)
    }
    fn remove(&mut self, kind: &str, id: Uuid) -> Result<Value> {
        self.rows
            .remove(&format!("{kind}|{id}"))
            .ok_or("Record missing")?;
        Ok(Value::Null)
    }
    /// Validate a decrypted candidate before asking to replace the live snapshot.
    pub fn validate_archive(&self) -> Result<()> {
        if !self.rows.is_empty() && self.rows.get("schema|repository") != Some(&json!(1)) {
            return Err("Missing or incompatible repository schema".into());
        }
        let owner = json!(self.owner);
        for (address, v) in &self.rows {
            if ["user_id", "owner"]
                .iter()
                .any(|k| v.get(*k).is_some_and(|id| id != &owner))
            {
                return Err("Backup record belongs to another account".into());
            }
            let (collection, id) = address.split_once('|').ok_or("Invalid record address")?;
            if collection == "event_task" {
                self.get::<CalendarEvent>("events", id)?;
                self.get::<TaskItem>("tasks", input::<Uuid>(v.clone())?)?;
            }
            if matches!(
                collection,
                "tasks"
                    | "plans"
                    | "projects"
                    | "goals"
                    | "events"
                    | "habits"
                    | "transactions"
                    | "accounts"
                    | "savings"
                    | "topics"
            ) && v["id"].as_str() != Some(id)
            {
                return Err("Backup record identifier mismatch".into());
            }
        }
        self.check_tasks()?;
        self.book()?;
        for t in self.list::<study::Topic>("topics")? {
            self.get::<TaskItem>("tasks", t.id)?;
        }
        self.list::<study::Record>("learning")?;
        self.list::<ProjectEdit>("projects")?;
        self.list::<GoalItem>("goals")?;
        self.list::<GoalLinks>("links")?;
        self.list::<CalendarEvent>("events")?;
        self.list::<HealthLog>("health")?;
        self.list::<MealItem>("meals")?;
        self.list::<WorkoutItem>("workouts")?;
        self.list::<DailyMood>("mood")?;
        self.list::<HabitItem>("habits")?;
        self.list::<ToggleHabitRequest>("checkins")?;
        self.list::<FocusSession>("focus")?;
        self.list::<Book>("books")?;
        self.list::<VisionBoardItem>("vision")?;
        self.list::<Note>("notes")?;
        self.list::<Note>("history")?;
        self.list::<JournalEntry>("journal")?;
        self.list::<JournalEntry>("revisions")?;
        self.list::<analysis::Forecast>("predictions")?;
        self.list::<analysis::Pace>("pace")?;
        self.list::<effort::Estimate>("effort")?;
        self.list::<MonthlyReset>("reflections")?;
        if let Some(profile) = self.rows.get("prefs|profile") {
            input::<UserPreferences>(profile.clone())?;
        }
        self.zone()?;
        self.consent()?;
        Ok(())
    }
    fn check_tasks(&self) -> Result<()> {
        let tasks = self.list::<TaskItem>("tasks")?;
        let ids: HashSet<_> = tasks.iter().map(|t| t.id).collect();
        let mut edges = std::collections::HashMap::new();
        for t in tasks {
            let plan = self.get::<TaskPlan>("plans", t.id)?;
            if t.user_id != self.owner
                || plan.id != t.id
                || !(0..=2).contains(&t.priority)
                || plan
                    .estimate_minutes
                    .is_some_and(|v| !(1..=43200).contains(&v))
                || t.recurrence.as_ref().is_some_and(|r| {
                    t.due_date.is_none() || !matches!(r.as_str(), "daily" | "weekly" | "month_end")
                })
            {
                return Err("Check task owner, priority, recurrence and duration".into());
            }
            edges.insert(t.id, [t.parent_id, plan.prerequisite]);
        }
        for id in &ids {
            for side in 0..2 {
                let mut visited = HashSet::new();
                let mut cursor = Some(*id);
                while let Some(next) = cursor {
                    if !visited.insert(next) {
                        return Err("Circular task relationship".into());
                    }
                    cursor = edges.get(&next).ok_or("Linked task missing")?[side];
                }
            }
        }
        Ok(())
    }
    fn save_task(&mut self, t: TaskItem, mut p: TaskPlan) -> Result<Value> {
        if let Some(old) = self.rows.get(&format!("tasks|{}", t.id)) {
            if old["title"] != t.title
                || (old["completed"] == true && !t.completed)
                || self.get::<TaskPlan>("plans", t.id)?.estimate_minutes != p.estimate_minutes
            {
                self.rows.remove(&format!("effort|{}", t.id));
            }
        }
        p.id = t.id;
        p.priority = t.priority;
        p.due_date = t.due_date;
        self.put("plans", t.id, p)?;
        self.put("tasks", t.id, t)
    }
    fn unlink_task(&mut self, id: Uuid) -> Result<()> {
        self.rows
            .retain(|k, v| !k.starts_with("event_task|") || v != &json!(id));
        // Match the release schema's SET NULL links. Preserve session history
        // and calendar events, which have their own independent lifetimes.
        for mut t in self.list::<TaskItem>("tasks")? {
            let mut plan: TaskPlan = self.get("plans", t.id)?;
            if t.parent_id == Some(id) || plan.prerequisite == Some(id) {
                t.parent_id = t.parent_id.filter(|p| *p != id);
                plan.prerequisite = plan.prerequisite.filter(|p| *p != id);
                self.save_task(t, plan)?;
            }
        }
        for mut p in self.list::<ProjectEdit>("projects")? {
            if p.tasks.contains(&id) {
                p.tasks.retain(|t| *t != id);
                p.markers.retain(|t| *t != id);
                p.revision = p
                    .revision
                    .checked_add(1)
                    .ok_or("Invalid project revision")?;
                self.put("projects", p.id.ok_or("Missing project ID")?, p)?;
            }
        }
        for mut links in self.list::<GoalLinks>("links")? {
            if links.tasks.contains(&id) {
                links.tasks.retain(|t| *t != id);
                self.put("links", links.goal, links)?;
            }
        }
        for mut s in self.list::<FocusSession>("focus")? {
            if s.task_id == Some(id) {
                s.task_id = None;
                self.put("focus", s.id, s)?;
            }
        }
        self.rows.remove(&format!("topics|{id}"));
        self.rows.remove(&format!("effort|{id}"));
        if let Some(timer) = self.rows.get_mut("timer|active") {
            if timer["task_id"] == json!(id) {
                timer["task_id"] = Value::Null;
            }
        }
        self.rows.remove(&format!("closed|{id}"));
        Ok(())
    }
    fn tasks(&mut self, method: &str, path: &str, body: Value) -> Result<Value> {
        let result = match (method, path) {
            ("GET", "/api/tasks") => {
                let mut tasks = self.list::<TaskItem>("tasks")?;
                tasks.sort_by_key(|t| {
                    (
                        t.completed,
                        t.due_date.is_none(),
                        t.due_date,
                        std::cmp::Reverse(t.priority),
                        t.created_at,
                    )
                });
                return Ok(json!(tasks));
            }
            ("GET", "/api/planning") => {
                let templates = self
                    .list::<(Uuid, TaskItem, TaskPlan)>("templates")?
                    .into_iter()
                    .map(|(id, t, _)| (id, t.title))
                    .collect();
                return Ok(json!(PlanningData {
                    tasks: self
                        .list::<TaskItem>("tasks")?
                        .into_iter()
                        .filter(|t| !t.completed)
                        .map(|t| self.get("plans", t.id))
                        .collect::<Result<Vec<_>>>()?,
                    templates,
                    hours: self
                        .rows
                        .get("hours|default")
                        .cloned()
                        .map(input)
                        .transpose()?
                }));
            }
            ("POST", "/api/tasks") => {
                let req: CreateTaskRequest = input(body)?;
                let id = Uuid::new_v4();
                let priority = req.priority.unwrap_or(0);
                let task = TaskItem {
                    id,
                    user_id: self.owner,
                    title: validation::validate_title(&req.title, 240)
                        .map_err(|e| e.to_string())?,
                    notes: req.notes,
                    priority,
                    due_date: req.due_date,
                    completed: false,
                    completed_at: None,
                    sort_order: 0,
                    created_at: Utc::now(),
                    recurrence: req.recurrence,
                    category: String::new(),
                    tags: vec![],
                    parent_id: None,
                    focus_minutes: 0,
                };
                self.save_task(
                    task,
                    TaskPlan {
                        id,
                        estimate_minutes: None,
                        prerequisite: None,
                        priority,
                        due_date: req.due_date,
                    },
                )?
            }
            ("PUT", "/api/planning") => self.plan(input(body)?)?,
            ("PATCH" | "DELETE", _) => {
                let id = path
                    .strip_prefix("/api/tasks/")
                    .ok_or("Unknown task")?
                    .parse::<Uuid>()
                    .map_err(|_| "Invalid task ID")?;
                let mut t: TaskItem = self.get("tasks", id)?;
                let plan: TaskPlan = self.get("plans", id)?;
                if method == "DELETE" {
                    self.unlink_task(id)?;
                    self.remove("plans", id)?;
                    self.remove("tasks", id)?
                } else {
                    let req: UpdateTaskRequest = input(body)?;
                    if let Some(title) = req.title {
                        t.title =
                            validation::validate_title(&title, 240).map_err(|e| e.to_string())?;
                    }
                    if req.notes.is_some() {
                        t.notes = req.notes;
                    }
                    t.priority = req.priority.unwrap_or(t.priority);
                    t.due_date = req.due_date.or(t.due_date);
                    if let Some(done) = req.completed.filter(|v| *v != t.completed) {
                        if done {
                            if let Some(parent) = plan.prerequisite {
                                if !self.get::<TaskItem>("tasks", parent)?.completed {
                                    return Err("Finish the prerequisite first".into());
                                }
                            }
                            if let (Some(rule), Some(date)) = (&t.recurrence, t.due_date) {
                                if !self.rows.contains_key(&format!("repeats|{id}")) {
                                    let next = match rule.as_str() {
                                        "daily" => date.succ_opt(),
                                        "weekly" => date.checked_add_days(chrono::Days::new(7)),
                                        "month_end" => date
                                            .with_day(1)
                                            .and_then(|d| {
                                                d.checked_add_months(chrono::Months::new(2))
                                            })
                                            .and_then(|d| d.pred_opt()),
                                        _ => None,
                                    }
                                    .ok_or("Invalid recurrence")?;
                                    let mut child = t.clone();
                                    child.id = Uuid::new_v4();
                                    child.created_at = Utc::now();
                                    child.focus_minutes = 0;
                                    child.due_date = Some(next);
                                    self.put("repeats", id, child.id)?;
                                    self.save_task(child, plan.clone())?;
                                }
                            }
                        }
                        t.completed = done;
                        t.completed_at = done.then(Utc::now);
                    }
                    self.save_task(t, plan)?
                }
            }
            _ => return Err("Unsupported task operation".into()),
        };
        self.check_tasks()?;
        Ok(result)
    }
    fn plan(&mut self, change: PlanningChange) -> Result<Value> {
        use PlanningChange::*;
        match change {
            Hours(h)
                if h.starts != h.ends
                    && (1..=60).contains(&h.pause)
                    && (1..=7).contains(&h.weekdays.len())
                    && h.weekdays.bytes().all(|d| (b'1'..=b'7').contains(&d)) =>
            {
                self.put("hours", "default", h)?;
            }
            Disable => {
                self.rows.remove("hours|default");
            }
            Task(p) => {
                let mut t: TaskItem = self.get("tasks", p.id)?;
                if t.completed {
                    return Err("Reopen this task before editing its plan".into());
                }
                t.priority = p.priority;
                t.due_date = p.due_date;
                self.save_task(t, p)?;
            }
            SaveTemplate(id) => {
                let source = self.get::<TaskItem>("tasks", id)?;
                if self
                    .list::<(Uuid, TaskItem, TaskPlan)>("templates")?
                    .iter()
                    .any(|(_, task, _)| task.title == source.title)
                {
                    return Err("A template with this title already exists".into());
                }
                let key = Uuid::new_v4();
                self.put(
                    "templates",
                    key,
                    (key, source, self.get::<TaskPlan>("plans", id)?),
                )?;
            }
            DeleteTemplate(id) => {
                self.remove("templates", id)?;
            }
            UseTemplate(id) => {
                let (_, mut t, mut p): (Uuid, TaskItem, TaskPlan) = self.get("templates", id)?;
                t.id = Uuid::new_v4();
                t.created_at = Utc::now();
                t.completed = false;
                t.completed_at = None;
                t.parent_id = None;
                t.focus_minutes = 0;
                t.due_date = None;
                t.recurrence = None;
                p.prerequisite = None;
                self.save_task(t, p)?;
            }
            Organize { ids, edit } if (1..=100).contains(&ids.len()) => {
                if ids.iter().collect::<HashSet<_>>().len() != ids.len() {
                    return Err("Select each task only once".into());
                }
                let edit = match edit {
                    TaskEdit::Tags(tags) => {
                        if tags.len() > 12
                            || tags
                                .iter()
                                .any(|v| v.trim().is_empty() || v.chars().count() > 32)
                        {
                            return Err("Use up to 12 tags of 1–32 characters each".into());
                        }
                        let mut tags = tags
                            .iter()
                            .map(|v| v.trim().to_lowercase())
                            .collect::<Vec<_>>();
                        tags.sort();
                        tags.dedup();
                        TaskEdit::Tags(tags)
                    }
                    other => other,
                };
                for id in ids {
                    let mut t: TaskItem = self.get("tasks", id)?;
                    match &edit {
                        TaskEdit::Parent(parent) => t.parent_id = *parent,
                        TaskEdit::Tags(tags) => t.tags.clone_from(tags),
                        TaskEdit::Category(c) if c.chars().count() <= 60 => {
                            t.category = c.trim().into()
                        }
                        TaskEdit::Priority(n) => t.priority = *n,
                        TaskEdit::StopRepeating if t.completed => {
                            return Err("Select open occurrences only".into())
                        }
                        TaskEdit::StopRepeating => t.recurrence = None,
                        _ => return Err("Use a category of at most 60 characters".into()),
                    }
                    self.save_task(t, self.get("plans", id)?)?;
                }
            }
            _ => return Err("Invalid availability or task selection".into()),
        }
        Ok(json!({}))
    }
    fn month_budgets(&self) -> Result<Vec<cash::Budget>> {
        let mut current = Vec::new();
        for b in self.list::<cash::Budget>("budgets")? {
            // Legacy entries have no month. Preserve them until individually edited.
            if let Some(value) = self.rows.get(&format!("budget_month|{}", b.id)) {
                let month: NaiveDate = input(value.clone())?;
                if month.day() != 1 {
                    return Err("Invalid budget month".into());
                }
                if Some(month) != self.today.with_day(1) {
                    continue;
                }
            }
            current.push(b);
        }
        Ok(current)
    }
    fn book(&self) -> Result<cash::CashBook> {
        let accounts = self.list::<cash::Account>("accounts")?;
        let debts = self.list::<cash::Debt>("debts")?;
        let mut recent = self.list::<cash::Movement>("movements")?;
        recent.sort_by_key(|m| std::cmp::Reverse(m.date));
        let goals = self.list::<SavingsGoal>("savings")?;
        let contributions = self.list::<(Uuid, Decimal)>("contributed")?;
        let tracked_net = accounts.iter().map(|a| a.balance).sum::<Decimal>()
            - debts.iter().map(|d| d.outstanding).sum::<Decimal>()
            + goals
                .iter()
                .map(|g| {
                    g.current_amount.min(
                        contributions
                            .iter()
                            .filter(|c| c.0 == g.id)
                            .map(|c| c.1)
                            .sum(),
                    )
                })
                .sum::<Decimal>();
        let mut budgets = self.month_budgets()?;
        let transactions = self.list::<FinancialTransaction>("transactions")?;
        for b in &mut budgets {
            b.spent = transactions
                .iter()
                .filter(|t| {
                    !t.is_income
                        && t.category.eq_ignore_ascii_case(&b.category)
                        && t.occurred_on.with_day(1) == self.today.with_day(1)
                        && t.occurred_on <= self.today
                })
                .map(|t| t.amount)
                .sum();
        }
        Ok(cash::CashBook {
            accounts,
            debts,
            recent,
            goals,
            tracked_net,
            today: self.today,
            rules: self.list("rules")?,
            budgets,
        })
    }
    fn cash(&mut self, command: Value) -> Result<Value> {
        use cash::CashChange::*;
        let valid = |x: Decimal| {
            x >= Decimal::ZERO && x < Decimal::from(1_000_000_000_000i64) && x.round_dp(2) == x
        };
        let positive = |x| valid(x) && x > Decimal::ZERO;
        let label = |s: &str| validation::validate_title(s, 80).map_err(|e| e.to_string());
        let change: cash::CashChange = input(command.clone())?;
        let id = Uuid::new_v4();
        if let Move { id, .. } | Contribution { id, .. } | Goal { id, .. } = &change {
            if let Some(old) = self.rows.get(&format!("receipts|{id}")) {
                return if old == &command {
                    Ok(json!({}))
                } else {
                    Err("Duplicate operation ID with changed details".into())
                };
            }
            self.put("receipts", id, command)?;
        }
        match change {
            Account {
                name,
                balance,
                reserve,
            } if valid(balance.abs()) && valid(reserve) => {
                let name = label(&name)?;
                let id = self
                    .list::<cash::Account>("accounts")?
                    .iter()
                    .find(|a| a.name == name)
                    .map_or(id, |a| a.id);
                self.put(
                    "accounts",
                    id,
                    cash::Account {
                        id,
                        name,
                        balance,
                        reserve,
                    },
                )?;
            }
            Debt { name, outstanding } if valid(outstanding) => {
                let name = label(&name)?;
                let id = self
                    .list::<cash::Debt>("debts")?
                    .iter()
                    .find(|d| d.name == name)
                    .map_or(id, |d| d.id);
                self.put(
                    "debts",
                    id,
                    cash::Debt {
                        id,
                        name,
                        outstanding,
                    },
                )?;
            }
            Rule {
                name,
                amount,
                due,
                monthly,
                kind,
            } if positive(amount)
                && (1..=9999).contains(&due.year())
                && matches!(
                    kind.as_str(),
                    "expense" | "income" | "bill" | "subscription"
                ) =>
            {
                let name = label(&name)?;
                let id = self
                    .list::<cash::Rule>("rules")?
                    .iter()
                    .find(|r| r.name == name && r.kind == kind)
                    .map_or(id, |r| r.id);
                self.put(
                    "rules",
                    id,
                    cash::Rule {
                        id,
                        name,
                        amount,
                        due,
                        monthly,
                        kind,
                    },
                )?;
            }
            RemoveRule(id) => {
                self.remove("rules", id)?;
            }
            Budget { category, limit } if valid(limit) => {
                let category = label(&category)?;
                let id = self
                    .month_budgets()?
                    .iter()
                    .find(|b| b.category.eq_ignore_ascii_case(&category))
                    .map_or(id, |b| b.id);
                self.put("budget_month", id, self.today.with_day(1))?;
                self.put(
                    "budgets",
                    id,
                    cash::Budget {
                        id,
                        category,
                        limit_amount: limit,
                        spent: Decimal::ZERO,
                    },
                )?;
            }
            Move {
                id,
                source,
                destination,
                debt,
                amount,
            } if positive(amount) => {
                let a = self.debit(source, amount)?;
                let target = match (destination, debt) {
                    (Some(to), None) if to != source => {
                        let mut b: cash::Account = self.get("accounts", to)?;
                        b.balance += amount;
                        if !valid(b.balance) {
                            return Err("Balance limit exceeded".into());
                        }
                        self.put("accounts", to, &b)?;
                        b.name
                    }
                    (None, Some(to)) => {
                        let mut b: cash::Debt = self.get("debts", to)?;
                        if amount > b.outstanding {
                            return Err("Payment exceeds debt".into());
                        }
                        b.outstanding -= amount;
                        self.put("debts", to, &b)?;
                        b.name
                    }
                    _ => return Err("Choose a different destination".into()),
                };
                self.put(
                    "movements",
                    id,
                    cash::Movement {
                        source: a.name,
                        target,
                        amount,
                        date: self.today,
                        repayment: debt.is_some(),
                    },
                )?;
            }
            Contribution {
                id,
                account,
                goal,
                amount,
            } if positive(amount) => {
                self.debit(account, amount)?;
                let mut g: SavingsGoal = self.get("savings", goal)?;
                g.current_amount += amount;
                if g.current_amount > g.target_amount {
                    return Err("Contribution exceeds remaining target".into());
                }
                self.put("savings", goal, g)?;
                self.put("contributed", id, (goal, amount))?;
                self.put("contribution_day", id, self.today)?;
            }
            Goal {
                id,
                title,
                target,
                due,
            } if positive(target) && due >= self.today && due.year() <= 9999 => {
                if self.rows.contains_key(&format!("savings|{id}")) {
                    return Err("Savings goal already exists".into());
                }
                self.put(
                    "savings",
                    id,
                    SavingsGoal {
                        id,
                        user_id: self.owner,
                        title: label(&title)?,
                        target_amount: target,
                        current_amount: Decimal::ZERO,
                        target_date: Some(due),
                    },
                )?;
            }
            _ => return Err("Invalid amount or commitment".into()),
        }
        Ok(json!({}))
    }
    fn debit(&mut self, id: Uuid, amount: Decimal) -> Result<cash::Account> {
        let mut account: cash::Account = self.get("accounts", id)?;
        if account.balance - account.reserve < amount {
            return Err("Insufficient unreserved funds".into());
        }
        account.balance -= amount;
        self.put("accounts", id, &account)?;
        Ok(account)
    }
    fn transaction(&mut self, req: CreateTransactionRequest) -> Result<Value> {
        let amount = req.amount;
        if amount <= Decimal::ZERO
            || amount >= Decimal::from(1_000_000_000_000i64)
            || amount.round_dp(2) != amount
            || req
                .description
                .as_ref()
                .is_some_and(|s| s.chars().count() > 1000)
        {
            return Err("Invalid transaction".into());
        }
        let id = Uuid::new_v4();
        self.put(
            "transactions",
            id,
            FinancialTransaction {
                id,
                user_id: self.owner,
                amount,
                category: validation::validate_title(&req.category, 80)
                    .map_err(|e| e.to_string())?,
                is_income: req.is_income,
                description: req.description,
                occurred_on: req.occurred_on,
            },
        )
    }
    fn dispatch(&mut self, method: &str, path: &str, body: Value) -> Result<Value> {
        let currency = self
            .rows
            .get("locale|default")
            .and_then(|v| v["currency"].as_str())
            .unwrap_or("INR")
            .to_owned();
        match (method, path) {
            (_, "/api/planning" | "/api/tasks") => self.tasks(method, path, body),
            _ if path.starts_with("/api/tasks/") => self.tasks(method, path, body),
            ("GET", "/api/preferences/locale") => {
                Ok(self.rows.get("locale|default").cloned().unwrap_or_else(
                    || json!({"currency":currency,"planning_year":self.today.year()}),
                ))
            }
            ("PUT", "/api/preferences/locale") => {
                let code = body["currency"].as_str().ok_or("Missing currency")?;
                if !CURRENCIES.iter().any(|c| c.0 == code)
                    || !body["planning_year"]
                        .as_i64()
                        .is_some_and(|n| (1900..=9999).contains(&n))
                {
                    return Err("Invalid currency or year".into());
                }
                if currency != code
                    && self.rows.keys().any(|k| {
                        matches!(
                            k.split('|').next(),
                            Some(
                                "transactions"
                                    | "accounts"
                                    | "rules"
                                    | "budgets"
                                    | "savings"
                                    | "debts"
                            )
                        )
                    })
                {
                    return Err(
                        "Existing amounts cannot be reinterpreted in another currency".into(),
                    );
                }
                self.put("locale", "default", body)
            }
            ("GET", "/api/cash") => Ok(json!(self.book()?)),
            ("PUT", "/api/cash") => self.cash(body),
            ("GET", "/api/finances/transactions") => {
                let mut rows = self.list::<FinancialTransaction>("transactions")?;
                rows.sort_by_key(|t| std::cmp::Reverse(t.occurred_on));
                Ok(json!(rows))
            }
            ("POST", "/api/finances/transactions") => self.transaction(input(body)?),
            ("DELETE", _) if path.starts_with("/api/finances/transactions/") => self.remove(
                "transactions",
                path.rsplit('/')
                    .next()
                    .unwrap_or_default()
                    .parse()
                    .map_err(|_| "Invalid ID")?,
            ),
            ("GET", "/api/finances/savings-goals") => {
                Ok(json!(self.list::<SavingsGoal>("savings")?))
            }
            ("PUT", "/api/finances/savings-goals") => {
                let target_amount: Decimal = input(body["target_amount"].clone())?;
                let current_amount: Decimal = input(body["current_amount"].clone())?;
                if target_amount <= Decimal::ZERO
                    || current_amount < Decimal::ZERO
                    || [target_amount, current_amount]
                        .iter()
                        .any(|v| v.round_dp(2) != *v || *v >= Decimal::from(1_000_000_000_000i64))
                {
                    return Err("Invalid savings amounts".into());
                }
                let old = self.list::<SavingsGoal>("savings")?.into_iter().next();
                let id = old.as_ref().map_or_else(Uuid::new_v4, |g| g.id);
                let title = validation::validate_title(
                    body["title"]
                        .as_str()
                        .or_else(|| old.as_ref().map(|g| g.title.as_str()))
                        .unwrap_or("Savings"),
                    120,
                )
                .map_err(|e| e.to_string())?;
                let target_date = if body["clear_deadline"] == true {
                    None
                } else {
                    input::<Option<NaiveDate>>(body["target_date"].clone())?
                        .or_else(|| old.and_then(|g| g.target_date))
                };
                self.put(
                    "savings",
                    id,
                    SavingsGoal {
                        id,
                        user_id: self.owner,
                        title,
                        target_amount,
                        current_amount,
                        target_date,
                    },
                )
            }
            ("POST", "/api/finances/import") => {
                let req: ImportRequest = input(body)?;
                let mut rows = ledger::parse(&req.csv, &currency)?;
                let existing = self.list::<FinancialTransaction>("transactions")?;
                for r in &mut rows {
                    r.duplicate |= existing.iter().any(|t| {
                        t.amount == r.amount
                            && t.occurred_on == r.date
                            && t.is_income == r.income
                            && t.category.to_lowercase() == r.category.to_lowercase()
                            && t.description.as_deref().unwrap_or_default() == r.description
                    });
                }
                if let Some(approved) = req.approved {
                    if approved != rows {
                        return Err("The preview changed. Review the CSV again.".into());
                    }
                    for r in rows.iter().filter(|r| !r.duplicate) {
                        self.transaction(CreateTransactionRequest {
                            amount: r.amount,
                            category: r.category.clone(),
                            is_income: r.income,
                            description: Some(r.description.clone()),
                            occurred_on: r.date,
                        })?;
                    }
                }
                Ok(json!(rows))
            }
            ("GET", "/api/finances/export.csv") => {
                let mut csv = String::from("date,type,category,amount,currency,description\r\n");
                for t in self.list::<FinancialTransaction>("transactions")? {
                    csv.push_str(&format!(
                        "{},{},{},{},{},{}\r\n",
                        t.occurred_on,
                        if t.is_income { "income" } else { "expense" },
                        sanitize_csv_cell(&t.category),
                        t.amount,
                        currency,
                        sanitize_csv_cell(t.description.as_deref().unwrap_or_default())
                    ));
                }
                Ok(Value::String(csv))
            }
            _ => self.life(method, path, body),
        }
    }
    pub fn apply(&mut self, method: &str, path: &str, body: Value) -> Result<Value> {
        let before = self.rows.clone();
        if self
            .rows
            .get("schema|repository")
            .is_some_and(|v| v != &json!(1))
        {
            return Err("Unsupported vault schema. Update YearCraft before editing.".into());
        }
        let result = self.dispatch(method, path, body).and_then(|output| {
            if method != "GET" && (before != self.rows || path == "/api/local/checkpoint") {
                self.maintain(path)?;
                self.put("schema", "repository", 1)?;
            }
            Ok(output)
        });
        if result.is_err() {
            self.rows = before;
        }
        result
    }
}
