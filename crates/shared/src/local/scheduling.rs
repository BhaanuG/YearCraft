use super::*;
use crate::intelligence::*;
use chrono::{Duration, NaiveTime, TimeZone, Timelike};

impl Repository {
    pub(super) fn availability(
        &self,
        days: i64,
        instant: chrono::DateTime<Utc>,
    ) -> Result<Option<schedule::Availability>> {
        let Some(h) = self
            .rows
            .get("hours|default")
            .cloned()
            .map(input::<Hours>)
            .transpose()?
        else {
            return Ok(None);
        };
        if !(1..=60).contains(&h.pause) || h.starts == h.ends {
            return Err("Invalid working hours".into());
        }
        let zone = self.zone()?;
        let now = instant.with_timezone(&zone).naive_local();
        let earliest =
            now.date().and_hms_opt(now.hour(), now.minute(), 0).unwrap() + Duration::minutes(20);
        let earliest = earliest.max(self.today.and_time(NaiveTime::MIN));
        let mut shifts = vec![];
        for i in -1..days {
            let d = self.today + Duration::days(i);
            if !h
                .weekdays
                .contains(&d.weekday().number_from_monday().to_string())
            {
                continue;
            }
            let a = d.and_time(h.starts);
            let b = d.and_time(h.ends) + Duration::days(i64::from(h.ends < h.starts));
            if b > earliest
                && zone
                    .from_local_datetime(&a)
                    .single()
                    .zip(zone.from_local_datetime(&b).single())
                    .is_some_and(|(x, y)| y - x == b - a)
            {
                shifts.push((a.max(earliest), b));
            }
        }
        let mut events = vec![];
        for e in self.list::<CalendarEvent>("events")? {
            if e.category == "reminder"
                || !(-1..=days).contains(&(e.event_date - self.today).num_days())
            {
                continue;
            }
            let a = e
                .event_date
                .and_time(e.start_time.unwrap_or(NaiveTime::MIN));
            let mut b = e.event_date.and_time(e.end_time.unwrap_or(NaiveTime::MIN));
            if b <= a {
                b += Duration::days(1)
            }
            let task = self
                .rows
                .get(&format!("event_task|{}", e.id))
                .cloned()
                .map(input::<Uuid>)
                .transpose()?;
            events.push((e.id, a, b, task));
        }
        events.sort_by_key(|e| e.1);
        let busy: Vec<_> = events.iter().map(|e| (e.1, e.2)).collect();
        let (free, conflict) = schedule::gaps(shifts, &busy, Duration::minutes(h.pause.into()));
        Ok(Some(schedule::Availability {
            free,
            conflict,
            events,
            zone: zone.to_string(),
            pause: h.pause,
            now,
        }))
    }

    fn preferred_hour(&self, now: DateTime<Utc>) -> Result<Option<(i32, Vec<Uuid>)>> {
        let mut cutoff = now - Duration::days(90);
        if let Some(reset) = self.rows.get("prefs|reset") {
            cutoff = cutoff.max(input(reset.clone())?);
        }
        let mut hours = BTreeMap::<i32, (HashSet<NaiveDate>, Vec<Uuid>)>::new();
        for (key, row) in self.rows.range("feedback|schedule:block:".to_string()..) {
            if !key.starts_with("feedback|schedule:block:") {
                break;
            }
            if row["undone"] != false || row["operation"] != "event" {
                continue;
            }
            let at: DateTime<Utc> = input(row["generated_at"].clone())?;
            if at <= cutoff || at > now {
                continue;
            }
            let id: Uuid = input(row["result_id"].clone())?;
            if !self.rows.contains_key(&format!("event_task|{id}")) {
                continue;
            }
            let event: CalendarEvent = self.get("events", id)?;
            if let Some(start) = event.start_time {
                let (dates, ids) = hours.entry(start.hour() as i32).or_default();
                dates.insert(event.event_date);
                ids.push(id);
            }
        }
        Ok(hours
            .into_iter()
            .filter(|(_, (days, ids))| days.len() >= 3 && ids.len() >= 5)
            .max_by_key(|(hour, (_, ids))| (ids.len(), std::cmp::Reverse(*hour)))
            .map(|(hour, (_, ids))| (hour, ids)))
    }

    pub(super) fn planning_insights(
        &self,
        prefs: &IntelligencePreferences,
        goals: &[GoalItem],
        out: &mut Vec<Recommendation>,
    ) -> Result<()> {
        let mut tasks = if prefs.scheduling_enabled {
            self.list::<TaskItem>("tasks")?
        } else {
            vec![]
        };
        tasks.sort_by_key(|t| {
            (
                t.due_date.is_none(),
                t.due_date,
                std::cmp::Reverse(t.priority),
                t.id,
            )
        });
        let open: HashSet<_> = tasks
            .iter()
            .filter(|t| !t.completed)
            .map(|t| t.id)
            .collect();
        let adaptive = self.options()?.adaptive;
        let mut work = vec![];
        let mut effort = vec![];
        for t in tasks {
            let p: TaskPlan = self.get("plans", t.id)?;
            let learned = if adaptive && !t.completed && p.estimate_minutes.is_none() {
                self.effort_minutes(t.id)?
            } else {
                None
            };
            if !t.completed {
                work.push((
                    t.id,
                    t.title,
                    t.due_date,
                    p.estimate_minutes,
                    learned,
                    t.focus_minutes,
                    p.prerequisite.is_some_and(|id| open.contains(&id)),
                ));
            }
            effort.push((
                None,
                t.id,
                t.due_date,
                t.completed,
                p.estimate_minutes
                    .or_else(|| learned.and_then(|n| i32::try_from(n).ok())),
                t.focus_minutes,
                p.prerequisite,
            ));
        }
        let now = Utc::now();
        if prefs.scheduling_enabled {
            if let Some(w) = self.availability(7, now)? {
                let choices = if adaptive {
                    self.preferred_hour(now)?
                } else {
                    None
                };
                out.extend(schedule::suggestions(self.today, w, work, choices));
            }
        }
        if goals.is_empty() {
            return Ok(());
        }
        let links = self.list::<GoalLinks>("links")?;
        // A task shared by several goals consumes capacity once, by the earliest target.
        let mut targets = BTreeMap::new();
        for link in &links {
            if let Some(date) = goals
                .iter()
                .find(|g| g.id == link.goal && g.progress < 100)
                .and_then(|g| g.target_date)
            {
                for id in &link.tasks {
                    let due = targets.entry(*id).or_insert(date);
                    *due = (*due).min(date);
                }
            }
        }
        for t in &mut effort {
            t.2 = t.2.into_iter().chain(targets.get(&t.1).copied()).min();
        }
        let days = goals
            .iter()
            .filter(|g| {
                g.progress < 100 && links.iter().any(|l| l.goal == g.id && !l.tasks.is_empty())
            })
            .map(|g| {
                g.target_date
                    .map_or(365, |d| ((d - self.today).num_days() + 1).clamp(1, 365))
            })
            .max();
        let windows = match days {
            Some(n) if prefs.scheduling_enabled => self.availability(n, now)?,
            _ => None,
        };
        for g in goals.iter().filter(|g| g.progress < 100) {
            let link = links.iter().find(|l| l.goal == g.id);
            let mut scoped = effort.clone();
            for t in &mut scoped {
                if link.is_some_and(|l| l.tasks.contains(&t.1)) {
                    t.0 = Some(g.id);
                }
            }
            let habit =
                if let Some(id) = link.and_then(|l| l.habit).filter(|_| prefs.habits_enabled) {
                    let mut count = 0;
                    for i in 0..7 {
                        let d = self.today - Duration::days(i);
                        if let Some(v) = self.rows.get(&format!("checkins|{id}:{d}")) {
                            let log: ToggleHabitRequest = input(v.clone())?;
                            if log.completed && !log.skipped {
                                count += 1
                            }
                        }
                    }
                    Some((id, count))
                } else {
                    None
                };
            let savings = if let Some(id) = link
                .and_then(|l| l.savings)
                .filter(|_| prefs.finance_enabled)
            {
                let s: SavingsGoal = self.get("savings", id)?;
                Some((
                    id,
                    (s.target_amount - s.current_amount).max(rust_decimal::Decimal::ZERO),
                ))
            } else {
                None
            };
            if let Some(r) = schedule::linked_goal(
                self.today,
                g,
                &scoped,
                windows.as_ref(),
                habit,
                savings,
                link.map(|l| l.project.as_str()).filter(|s| !s.is_empty()),
            )? {
                out.retain(|old| {
                    !(old.key.starts_with("goal:at_risk:") && old.sources.first() == Some(&g.id))
                });
                out.push(r);
            }
        }
        Ok(())
    }
}
