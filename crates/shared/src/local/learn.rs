use super::*;
use crate::study::*;
impl Repository {
    fn hydrated_topic(&self, mut t: Topic) -> Result<Topic> {
        let task: TaskItem = self.get("tasks", t.id)?;
        t.completed = task.completed;
        t.title = task.title;
        t.minutes = task.focus_minutes;
        t.due_date = task.due_date;
        t.estimate_minutes = self.get::<TaskPlan>("plans", t.id)?.estimate_minutes;
        Ok(t)
    }
    fn study_task(
        &mut self,
        title: &str,
        category: &str,
        due: NaiveDate,
        minutes: Option<i32>,
        goal: Option<Uuid>,
        project: Option<Uuid>,
    ) -> Result<Uuid> {
        let mut task: TaskItem =
            input(self.tasks("POST", "/api/tasks", json!({"title":title,"due_date":due}))?)?;
        let id = task.id;
        task.category = category.trim().into();
        let mut plan: TaskPlan = self.get("plans", id)?;
        plan.estimate_minutes = minutes;
        self.save_task(task, plan)?;
        if let Some(g) = goal {
            self.link_task(g, id)?;
        }
        if let Some(p) = project {
            let mut row: ProjectEdit = self.get("projects", p)?;
            if row.archived {
                return Err("Project archived".into());
            }
            row.tasks.push(id);
            row.revision += 1;
            self.put("projects", p, row)?;
        }
        self.check_tasks()?;
        Ok(id)
    }
    pub(super) fn link_task(&mut self, g: Uuid, id: Uuid) -> Result<()> {
        self.get::<GoalItem>("goals", g)?;
        let mut links = self
            .rows
            .get(&format!("links|{g}"))
            .cloned()
            .map(input::<GoalLinks>)
            .transpose()?
            .unwrap_or(GoalLinks {
                goal: g,
                tasks: vec![],
                habit: None,
                savings: None,
                project: String::new(),
            });
        links.tasks.push(id);
        self.put("links", g, links)?;
        Ok(())
    }
    pub(super) fn learn(&mut self, m: &str, path: &str, b: Value) -> Result<Value> {
        if path != "/api/study" {
            return self.day(m, path, b);
        }
        if m == "GET" {
            let mut records = self.list::<Record>("learning")?;
            let mut topics = Vec::new();
            for t in self.list::<Topic>("topics")? {
                let topic = self.hydrated_topic(t)?;
                if let Some(c) = records.iter_mut().find(|c| Some(c.id) == topic.course_id) {
                    if topic.recall.is_none() {
                        c.topics += 1;
                        c.studied += i64::from(topic.completed)
                    } else if topic.completed {
                        c.reviews += 1
                    }
                    c.minutes += topic.minutes;
                }
                if !self.rows.contains_key(&format!("closed|{}", topic.id)) {
                    topics.push(topic)
                }
            }
            for c in &mut records {
                for step in &mut c.steps {
                    if let Some(id) = step.task_id {
                        // The original task key also identifies the independent calendar link.
                        if self.rows.contains_key(&format!("tasks|{id}")) {
                            let task: TaskItem = self.get("tasks", id)?;
                            step.completed = Some(task.completed);
                            step.focused = task.focus_minutes;
                            step.due_date = task.due_date;
                        } else {
                            step.task_id = None;
                            step.due_date = None;
                            step.completed = None;
                            step.focused = 0;
                        }
                        if let Some(event) = self.rows.get(&format!("reminders|{id}")) {
                            let eid: Uuid = input(event.clone())?;
                            let event = self
                                .rows
                                .get(&format!("events|{eid}"))
                                .cloned()
                                .map(input::<CalendarEvent>)
                                .transpose()?;
                            step.event_date = event.as_ref().map(|e| e.event_date);
                            step.start_time = event.and_then(|e| e.start_time);
                        }
                    }
                }
            }
            topics.sort_by_key(|t| {
                (
                    t.due_date,
                    t.study_until,
                    match t.recall {
                        Some(Recall::Again) => 0,
                        Some(Recall::Hard) => 1,
                        _ => 2,
                    },
                )
            });
            return Ok(json!(StudyQueue {
                today: self.today,
                topics,
                records,
                projects: self.projects()?
            }));
        }
        if m != "PUT" {
            return Err("Unsupported study operation".into());
        }
        match input::<StudyChange>(b.clone())? {
            StudyChange::Log(e) => {
                if !e.valid() {
                    return Err("Check stage, reminder and details".into());
                }
                if let Some(id) = e.goal_id {
                    self.get::<GoalItem>("goals", id)?;
                }
                if let Some(id) = e.project_id {
                    if self.get::<ProjectEdit>("projects", id)?.archived && e.revision == 0 {
                        return Err("Project archived".into());
                    }
                }
                let mut row = self
                    .rows
                    .get(&format!("learning|{}", e.id))
                    .cloned()
                    .map(input::<Record>)
                    .transpose()?
                    .unwrap_or_else(|| Record {
                        id: e.id,
                        kind: e.kind.clone(),
                        title: e.title.clone(),
                        revision: 0,
                        topics: 0,
                        studied: 0,
                        reviews: 0,
                        minutes: 0,
                        steps: vec![],
                        project_id: e.project_id,
                        goal_id: e.goal_id,
                    });
                if row.revision != e.revision
                    || row.kind != e.kind
                    || row.title != e.title
                    || row.goal_id != e.goal_id
                    || row.project_id != e.project_id
                {
                    return Err("Record changed. Refresh before adding another step.".into());
                }
                let mut step = Step {
                    stage: e.stage,
                    note: e.note,
                    recorded_on: self.today,
                    task_id: None,
                    due_date: e.due,
                    completed: None,
                    start_time: None,
                    event_date: None,
                    focused: 0,
                };
                if let Some(date) = e.due {
                    let label = format!("{} · {}", step.stage, e.title.trim());
                    let task =
                        self.study_task(&label, &e.kind, date, None, e.goal_id, e.project_id)?;
                    step.task_id = Some(task);
                    if let Some(time) = e.time {
                        let event:CalendarEvent=input(self.life("POST","/api/calendar/events",json!({"title":label,"category":"reminder","event_date":date,"start_time":time}))?)?;
                        self.put("reminders", task, event.id)?;
                    }
                }
                row.steps.insert(0, step);
                row.title = e.title;
                row.project_id = e.project_id;
                row.goal_id = e.goal_id;
                row.revision += 1;
                self.put("learning", row.id, row)?;
            }
            StudyChange::Start {
                course_id,
                id,
                title,
                subject,
                goal,
                minutes,
                date,
                until,
            } => {
                if let Some(previous) = self.rows.get(&format!("starts|{id}")) {
                    return if previous == &b {
                        Ok(json!({}))
                    } else {
                        Err("Duplicate study ID".into())
                    };
                }
                if until.is_some_and(|d| d < date)
                    || !(1..=1440).contains(&minutes)
                    || subject.trim().is_empty()
                {
                    return Err("Check subject, study time and dates".into());
                }
                let course = course_id
                    .map(|c| self.get::<Record>("learning", c))
                    .transpose()?;
                if course.as_ref().is_some_and(|c| c.kind != "Course") {
                    return Err("Choose a course".into());
                }
                let goal_id = goal.or_else(|| course.as_ref().and_then(|c| c.goal_id));
                let task = self.study_task(
                    &title,
                    &subject,
                    date,
                    Some(minutes),
                    goal_id,
                    course.and_then(|c| c.project_id),
                )?;
                self.put(
                    "topics",
                    task,
                    Topic {
                        id: task,
                        title,
                        goal_id,
                        study_stage: 0,
                        completed: false,
                        category: subject,
                        minutes: 0,
                        course_id,
                        estimate_minutes: Some(minutes),
                        due_date: Some(date),
                        study_until: until,
                        recall: None,
                    },
                )?;
                self.put("starts", id, b)?;
            }
            StudyChange::Review { id, rating, due } => {
                let t = self.hydrated_topic(self.get("topics", id)?)?;
                let (stage, date) = t.next(self.today, rating).ok_or("Review unavailable")?;
                if date != due || self.rows.contains_key(&format!("closed|{id}")) {
                    return Err("Review changed or already scheduled".into());
                }
                let project = t
                    .course_id
                    .map(|c| self.get::<Record>("learning", c))
                    .transpose()?
                    .and_then(|c| c.project_id);
                let task = self.study_task(
                    &t.title,
                    &t.category,
                    date,
                    t.estimate_minutes,
                    t.goal_id,
                    project,
                )?;
                self.put(
                    "topics",
                    task,
                    Topic {
                        id: task,
                        recall: Some(rating),
                        study_stage: stage,
                        completed: false,
                        minutes: 0,
                        due_date: Some(date),
                        ..t
                    },
                )?;
                self.put("closed", id, true)?;
            }
            StudyChange::Finish { id } => {
                if !self.get::<TaskItem>("tasks", id)?.completed
                    || !self.rows.contains_key(&format!("topics|{id}"))
                {
                    return Err("Complete this topic first".into());
                }
                self.put("closed", id, true)?;
            }
        }
        Ok(json!({}))
    }
}
