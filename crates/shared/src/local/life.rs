use super::*;
fn title(s: &str) -> Result<String> {
    validation::validate_title(s, 240).map_err(|e| e.to_string())
}
fn id(s: &str) -> Result<Uuid> {
    s.parse().map_err(|_| "Invalid record ID".into())
}
impl Repository {
    pub(super) fn life(&mut self, m: &str, url: &str, b: Value) -> Result<Value> {
        let (path, q) = url.split_once('?').unwrap_or((url, ""));
        let date = || {
            q.strip_prefix("date=")
                .unwrap_or("")
                .parse::<NaiveDate>()
                .map_err(|_| "Invalid date".to_string())
        };
        let parts: Vec<_> = path.trim_start_matches("/api/").split('/').collect();
        let user_id = self.owner;
        let key = Uuid::new_v4();
        match (m, parts.as_slice()) {
            ("GET", ["local", "companion"]) => Ok(self
                .rows
                .get("companion|settings")
                .cloned()
                .unwrap_or_else(|| json!({}))),
            ("PUT", ["local", "companion"]) => {
                let (before, after): (BTreeMap<String, String>, BTreeMap<String, String>) =
                    input(b)?;
                if after.keys().any(|k| !k.starts_with("yc_wellness_")) || after.len() > 64 {
                    return Err("Invalid companion settings".into());
                }
                if self
                    .rows
                    .get("companion|settings")
                    .cloned()
                    .unwrap_or_else(|| json!({}))
                    != json!(before)
                {
                    return Err("Companion changed in another tab. Reload first.".into());
                }
                self.put("companion", "settings", after)?;
                Ok(Value::Null)
            }
            ("POST", ["wellness", "events"]) => self.put(
                "wellness",
                key,
                json!({"logged_on":self.today,"kind":b["kind"],"action":b["action"]}),
            ),
            ("POST", ["wellness", "erase"]) => {
                let start: NaiveDate = input(b["start"].clone())?;
                let end: NaiveDate = input(b["end"].clone())?;
                if b["owner"] != json!(user_id) || b["confirmed"] != true || start > end {
                    return Err("Confirm the account and date range".into());
                }
                let kind = match b["category"].as_str() {
                    Some("Sleep" | "Daily health") => "health",
                    Some("Meals") => "meals",
                    Some("Workouts") => "workouts",
                    Some("Mood") => "mood",
                    Some("Reminder history") => "wellness",
                    _ => return Err("Unknown category".into()),
                };
                let mut count = 0;
                let prefix = format!("{kind}|");
                self.rows.retain(|k, row| {
                    if k.starts_with("feedback|") && row["payload"]["category"] == "wellness" {
                        return false;
                    }
                    if !k.starts_with(&prefix)
                        || !row["logged_on"]
                            .as_str()
                            .and_then(|d| d.parse::<NaiveDate>().ok())
                            .is_some_and(|d| (start..=end).contains(&d))
                    {
                        return true;
                    }
                    if b["category"] == "Sleep" {
                        if !row["sleep_hours"].is_null() || !row["sleep_quality"].is_null() {
                            count += 1;
                        }
                        row["sleep_hours"] = Value::Null;
                        row["sleep_quality"] = Value::Null;
                        return true;
                    }
                    count += 1;
                    false
                });
                Ok(json!(count))
            }
            ("GET", ["local", "timer"]) => Ok(self
                .rows
                .get("timer|active")
                .cloned()
                .unwrap_or(Value::Null)),
            ("PUT", ["local", "timer"]) => {
                let (previous, b): (Value, Value) = input(b)?;
                if self.rows.get("timer|active").unwrap_or(&Value::Null) != &previous {
                    return Err("Timer changed. Reopen Focus before editing.".into());
                }
                if b.is_null() {
                    self.rows.remove("timer|active");
                    return Ok(Value::Null);
                }
                let session: Uuid = input(b["id"].clone())?;
                if b["owner"] != json!(user_id)
                    || self.rows.contains_key(&format!("focus|{session}"))
                    || self
                        .rows
                        .get("timer|active")
                        .is_some_and(|t| t["id"] != b["id"])
                {
                    return Err("Different timer already active".into());
                }
                if let Some(t) = input::<Option<Uuid>>(b["task_id"].clone())? {
                    self.get::<TaskItem>("tasks", t)?;
                }
                self.put("timer", "active", b)
            }
            ("GET", ["calendar", "export.ics"]) => Ok(Value::String(ical::export(
                self.list("events")?,
                Utc::now().naive_utc(),
            ))),
            ("POST", ["calendar", "import"]) => {
                let events = calendar_import::parse_in(
                    b["file"].as_str().ok_or("Missing file")?,
                    b["zone"].as_str().ok_or("Missing timezone")?,
                )?;
                let mut count = 0;
                let mut seen = self
                    .list::<String>("imports")?
                    .into_iter()
                    .collect::<HashSet<_>>();
                for e in events {
                    // Our own exports use the local event ID, even for imported events.
                    if e.uid
                        .strip_suffix("@yearcraft")
                        .is_some_and(|id| self.rows.contains_key(&format!("events|{id}")))
                        || !seen.insert(e.uid.clone())
                    {
                        continue;
                    }
                    let uid = Uuid::new_v4();
                    self.put("imports", uid, e.uid)?;
                    self.put(
                        "events",
                        uid,
                        CalendarEvent {
                            id: uid,
                            user_id,
                            title: e.title,
                            description: e.description,
                            category: e.category,
                            event_date: e.date,
                            start_time: e.times.map(|t| t.0),
                            end_time: e.times.and_then(|t| t.1),
                            all_day: e.times.is_none(),
                            color: "#35654d".into(),
                        },
                    )?;
                    count += 1;
                }
                Ok(json!(count))
            }
            ("GET", ["journal"]) => Ok(self
                .rows
                .get(&format!("journal|{}", date()?))
                .cloned()
                .unwrap_or(Value::Null)),
            ("GET", ["journal", "history"]) => {
                let day = date()?;
                let mut rows = self.list::<JournalEntry>("revisions")?;
                rows.retain(|e| e.entry_date == day);
                rows.sort_by_key(|e| std::cmp::Reverse(e.updated_at));
                Ok(json!(rows))
            }
            ("PUT", ["journal"]) => {
                let r: UpsertJournalRequest = input(b)?;
                let day = r.entry_date;
                let old = self
                    .rows
                    .get(&format!("journal|{day}"))
                    .cloned()
                    .map(input::<JournalEntry>)
                    .transpose()?;
                if r.previous != old.as_ref().map(|v| v.updated_at) {
                    return Err("Journal changed. Reload before saving.".into());
                }
                if r.content.len() > 100000 || r.title.chars().count() > 240 {
                    return Err("Journal entry too long".into());
                }
                let now = Utc::now();
                if let Some(ref entry) = old {
                    if entry.updated_at >= now {
                        return Err("Check the device clock before saving".into());
                    }
                    self.put("revisions", key, entry)?;
                }
                self.put(
                    "journal",
                    day,
                    JournalEntry {
                        id: old.map_or(key, |v| v.id),
                        user_id,
                        entry_date: day,
                        title: r.title,
                        content: r.content,
                        updated_at: now,
                    },
                )
            }
            ("GET", ["mood"]) => {
                let year = q
                    .strip_prefix("year=")
                    .ok_or("Missing year")?
                    .parse::<i32>()
                    .map_err(|_| "Invalid year")?;
                Ok(json!(self
                    .list::<DailyMood>("mood")?
                    .into_iter()
                    .filter(|m| m.logged_on.year() == year)
                    .collect::<Vec<_>>()))
            }
            ("PUT", ["mood"]) => {
                let r: UpsertMoodRequest = input(b)?;
                let d = r.logged_on;
                let old = self
                    .rows
                    .get(&format!("mood|{d}"))
                    .cloned()
                    .map(input::<DailyMood>)
                    .transpose()?;
                self.put(
                    "mood",
                    d,
                    DailyMood {
                        id: old.as_ref().map_or(key, |m| m.id),
                        user_id,
                        logged_on: d,
                        mood: r.mood,
                        note: r.note.or_else(|| old.and_then(|v| v.note)),
                    },
                )
            }
            ("GET", ["health-logs"]) => Ok(self
                .rows
                .get(&format!("health|{}", date()?))
                .cloned()
                .unwrap_or(Value::Null)),
            ("PUT", ["health-logs"] | ["health-logs", "water"]) => {
                let r: UpsertHealthLogRequest = if parts.len() == 2 {
                    let day: NaiveDate = input(b["logged_on"].clone())?;
                    let mut row = self
                        .rows
                        .get(&format!("health|{day}"))
                        .cloned()
                        .unwrap_or_else(|| json!({"logged_on":day,"steps":0}));
                    row["water_glasses"] = b["water_glasses"].clone();
                    input(row)?
                } else {
                    input(b)?
                };
                if !(0..=30).contains(&r.water_glasses)
                    || r.steps < 0
                    || r.sleep_hours
                        .is_some_and(|v| v < Decimal::ZERO || v > Decimal::from(24))
                    || r.sleep_quality.is_some_and(|v| !(1..=5).contains(&v))
                {
                    return Err("Check daily measurements".into());
                }
                let day = r.logged_on;
                let mut row = json!(r);
                row["id"] = self
                    .rows
                    .get(&format!("health|{day}"))
                    .map_or(json!(key), |v| v["id"].clone());
                row["user_id"] = json!(user_id);
                self.put("health", day, input::<HealthLog>(row)?)
            }
            ("GET", ["workouts"]) => Ok(json!(self.list::<WorkoutItem>("workouts")?)),
            ("POST", ["workouts"]) => {
                let r: CreateWorkoutRequest = input(b)?;
                if !WORKOUT_TYPES.contains(&r.workout_type.as_str())
                    || !(1..=1440).contains(&r.duration_minutes)
                    || r.calories.is_some_and(|v| v < 0)
                {
                    return Err("Check workout details".into());
                }
                let mut row = json!(r);
                row["id"] = json!(key);
                row["user_id"] = json!(user_id);
                self.put("workouts", key, input::<WorkoutItem>(row)?)
            }
            ("DELETE", ["workouts", rid]) => self.remove("workouts", id(rid)?),
            ("GET", ["calendar", "events"]) => {
                let mut events = self.list::<CalendarEvent>("events")?;
                events.sort_by_key(|e| (e.event_date, e.start_time));
                Ok(json!(events))
            }
            ("POST", ["calendar", "events"]) => {
                let r: CreateCalendarEventRequest = input(b)?;
                let n = r.weeks.unwrap_or(1);
                let cat = r.category.unwrap_or_else(|| "general".into());
                let reminder = cat == "reminder";
                if !(1..=52).contains(&n)
                    || cat.trim().is_empty()
                    || cat.len() > 80
                    || (reminder && (n != 1 || r.end_time.is_some()))
                    || (!reminder && r.start_time.is_some() != r.end_time.is_some())
                    || r.start_time.is_some() && r.start_time == r.end_time
                    || r.all_day.is_some_and(|v| v != r.start_time.is_none())
                {
                    return Err("Invalid event times or repetition".into());
                }
                let first = CalendarEvent {
                    id: key,
                    user_id,
                    title: title(&r.title)?,
                    description: r.description,
                    event_date: r.event_date,
                    start_time: r.start_time,
                    end_time: r.end_time,
                    all_day: r.start_time.is_none(),
                    category: cat,
                    color: validation::validate_hex_color(r.color.as_deref().unwrap_or("#35654d"))
                        .map_err(|e| e.to_string())?,
                };
                for i in 1..n {
                    let d = r
                        .event_date
                        .checked_add_days(chrono::Days::new(i as u64 * 7))
                        .ok_or("Invalid date")?;
                    let uid = Uuid::new_v4();
                    self.put(
                        "events",
                        uid,
                        CalendarEvent {
                            id: uid,
                            event_date: d,
                            ..first.clone()
                        },
                    )?;
                }
                self.put("events", key, first)
            }
            ("PATCH", ["calendar", "events", eid]) => {
                let mut e: CalendarEvent = self.get("events", id(eid)?)?;
                let (before, after): (NaiveDate, NaiveDate) = input(b)?;
                if e.event_date != before {
                    return Err("Event has moved. Refresh first.".into());
                }
                e.event_date = after;
                self.put("events", e.id, e)?;
                Ok(json!(true))
            }
            ("DELETE", ["calendar", "events", eid]) => {
                let event = id(eid)?;
                let key = json!(event);
                self.rows
                    .retain(|k, v| !k.starts_with("reminders|") || *v != key);
                self.rows.remove(&format!("event_task|{event}"));
                self.remove("events", event)
            }
            ("GET", ["goals"]) => Ok(json!(self.list::<GoalItem>("goals")?)),
            ("POST", ["goals"]) => {
                let r: CreateGoalRequest = input(b)?;
                let primary = r.is_primary.unwrap_or(false);
                if primary {
                    for mut goal in self
                        .list::<GoalItem>("goals")?
                        .into_iter()
                        .filter(|g| g.is_primary)
                    {
                        goal.is_primary = false;
                        self.put("goals", goal.id, goal)?;
                    }
                }
                self.put(
                    "goals",
                    key,
                    GoalItem {
                        id: key,
                        user_id,
                        title: title(&r.title)?,
                        description: r.description,
                        category: r.category.unwrap_or_else(|| "Personal".into()),
                        progress: 0,
                        is_primary: primary,
                        target_date: r.target_date,
                        completed_at: None,
                        milestones: Vec::new(),
                    },
                )
            }
            ("DELETE", ["goals", gid]) => {
                let goal = id(gid)?;
                let key = json!(goal);
                self.rows.remove(&format!("links|{goal}"));
                for (address, row) in &mut self.rows {
                    if matches!(
                        address.split_once('|'),
                        Some(("notes" | "history" | "topics" | "learning" | "vision", _))
                    ) && row["goal_id"] == key
                    {
                        row["goal_id"] = Value::Null;
                    }
                }
                self.remove("goals", goal)
            }
            ("PATCH", ["goals", gid, "progress"]) => {
                let mut g: GoalItem = self.get("goals", id(gid)?)?;
                let req: UpdateGoalProgressRequest = input(b)?;
                if !(0..=100).contains(&req.progress) {
                    return Err("Invalid progress".into());
                }
                g.progress = req.progress;
                g.completed_at =
                    (g.progress == 100).then(|| g.completed_at.unwrap_or_else(Utc::now));
                self.put("goals", g.id, g)
            }
            ("POST", ["goals", gid, "milestones"]) => {
                let mut g: GoalItem = self.get("goals", id(gid)?)?;
                let milestone = GoalMilestone {
                    id: key,
                    goal_id: g.id,
                    title: title(b["title"].as_str().ok_or("Missing title")?)?,
                    completed: false,
                    completed_at: None,
                    sort_order: g.milestones.len() as i32,
                };
                g.milestones.push(milestone.clone());
                self.put("goals", g.id, g)?;
                Ok(json!(milestone))
            }
            ("PATCH" | "DELETE", ["goals", "milestones", mid]) => {
                let mid = id(mid)?;
                let mut g = self
                    .list::<GoalItem>("goals")?
                    .into_iter()
                    .find(|g| g.milestones.iter().any(|v| v.id == mid))
                    .ok_or("Milestone missing")?;
                if m == "DELETE" {
                    g.milestones.retain(|v| v.id != mid)
                } else {
                    let row = g
                        .milestones
                        .iter_mut()
                        .find(|v| v.id == mid)
                        .ok_or("Milestone missing")?;
                    row.completed = input(b["completed"].clone())?;
                    row.completed_at = row
                        .completed
                        .then(|| row.completed_at.unwrap_or_else(Utc::now));
                }
                if !g.milestones.is_empty() {
                    g.progress = (100 * g.milestones.iter().filter(|v| v.completed).count()
                        / g.milestones.len()) as i16;
                    g.completed_at =
                        (g.progress == 100).then(|| g.completed_at.unwrap_or_else(Utc::now));
                }
                self.put("goals", g.id, g)
            }

            ("GET", ["meals"]) => Ok(json!(self.list::<MealItem>("meals")?)),
            ("POST", ["meals"]) => {
                let mut row = b;
                row["id"] = json!(key);
                row["checked"] = json!(false);
                let mut meal: MealItem = input(row)?;
                meal.description = title(&meal.description)?;
                self.put("meals", key, meal)
            }
            ("PATCH", ["meals", mid]) => {
                let mut meal: MealItem = self.get("meals", id(mid)?)?;
                meal.checked = input(b["checked"].clone())?;
                self.put("meals", meal.id, meal)
            }
            ("DELETE", ["meals", mid]) => self.remove("meals", id(mid)?),
            ("GET", ["focus-sessions"]) => {
                let mut sessions = self.list::<FocusSession>("focus")?;
                for s in &mut sessions {
                    s.today = s.local_start.date() == self.today;
                }
                sessions.sort_by_key(|s| std::cmp::Reverse(s.started_at));
                Ok(json!(sessions))
            }
            ("POST", ["focus-sessions"]) => {
                let r: CreateFocusSessionRequest = input(b.clone())?;
                let elapsed = (r.ended_at - r.started_at).num_milliseconds();
                if r.owner != user_id
                    || !(60000..=172800000).contains(&elapsed)
                    || !(0..elapsed).contains(&r.paused_ms)
                    || !(0..=10000).contains(&r.interruptions)
                    || !(1..=1440).contains(&r.actual_minutes)
                    || (elapsed - r.paused_ms) / 60000 != i64::from(r.actual_minutes)
                    || !(0..=480).contains(&r.planned_minutes)
                    || r.ended_at > Utc::now() + chrono::Duration::minutes(2)
                    || r.notes.as_ref().is_some_and(|n| n.chars().count() > 2000)
                    || !matches!(
                        r.mode.as_str(),
                        "pomodoro" | "deep_work" | "break" | "stopwatch"
                    )
                {
                    return Err("Invalid focus session".into());
                }
                let uid = r.session_id;
                if self
                    .rows
                    .get("timer|active")
                    .is_some_and(|v| v["id"] == json!(uid))
                {
                    self.rows.remove("timer|active");
                }
                if let Some(previous) = self.rows.get(&format!("focus_input|{uid}")) {
                    if previous != &b {
                        return Err("Session ID already used".into());
                    }
                    return self.get("focus", uid);
                }
                if let Some(task) = r.task_id {
                    let mut t: TaskItem = self.get("tasks", task)?;
                    if r.mode != "break" {
                        t.focus_minutes += i64::from(r.actual_minutes);
                        self.put("tasks", task, t)?;
                    }
                }
                let zone = self.zone()?;
                let local_start = r.started_at.with_timezone(&zone).naive_local();
                self.put("focus_input", uid, b)?;
                self.put(
                    "focus",
                    uid,
                    FocusSession {
                        id: uid,
                        user_id,
                        local_start,
                        today: local_start.date() == self.today,
                        interruptions: r.interruptions,
                        task_id: r.task_id,
                        mode: r.mode,
                        planned_minutes: r.planned_minutes,
                        actual_minutes: r.actual_minutes,
                        started_at: r.started_at,
                        ended_at: r.ended_at,
                        notes: r.notes.unwrap_or_default(),
                    },
                )
            }
            ("DELETE", ["focus-sessions", sid]) => {
                let uid = id(sid)?;
                let s: FocusSession = self.get("focus", uid)?;
                if let Some(task) = s.task_id.filter(|_| {
                    s.mode != "break"
                        && self
                            .rows
                            .contains_key(&format!("tasks|{}", s.task_id.unwrap_or_default()))
                }) {
                    let mut t: TaskItem = self.get("tasks", task)?;
                    t.focus_minutes = (t.focus_minutes - i64::from(s.actual_minutes)).max(0);
                    self.put("tasks", task, t)?;
                }
                self.remove("focus_input", uid)?;
                self.remove("focus", uid)
            }
            ("GET", ["books"]) => Ok(json!(self.list::<Book>("books")?)),
            ("PUT", ["books"]) => {
                let mut book: Book = input(b)?;
                book.title = title(&book.title)?;
                if !(1..=100000).contains(&book.pages) || !(0..=book.pages).contains(&book.page) {
                    return Err("Invalid page count".into());
                }
                let version = self
                    .rows
                    .get(&format!("books|{}", book.id))
                    .and_then(|v| v["revision"].as_i64())
                    .unwrap_or_default();
                if book.revision != version {
                    return Err("Book changed, refresh first".into());
                }
                book.revision += 1;
                self.put("books", book.id, book)
            }
            ("GET", ["balance"]) => {
                let monday = self.today
                    - chrono::Duration::days(self.today.weekday().num_days_from_monday().into());
                let mut weeks = self.list::<BalanceWeek>("balance")?;
                weeks.sort_by_key(|w| std::cmp::Reverse(w.week));
                Ok(json!(BalanceLog { monday, weeks }))
            }
            ("PUT", ["balance"]) => {
                let mut row: BalanceWeek = input(b)?;
                if row.week.weekday() != chrono::Weekday::Mon
                    || row.week > self.today
                    || !row.ratings.iter().all(|v| (1..=10).contains(v))
                {
                    return Err("Invalid weekly ratings".into());
                }
                let previous = self
                    .rows
                    .get(&format!("balance|{}", row.week))
                    .and_then(|v| v["revision"].as_i64())
                    .unwrap_or_default();
                if row.revision != previous {
                    return Err("Weekly reflection changed".into());
                }
                row.revision += 1;
                self.put("balance", row.week, row)
            }
            ("GET", ["monthly-resets", "summary"]) => {
                let month_year = validation::validate_month_year(
                    q.strip_prefix("month_year=").ok_or("Missing month")?,
                )
                .map_err(|e| e.to_string())?;
                let start: NaiveDate = format!("{month_year}-01")
                    .parse()
                    .map_err(|_| "Invalid month")?;
                let inside = |d: NaiveDate| d.with_day(1) == Some(start);
                let zone = self.zone()?;
                let mut tx = self.list::<FinancialTransaction>("transactions")?;
                tx.retain(|t| inside(t.occurred_on));
                let amounts = calc::compute_finance_summary(&tx);
                Ok(json!(MonthlySummary {
                    month_year,
                    tasks_completed: self
                        .list::<TaskItem>("tasks")?
                        .iter()
                        .filter(|t| t.completed
                            && inside(
                                t.due_date.unwrap_or_else(|| t
                                    .created_at
                                    .with_timezone(&zone)
                                    .date_naive())
                            ))
                        .count() as i64,
                    goals_completed: self
                        .list::<GoalItem>("goals")?
                        .iter()
                        .filter(|g| g.progress == 100
                            && g.completed_at
                                .is_some_and(|d| inside(d.with_timezone(&zone).date_naive())))
                        .count() as i64,
                    habit_checkins: self
                        .list::<ToggleHabitRequest>("checkins")?
                        .iter()
                        .filter(|l| l.completed && !l.skipped && inside(l.logged_on))
                        .count() as i64,
                    moods_logged: self
                        .list::<DailyMood>("mood")?
                        .iter()
                        .filter(|d| inside(d.logged_on))
                        .count() as i64,
                    total_income: amounts.total_income,
                    total_expenses: amounts.total_expenses,
                    net_balance: amounts.net_balance,
                }))
            }
            ("GET", ["monthly-resets"]) => {
                let mut entries = self.list::<MonthlyReset>("reflections")?;
                entries.reverse();
                Ok(json!(entries))
            }
            ("PUT", ["monthly-resets"]) => {
                let mut row = b;
                let period = validation::validate_month_year(
                    row["month_year"].as_str().ok_or("Missing month")?,
                )
                .map_err(|e| e.to_string())?;
                let previous = self.rows.get(&format!("reflections|{period}"));
                if row["previous"] != previous.map_or(Value::Null, |v| v["updated_at"].clone()) {
                    return Err("This reflection changed. Reload before editing.".into());
                }
                for field in [
                    "habit_reflection",
                    "goal_reflection",
                    "financial_reflection",
                ] {
                    row[field] = previous.map_or(json!(""), |old| old[field].clone());
                }
                row["month_year"] = json!(period);
                row["id"] = self
                    .rows
                    .get(&format!("reflections|{period}"))
                    .map_or(json!(key), |v| v["id"].clone());
                row["user_id"] = json!(user_id);
                row["updated_at"] = json!(Utc::now());
                self.put("reflections", period, input::<MonthlyReset>(row)?)
            }
            ("GET", ["habits"]) => Ok(json!(self.habits(if q.is_empty() {
                self.today
            } else {
                date()?
            })?)),
            ("POST", ["habits"]) => {
                let r: CreateHabitRequest = input(b)?;
                let target = r.target_per_week.unwrap_or(7);
                if !(1..=7).contains(&target) {
                    return Err("Check weekly target".into());
                }
                self.put(
                    "habits",
                    key,
                    HabitItem {
                        user_id,
                        id: key,
                        name: title(&r.name)?,
                        icon: r.icon.unwrap_or_default(),
                        color: validation::validate_hex_color(
                            r.color.as_deref().unwrap_or("#35654d"),
                        )
                        .map_err(|e| e.to_string())?,
                        target_per_week: target,
                        active: true,
                        sort_order: 0,
                        current_streak: 0,
                        completed_today: false,
                        week_dots: vec![false; 7],
                        prompt_at: None,
                        quantity_target: None,
                        unit: None,
                        quantity: None,
                        recorded_target: None,
                        recorded_unit: None,
                        routine: String::new(),
                        weekdays: "1234567".into(),
                        scheduled_today: true,
                        skipped_today: false,
                        recent_skips: 0,
                        recent_done: 0,
                    },
                )
            }
            ("DELETE", ["habits", hid]) => {
                let mut h: HabitItem = self.get("habits", id(hid)?)?;
                h.active = false;
                self.put("habits", h.id, h)
            }
            ("PUT", ["habits", hid, "routine"]) => {
                let mut h: HabitItem = self.get("habits", id(hid)?)?;
                let p: RoutinePlan = input(b)?;
                if !(1..=7).contains(&p.target)
                    || p.target as usize > p.weekdays.len()
                    || !p.weekdays.bytes().all(|d| (b'1'..=b'7').contains(&d))
                    || p.weekdays.bytes().collect::<HashSet<_>>().len() != p.weekdays.len()
                    || p.quantity_target.is_some_and(|v| v <= 0)
                    || p.quantity_target.is_some()
                        != p.unit.as_ref().is_some_and(|s| !s.trim().is_empty())
                {
                    return Err("Check schedule and quantity target".into());
                }
                h.target_per_week = p.target;
                h.weekdays = p.weekdays;
                h.routine = p.routine;
                h.sort_order = p.position;
                h.prompt_at = p.prompt_at;
                h.quantity_target = p.quantity_target;
                h.unit = p.unit;
                self.put("habits", h.id, h)
            }
            ("PUT", ["habits", hid, "toggle"]) => {
                let h: HabitItem = self.get("habits", id(hid)?)?;
                let mut log: ToggleHabitRequest = input(b)?;
                let address = format!("{}:{}", h.id, log.logged_on);
                let previous = self
                    .rows
                    .get(&format!("checkins|{address}"))
                    .cloned()
                    .map(input::<ToggleHabitRequest>)
                    .transpose()?;
                let (target, unit) = previous.map_or((h.quantity_target, h.unit), |l| {
                    (l.expected_target, l.expected_unit)
                });
                if log.skipped && log.expected_target.is_none() && log.expected_unit.is_none() {
                    log.expected_target = target;
                    log.expected_unit.clone_from(&unit);
                }
                if !h.active
                    || log.logged_on > self.today
                    || log.expected_target != target
                    || log.expected_unit != unit
                    || log.quantity.is_some_and(|n| n < 0)
                    || log.skipped && log.completed
                {
                    return Err("Check routine and recorded target".into());
                }
                if let Some(n) = target {
                    if log.skipped {
                        log.quantity = None;
                    }
                    log.completed = log.quantity.is_some_and(|v| v >= n);
                }
                self.put("checkins", address, log)
            }
            _ => self.insights(m, path, b),
        }
    }
    pub(super) fn zone(&self) -> Result<chrono_tz::Tz> {
        self.rows
            .get("environment|default")
            .and_then(|v| v["timezone"].as_str())
            .unwrap_or("UTC")
            .parse()
            .map_err(|_| "Invalid timezone".into())
    }
    pub(super) fn habits(&self, day: NaiveDate) -> Result<Vec<HabitItem>> {
        let mut habits = self.list::<HabitItem>("habits")?;
        habits.retain(|h| h.active);
        habits.sort_by_key(|h| (h.routine.clone(), h.sort_order));
        for h in &mut habits {
            h.scheduled_today = h
                .weekdays
                .contains(&day.weekday().number_from_monday().to_string());
            for i in 0..28 {
                let date = day - chrono::Duration::days(i);
                if let Some(row) = self.rows.get(&format!("checkins|{}:{date}", h.id)) {
                    let log: ToggleHabitRequest = input(row.clone())?;
                    h.recent_done += i64::from(log.completed);
                    h.recent_skips += i64::from(log.skipped);
                    if i <= i64::from(day.weekday().num_days_from_monday()) {
                        h.week_dots[date.weekday().num_days_from_monday() as usize] = log.completed;
                    }
                    if i == 0 {
                        h.completed_today = log.completed;
                        h.skipped_today = log.skipped;
                        h.quantity = log.quantity;
                        h.recorded_target = log.expected_target;
                        h.recorded_unit = log.expected_unit;
                    }
                }
            }
        }
        Ok(habits)
    }
}
