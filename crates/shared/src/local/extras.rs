use super::*;
impl Repository {
    pub(super) fn projects(&self) -> Result<Vec<(Uuid, String)>> {
        Ok(self
            .list::<ProjectEdit>("projects")?
            .into_iter()
            .filter_map(|e| e.id.map(|id| (id, e.name)))
            .collect())
    }
    pub(super) fn extras(&mut self, m: &str, path: &str, b: Value) -> Result<Value> {
        let user_id = self.owner;
        let key = Uuid::new_v4();
        let parts = path
            .trim_start_matches("/api/")
            .split('/')
            .collect::<Vec<_>>();
        let parse = |s: &str| s.parse::<Uuid>().map_err(|_| "Invalid ID");
        let label = |s: &str| validation::validate_title(s, 160).map_err(|e| e.to_string());
        match (m, parts.as_slice()) {
            ("GET", ["projects"]) => {
                let all = self.list::<TaskItem>("tasks")?;
                let mut projects = Vec::new();
                for p in self.list::<ProjectEdit>("projects")? {
                    let mut work = vec![];
                    for t in all.iter().filter(|t| p.tasks.contains(&t.id)) {
                        let plan: TaskPlan = self.get("plans", t.id)?;
                        let blocked_by = all
                            .iter()
                            .find(|other| Some(other.id) == plan.prerequisite && !other.completed)
                            .map(|v| v.title.clone());
                        work.push(ProjectWork {
                            id: t.id,
                            title: t.title.clone(),
                            completed: t.completed,
                            blocked_by,
                            estimate: plan.estimate_minutes,
                            minutes: t.focus_minutes,
                            milestone: p.markers.contains(&t.id),
                            due: t.due_date,
                            finished: t.completed_at,
                        });
                    }
                    let goals = self
                        .list::<GoalLinks>("links")?
                        .into_iter()
                        .filter(|g| {
                            g.project == p.name || g.tasks.iter().any(|id| p.tasks.contains(id))
                        })
                        .map(|g| self.get::<GoalItem>("goals", g.goal).map(|v| v.title))
                        .collect::<Result<Vec<_>>>()?;
                    projects.push(Project {
                        id: p.id.ok_or("Missing project ID")?,
                        name: p.name,
                        description: p.description,
                        deadline: p.deadline,
                        completed: work.iter().filter(|w| w.completed).count() as i64,
                        total: work.len() as i64,
                        archived: p.archived,
                        revision: p.revision,
                        tasks: p.tasks,
                        work,
                        goals,
                    });
                }
                Ok(json!(Portfolio {
                    projects,
                    tasks: all.into_iter().map(|t| (t.id, t.title)).collect()
                }))
            }
            ("PUT", ["projects"]) => {
                let mut p: ProjectEdit = input(b)?;
                p.name = label(&p.name)?;
                let id = p.id.unwrap_or(key);
                let old = self.rows.get(&format!("projects|{id}"));
                if old.and_then(|r| r["revision"].as_i64()).unwrap_or_default() != p.revision
                    || p.tasks.iter().collect::<HashSet<_>>().len() != p.tasks.len()
                    || p.markers.iter().any(|v| !p.tasks.contains(v))
                {
                    return Err("Project changed or task selection invalid".into());
                }
                for uid in &p.tasks {
                    self.get::<TaskItem>("tasks", uid)?;
                }
                p.revision += 1;
                p.id = Some(id);
                self.put("projects", id, p)
            }
            ("GET", ["goal-links"]) => {
                let plans = self.list::<GoalLinks>("links")?;
                let tasks = self
                    .list::<TaskItem>("tasks")?
                    .into_iter()
                    .map(|t| (t.id, t.title))
                    .collect();
                let habits = self
                    .habits(self.today)?
                    .into_iter()
                    .map(|h| (h.id, h.name))
                    .collect();
                let savings = self
                    .list::<SavingsGoal>("savings")?
                    .into_iter()
                    .map(|g| (g.id, g.title))
                    .collect();
                Ok(json!(LinkChoices {
                    plans,
                    tasks,
                    habits,
                    savings
                }))
            }
            ("PUT", ["goal-links"]) => {
                let g: GoalLinks = input(b)?;
                self.get::<GoalItem>("goals", g.goal)?;
                if let Some(h) = g.habit {
                    self.get::<HabitItem>("habits", h)?;
                }
                if let Some(s) = g.savings {
                    self.get::<SavingsGoal>("savings", s)?;
                }
                for t in &g.tasks {
                    self.get::<TaskItem>("tasks", t)?;
                }
                self.put("links", g.goal, g)
            }
            ("GET", ["notes"]) => {
                let mut notes = self.list::<Note>("notes")?;
                notes.retain(|n| !n.archived);
                notes.sort_by_key(|n| (!n.pinned, n.id));
                notes.truncate(25);
                let goals = self
                    .list::<GoalItem>("goals")?
                    .into_iter()
                    .map(|g| (g.id, g.title))
                    .collect();
                Ok(json!(Notebook {
                    owner: user_id,
                    goals,
                    projects: self.projects()?,
                    notes,
                    key: None
                }))
            }
            ("POST", ["notes"]) => {
                let (owner, term, cursor, filter): (Uuid, String, Option<Uuid>, String) = input(b)?;
                if owner != user_id {
                    return Err("Account changed".into());
                }
                let term = term.trim().to_lowercase();
                let mut notes = self.list::<Note>("notes")?;
                notes.retain(|n| {
                    n.archived == (filter == "Archive")
                        && (filter != "Favorites" || n.favorite)
                        && [&n.title, &n.body, &n.collection]
                            .iter()
                            .any(|v| v.to_lowercase().contains(&term))
                });
                notes.sort_by_key(|n| (!n.pinned, n.id));
                let start = if let Some(id) = cursor {
                    notes
                        .iter()
                        .position(|n| n.id == id)
                        .ok_or("Notes changed. Refresh.")?
                        + 1
                } else {
                    0
                };
                Ok(json!(notes
                    .into_iter()
                    .skip(start)
                    .take(25)
                    .collect::<Vec<_>>()))
            }
            ("PUT", ["notes"]) => {
                let (owner, mut n): (Uuid, Note) = input(b)?;
                if owner != user_id
                    || n.title.trim().is_empty()
                    || n.revision < 0
                    || n.body.chars().count() > 20000
                    || n.title.chars().count() > 160
                    || n.collection.chars().count() > 60
                {
                    return Err("Check account and note length".into());
                }
                n.title = n.title.trim().into();
                n.collection = n.collection.trim().into();
                if let Some(v) = n.project_id {
                    self.get::<ProjectEdit>("projects", v)?;
                }
                if let Some(v) = n.goal_id {
                    self.get::<GoalItem>("goals", v)?;
                }
                let previous = self
                    .rows
                    .get(&format!("notes|{}", n.id))
                    .cloned()
                    .map(input::<Note>)
                    .transpose()?;
                if let Some(old) = previous {
                    if n.revision.checked_add(1) == Some(old.revision) {
                        n.revision = old.revision;
                        if n == old {
                            return Ok(json!(old.revision));
                        }
                        return Err("Note changed. Reload before editing.".into());
                    }
                    if n.revision != old.revision {
                        return Err("Note changed. Reload before editing.".into());
                    }
                    self.put("history", key, old)?;
                } else if n.revision != 0 {
                    return Err("Note missing".into());
                }
                n.revision = n.revision.checked_add(1).ok_or("Invalid revision")?;
                self.put("notes", n.id, &n)?;
                Ok(json!(n.revision))
            }
            ("GET", ["notes", nid, "history"]) => {
                let nid = parse(nid)?;
                let mut rows = self.list::<Note>("history")?;
                rows.retain(|n| n.id == nid);
                rows.sort_by_key(|n| std::cmp::Reverse(n.revision));
                rows.truncate(10);
                Ok(json!(rows))
            }
            ("GET", ["content"]) => Ok(json!(self.list::<ContentItem>("content")?)),
            ("POST", ["content"]) => self.put(
                "content",
                key,
                ContentItem {
                    id: key,
                    user_id,
                    title: label(b["title"].as_str().ok_or("Missing title")?)?,
                    platform: input(b["platform"].clone())?,
                    body: String::new(),
                    status: "idea".into(),
                    scheduled_date: None,
                    notes: None,
                },
            ),
            ("DELETE", ["content", cid]) => self.remove("content", parse(cid)?),
            ("PATCH", ["content", cid]) => {
                let mut c: ContentItem = self.get("content", parse(cid)?)?;
                c.status = label(b["status"].as_str().ok_or("Missing status")?)?;
                self.put("content", c.id, c)
            }
            ("GET", ["vision-board"]) => Ok(json!(self.list::<VisionBoardItem>("vision")?)),
            ("POST", ["vision-board"]) => {
                let image_url: Option<String> = input(b["image_url"].clone())?;
                if image_url
                    .as_deref()
                    .is_some_and(|url| !validation::local_card_image(url))
                {
                    return Err("Choose a supported image from this device.".into());
                }
                self.put(
                    "vision",
                    key,
                    VisionBoardItem {
                        id: key,
                        user_id,
                        title: label(b["title"].as_str().ok_or("Missing title")?)?,
                        note: b["note"].as_str().unwrap_or_default().into(),
                        image_url,
                        goal_id: None,
                        pos_x: Decimal::ZERO,
                        pos_y: Decimal::ZERO,
                        width: 240,
                        height: 160,
                    },
                )
            }
            ("PATCH", ["vision-board", cid]) => {
                let mut v: VisionBoardItem = self.get("vision", parse(cid)?)?;
                let link: VisionLink = input(b)?;
                if v.goal_id != link.previous {
                    return Err("Link changed".into());
                }
                if let Some(id) = link.goal {
                    self.get::<GoalItem>("goals", id)?;
                }
                v.goal_id = link.goal;
                self.put("vision", v.id, v)
            }
            ("DELETE", ["vision-board", cid]) => self.remove("vision", parse(cid)?),
            ("POST", ["occasions"]) => {
                let plan: occasions::Occasion = input(b.clone())?;
                if plan.owner != user_id {
                    return Err("Account changed".into());
                }
                if let Some(old) = self.rows.get(&format!("occasions|{}", plan.id)) {
                    return if old == &b {
                        Ok(json!(false))
                    } else {
                        Err("Duplicate occasion".into())
                    };
                }
                for (date, warning) in plan.preview()? {
                    self.life(
                        "POST",
                        "/api/calendar/events",
                        json!({"title":plan.title,"category":"reminder","event_date":date}),
                    )?;
                    for task in &plan.checklist {
                        self.tasks(
                            "POST",
                            "/api/tasks",
                            json!({"title":task,"due_date":warning}),
                        )?;
                    }
                }
                self.put("occasions", plan.id, plan)?;
                Ok(json!(true))
            }
            ("POST", ["search"]) => {
                let req: SearchRequest = input(b)?;
                let term = req.term.trim().to_lowercase();
                if term.is_empty() {
                    return Err("Enter a search term".into());
                }
                let mut hits = Vec::new();
                for (k, r) in &self.rows {
                    let (area, name, details, url) = match k.split('|').next() {
                        Some("tasks") => ("Tasks", "title", "due_date", "Today"),
                        Some("goals") => ("Goals", "title", "target_date", "Goals"),
                        Some("projects") => ("Projects", "name", "deadline", "Goals"),
                        Some("events") => ("Events", "title", "event_date", "Calendar"),
                        Some("habits") => ("Habits", "name", "routine", "Today"),
                        Some("books") => ("Books", "title", "author", "Library"),
                        Some("transactions") => ("Finances", "category", "description", "Finances"),
                        Some("journal") if req.area == "Journal" => {
                            ("Journal", "title", "entry_date", "Journal")
                        }
                        _ => continue,
                    };
                    if req.area != area && req.area != "All" {
                        continue;
                    }
                    let label = r[name].as_str().unwrap_or_default();
                    let detail = r[details].as_str().unwrap_or_default();
                    if label.to_lowercase().contains(&term)
                        || detail.to_lowercase().contains(&term)
                        || area == "Journal"
                            && r["content"]
                                .as_str()
                                .is_some_and(|s| s.to_lowercase().contains(&term))
                    {
                        hits.push(SearchResult {
                            area: area.into(),
                            label: label.into(),
                            details: detail.into(),
                            link: format!("/{url}.rs"),
                        });
                        if hits.len() >= 50 {
                            break;
                        }
                    }
                }
                Ok(json!(hits))
            }
            _ => self.learn(m, path, b),
        }
    }
}
