use serde_json::json;
use uuid::Uuid;
use yearcraft_shared::local::Repository;

#[test]
fn approved_work_is_counted_once_and_stale_slots_are_rejected() {
    let mut r = repo();
    r.today = chrono::Utc::now().date_naive().succ_opt().unwrap();
    let task = r
        .apply("POST", "/api/tasks", json!({"title":"Draft"}))
        .unwrap();
    r.apply(
        "PUT",
        "/api/planning",
        json!({"hours":{"starts":"09:00:00","ends":"17:00:00","weekdays":"1234567","pause":10}}),
    )
    .unwrap();
    r.apply(
        "PUT",
        "/api/planning",
        json!({"task":{"id":task["id"],"estimate_minutes":45,"priority":1}}),
    )
    .unwrap();
    let rec = "/api/intelligence/recommendations";
    let path = "/api/intelligence/feedback";
    let list = r.apply("GET", rec, json!(null)).unwrap();
    let block = list
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["action"]["type"] == "schedule")
        .unwrap();
    assert_eq!(block["action"]["minutes"], 45);
    let action =
        json!({"rec_key":block["key"],"status":"event","title":block["action"]["starts"][0]});
    let busy = r
        .apply(
            "POST",
            "/api/calendar/events",
            json!({"title":"Appointment","event_date":r.today,"all_day":true}),
        )
        .unwrap();
    assert!(r.apply("PUT", path, action.clone()).is_err());
    r.apply(
        "DELETE",
        &format!("/api/calendar/events/{}", busy["id"].as_str().unwrap()),
        json!(null),
    )
    .unwrap();
    for _ in 0..2 {
        r.apply("PUT", path, action.clone()).unwrap();
    }
    assert_eq!(r.apply("GET", rec, json!(null)).unwrap(), json!([]));
    assert_eq!(
        r.rows.keys().filter(|k| k.starts_with("events|")).count(),
        1
    );
    r.validate_archive().unwrap();
    r.apply("PUT", path, json!({"rec_key":block["key"],"status":"undo"}))
        .unwrap();
    assert!(!r
        .rows
        .keys()
        .any(|k| k.starts_with("event_task|") || k.starts_with("events|")));
}

#[test]
fn local_financial_alerts_use_reserves_and_require_calendar_consent() {
    let mut r = repo();
    let rec = "/api/intelligence/recommendations";
    let path = "/api/intelligence/feedback";
    for cmd in [
        json!({"account":{"name":"Wallet","balance":"100.00","reserve":"10.01"}}),
        json!({"rule":{"kind":"bill","name":"Tuition","amount":"90.00","due":"2028-03-01","monthly":true}}),
        json!({"rule":{"kind":"income","name":"Work","amount":"50.00","due":"2028-03-01","monthly":false}}),
        json!({"budget":{"category":"Books","limit":"20.00"}}),
    ] {
        r.apply("PUT", "/api/cash", cmd).unwrap();
    }
    r.apply(
        "POST",
        "/api/finances/transactions",
        json!({"category":"Books","amount":"20.01","is_income":false,"occurred_on":r.today}),
    )
    .unwrap();
    let list = r.apply("GET", rec, json!(null)).unwrap();
    let rows = list.as_array().unwrap();
    assert!(rows.iter().any(|v| v["key"] == "cash:2028-03-01"
        && v["supporting_data"].as_str().unwrap().contains("-0.01")));
    assert!(rows.iter().any(|v| v["title"] == "Review the Books budget"
        && v["observation"].as_str().unwrap().contains("0.01")));
    let key = &rows
        .iter()
        .find(|v| v["title"] == "Tuition is coming up")
        .unwrap()["key"];
    let action = json!({"status":"event","title":"2028-03-01","rec_key":key});
    let mut prefs = r
        .apply("GET", "/api/intelligence/preferences", json!(null))
        .unwrap();
    prefs["scheduling_enabled"] = json!(false);
    r.apply("PUT", "/api/intelligence/preferences", prefs.clone())
        .unwrap();
    assert!(r.apply("PUT", path, action.clone()).is_err());
    prefs["scheduling_enabled"] = json!(true);
    r.apply("PUT", "/api/intelligence/preferences", prefs.clone())
        .unwrap();
    for _ in 0..2 {
        r.apply("PUT", path, action.clone()).unwrap();
    }
    let events = r.apply("GET", "/api/calendar/events", json!(null)).unwrap();
    assert_eq!(events.as_array().unwrap().len(), 1);
    assert_eq!(events[0]["title"], "Review financial plan");
    r.apply("PUT", path, json!({"status":"undo","rec_key":key}))
        .unwrap();
    assert_eq!(
        r.apply("GET", "/api/calendar/events", json!(null)).unwrap(),
        json!([])
    );
    prefs["finance_enabled"] = json!(false);
    r.apply("PUT", "/api/intelligence/preferences", prefs)
        .unwrap();
    assert_eq!(r.apply("GET", rec, json!(null)).unwrap(), json!([]));
}

#[test]
fn local_wellness_matches_weekdays_only_with_five_valid_pairs() {
    let mut r = repo();
    let mut prefs = r
        .apply("GET", "/api/intelligence/preferences", json!(null))
        .unwrap();
    prefs["wellness_enabled"] = json!(true);
    r.apply("PUT", "/api/intelligence/preferences", prefs)
        .unwrap();
    for offset in (0..14).filter(|i| i % 7 < 5) {
        let date = r.today - chrono::Duration::days(offset);
        r.apply("PUT","/api/health-logs",json!({"logged_on":date,"sleep_hours":if offset<7 {5}else{6},"water_glasses":if offset==0 {0}else{4},"steps":200})).unwrap();
    }
    let evidence = |r: &mut Repository| {
        r.apply("GET", "/api/intelligence/recommendations", json!(null))
            .unwrap()[0]["supporting_data"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    let text = evidence(&mut r);
    assert!(
        text.contains("sleep hours 6 to 5 (5 pairs)")
            && text.contains("steps 200 to 200 (5 pairs)")
    );
    assert!(!text.contains("water glasses"));
    r.apply(
        "POST",
        "/api/wellness/erase",
        json!({"owner":r.owner,"start":r.today,"end":r.today,"category":"Sleep","confirmed":true}),
    )
    .unwrap();
    assert!(!evidence(&mut r).contains("sleep hours 6 to 5"));
}

#[test]
fn archived_reviews_survive_rollover_without_caching_private_totals() {
    let mut r = repo();
    r.today = "2028-03-01".parse().unwrap();
    r.apply(
        "POST",
        "/api/finances/transactions",
        json!({"category":"Work","is_income":true,"occurred_on":"2028-02-29","amount":"17.25"}),
    )
    .unwrap();
    r.apply("PUT", "/api/local/checkpoint", json!(null))
        .unwrap();
    r.today = "2028-04-01".parse().unwrap();
    r.apply("PUT", "/api/local/checkpoint", json!(null))
        .unwrap();
    let index = r.rows["checkpoint|review_dates"].clone();
    assert!(!index.to_string().contains("17.25"));
    r.apply("PUT", "/api/local/checkpoint", json!(null))
        .unwrap();
    assert_eq!(r.rows["checkpoint|review_dates"], index);
    let reflect = yearcraft_shared::planning::PlanChange::Reflect {
        period: "monthly".into(),
        starts_on: "2028-02-01".parse().unwrap(),
        text: "Leap month".into(),
    };
    r.apply("PUT", "/api/day-plan", json!(reflect)).unwrap();
    r.rows.remove("checkpoint|review_dates");
    let data = r.apply("GET", "/api/day-plan", json!(null)).unwrap();
    let old = data["reviews"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["reflection"] == "Leap month")
        .unwrap();
    assert_eq!(old["ends_before"], "2028-03-01");
    assert_eq!(old["details"]["Net recorded flow"], "17.25");
}

#[test]
fn reviews_exclude_breaks_and_late_effort_from_estimation_error() {
    let mut r = repo();
    r.today = "2028-03-01".parse().unwrap();
    let mut tasks = Vec::new();
    for minutes in [25, 20, 60] {
        let task = r
            .apply("POST", "/api/tasks", json!({"title":"Practice"}))
            .unwrap();
        let id = task["id"].as_str().unwrap();
        r.apply(
            "PUT",
            "/api/planning",
            json!({"task":{"id":id,"estimate_minutes":30,"priority":2}}),
        )
        .unwrap();
        let row = r.rows.get_mut(&format!("tasks|{id}")).unwrap();
        row["completed"] = json!(true);
        row["completed_at"] = json!("2028-02-29T12:00:00Z");
        for (mode, n, hour) in [
            ("pomodoro", minutes, 11),
            ("break", 5, 12),
            ("pomodoro", 15, 14),
        ] {
            let session = Uuid::new_v4();
            let end =
                chrono::DateTime::parse_from_rfc3339(&format!("2028-02-29T{hour}:00:00Z")).unwrap();
            let start = end - chrono::Duration::minutes(n);
            r.rows.insert(format!("focus|{session}"),json!({"user_id":r.owner,"task_id":id,"id":session,"mode":mode,"planned_minutes":n,"actual_minutes":n,"today":false,"local_start":start.naive_utc(),"started_at":start,"ended_at":end,"notes":"","interruptions":0}));
        }
        tasks.push(id.to_owned());
    }
    r.apply(
        "PUT",
        "/api/projects",
        json!({"name":"Practice","revision":0,"tasks":tasks,"archived":false}),
    )
    .unwrap();
    let reviews = r
        .apply("GET", "/api/intelligence/history", json!(null))
        .unwrap();
    let month = reviews["reviews"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["period"] == "monthly")
        .unwrap();
    assert_eq!(month["focus_minutes"], 150);
    assert_eq!(month["completed_tasks"], 3);
    assert_eq!(month["details"]["High priority completions"], "3");
    assert_eq!(month["details"]["Projects with completed tasks"], "1");
    // Absolute errors 5, 10, 30. The later 15-minute sessions count only as focus.
    assert_eq!(
        month["details"]["Median absolute estimate error in minutes"],
        "10"
    );
}

#[test]
fn closed_reviews_recompute_after_consent_and_sleep_erasure() {
    let mut r = repo();
    r.today = "2029-01-01".parse().unwrap();
    let path = "/api/intelligence/preferences";
    let mut prefs = r.apply("GET", path, json!(null)).unwrap();
    prefs["wellness_enabled"] = json!(true);
    r.apply("PUT", path, prefs.clone()).unwrap();
    for (day, hours) in [(27, 4), (28, 5), (29, 6), (30, 5), (31, 6)] {
        r.apply("PUT","/api/health-logs",json!({"logged_on":format!("2028-12-{day}"),"sleep_hours":hours,"water_glasses":3,"steps":100})).unwrap();
    }
    for (day, income, amount) in [
        ("2028-12-31", true, "80.15"),
        ("2028-12-31", false, "20.07"),
        ("2029-01-01", false, "99.99"),
    ] {
        r.apply(
            "POST",
            "/api/finances/transactions",
            json!({"category":"Fixture","is_income":income,"occurred_on":day,"amount":amount}),
        )
        .unwrap();
    }
    let reviews = |r: &mut Repository| {
        r.apply("GET", "/api/day-plan", json!(null)).unwrap()["reviews"].clone()
    };
    let data = reviews(&mut r);
    assert_eq!(data.as_array().unwrap().len(), 4);
    for (row, start) in data.as_array().unwrap().iter().zip([
        "2028-12-25",
        "2028-12-01",
        "2028-10-01",
        "2028-01-01",
    ]) {
        assert_eq!(row["starts_on"], start);
        assert_eq!(row["ends_before"], "2029-01-01");
        assert_eq!(row["details"]["Net recorded flow"], "60.08");
        assert_eq!(row["details"]["Nights recorded"], "5");
        assert_eq!(row["details"]["Average sleep hours"], "5.20");
    }
    let recs = r
        .apply("GET", "/api/intelligence/recommendations", json!(null))
        .unwrap();
    let key = &recs
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["category"] == "wellness")
        .unwrap()["key"];
    r.apply(
        "PUT",
        "/api/intelligence/feedback",
        json!({"rec_key":key,"status":"dismissed"}),
    )
    .unwrap();
    let feedback = format!("feedback|{}", key.as_str().unwrap());
    assert!(r.rows.contains_key(&feedback));
    r.apply(
        "PUT",
        "/api/day-plan",
        json!(yearcraft_shared::planning::PlanChange::Reflect {
            period: "weekly".into(),
            starts_on: "2028-12-25".parse().unwrap(),
            text: "Keep private".into()
        }),
    )
    .unwrap();
    let mut withdrawn = Repository {
        rows: r.rows.clone(),
        ..r
    };
    prefs["wellness_enabled"] = json!(false);
    prefs["finance_enabled"] = json!(false);
    withdrawn.apply("PUT", path, prefs).unwrap();
    assert!(!withdrawn.rows.contains_key(&feedback));
    assert_eq!(reviews(&mut withdrawn)[0]["details"], json!({}));
    assert_eq!(reviews(&mut withdrawn)[0]["reflection"], "Keep private");
    r.apply("POST","/api/wellness/erase",json!({"owner":r.owner,"start":"2028-12-31","end":"2028-12-31","category":"Sleep","confirmed":true})).unwrap();
    assert_eq!(r.rows["health|2028-12-31"]["water_glasses"], 3);
    assert!(!r.rows.contains_key(&feedback));
    for row in reviews(&mut r).as_array().unwrap() {
        assert_eq!(row["details"], json!({"Net recorded flow":"60.08"}));
    }
}

#[test]
fn calendar_exports_replay_only_into_a_new_calendar() {
    let mut r = repo();
    let file="BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:garden\nSUMMARY:Class\nDTSTART;TZID=America/New_York:20260301T090000\nDTEND;TZID=America/New_York:20260301T100000\nRRULE:FREQ=WEEKLY;COUNT=2\nEND:VEVENT\nEND:VCALENDAR";
    let import = |r: &mut Repository, file: &str| {
        r.apply(
            "POST",
            "/api/calendar/import",
            json!({"zone":"UTC","file":file}),
        )
    };
    assert_eq!(import(&mut r, file).unwrap(), 2);
    let export = r
        .apply("GET", "/api/calendar/export.ics", json!(null))
        .unwrap();
    let text = export.as_str().unwrap();
    assert!(text.contains("DTSTART:20260301T140000"));
    assert!(text.contains("DTSTART:20260308T130000"));
    let saved = r.rows.clone();
    assert_eq!(import(&mut r, text).unwrap(), 0);
    assert_eq!(import(&mut r, file).unwrap(), 0);
    assert!(import(&mut r, &file.replace("090000", "023000")).is_err());
    assert_eq!(saved, r.rows);
    let mut other = repo();
    assert_eq!(import(&mut other, text).unwrap(), 2);
    assert_eq!(import(&mut other, text).unwrap(), 0);
    other.validate_archive().unwrap();
}

#[test]
fn template_titles_are_unique_and_replay_is_unscheduled() {
    use yearcraft_shared::PlanningChange::{SaveTemplate, UseTemplate};
    let mut r = repo();
    let task = r
        .apply(
            "POST",
            "/api/tasks",
            json!({"title":"Review garden","recurrence":"weekly","due_date":"2028-03-06"}),
        )
        .unwrap();
    assert!(!task["recurrence"].is_null());
    let save = json!(SaveTemplate(
        serde_json::from_value(task["id"].clone()).unwrap()
    ));
    let path = "/api/planning";
    r.apply("PUT", path, save.clone()).unwrap();
    let before = r.rows.clone();
    assert!(r.apply("PUT", path, save).is_err());
    assert_eq!(r.rows, before);
    let plan = r.apply("GET", path, json!(null)).unwrap();
    let template = serde_json::from_value(plan["templates"][0][0].clone()).unwrap();
    r.apply("PUT", path, json!(UseTemplate(template))).unwrap();
    let copy = r
        .rows
        .iter()
        .find(|(key, _)| key.starts_with("tasks|") && !before.contains_key(*key))
        .unwrap()
        .1;
    assert_eq!(copy["title"], task["title"]);
    assert!(copy["recurrence"].is_null() && copy["due_date"].is_null());
    let plan = &r.rows[&format!("plans|{}", copy["id"].as_str().unwrap())];
    assert!(plan["prerequisite"].is_null() && plan["due_date"].is_null());
}

fn repo() -> Repository {
    Repository {
        owner: Uuid::new_v4(),
        today: "2028-02-29".parse().unwrap(),
        rows: Default::default(),
    }
}

#[test]
fn timer_changes_require_current_checkpoint_and_owner() {
    let mut r = repo();
    let path = "/api/local/timer";
    let running = json!({"id":Uuid::new_v4(),"owner":r.owner,"task_id":null,"paused_at":null});
    let mut paused = running.clone();
    paused["paused_at"] = json!(1000);
    r.apply("PUT", path, json!([null, running])).unwrap();
    r.apply("PUT", path, json!([running, paused])).unwrap();
    assert!(r.apply("PUT", path, json!([running, null])).is_err());
    let mut foreign = running.clone();
    foreign["owner"] = json!(Uuid::new_v4());
    assert!(r.apply("PUT", path, json!([paused, foreign])).is_err());
    assert_eq!(r.apply("GET", path, json!(null)).unwrap(), paused);
    r.apply("PUT", path, json!([paused, null])).unwrap();
    assert!(r.apply("PUT", path, json!([paused, running])).is_err());
}
#[test]
fn private_note_history_rejects_foreign_and_stale_edits() {
    let mut r = repo();
    let owner = r.owner;
    let id = Uuid::new_v4();
    let mut n = json!({"id":id,"revision":0,"title":" 読書 ","body":"secret","collection":" shelf ","favorite":false,"pinned":false,"archived":false});
    assert!(r
        .apply("PUT", "/api/notes", json!([Uuid::new_v4(), n]))
        .is_err());
    for i in 0..12 {
        n["revision"] = json!(i);
        n["body"] = json!(format!("private {i}"));
        assert_eq!(
            r.apply("PUT", "/api/notes", json!([owner, n])).unwrap(),
            i + 1
        );
    }
    let before = r.rows.clone();
    n["body"] = json!("stale");
    assert!(r.apply("PUT", "/api/notes", json!([owner, n])).is_err());
    n["revision"] = json!(12);
    n["title"] = json!("  ");
    assert!(r.apply("PUT", "/api/notes", json!([owner, n])).is_err());
    assert_eq!(before, r.rows);
    let history = r
        .apply("GET", &format!("/api/notes/{id}/history"), json!(null))
        .unwrap();
    assert_eq!(history.as_array().unwrap().len(), 10);
    assert_eq!(history[0]["revision"], 11);
    assert_eq!(history[9]["revision"], 2);
    assert_eq!(history[0]["title"], "読書");
    r.validate_archive().unwrap();
}
#[test]
fn learning_links_survive_task_and_calendar_changes_independently() {
    let mut r = repo();
    let id = Uuid::new_v4();
    let mut e = json!({"id":id,"title":"Design office","revision":0,"kind":"Internship","stage":"Interview","note":"Portfolio","due":"2028-03-01"});
    r.apply("PUT", "/api/study", json!({"log":e})).unwrap();
    assert!(!r.rows.keys().any(|k| k.starts_with("events|")));
    e["revision"] = json!(1);
    e["time"] = json!("10:30:00");
    e["stage"] = json!("Follow-up");
    r.apply("PUT", "/api/study", json!({"log":e})).unwrap();
    let before = r.rows.clone();
    e["revision"] = json!(2);
    e["title"] = json!("Different record");
    assert!(r.apply("PUT", "/api/study", json!({"log":e})).is_err());
    assert_eq!(before, r.rows);
    let latest = |r: &mut Repository| {
        r.apply("GET", "/api/study", json!(null)).unwrap()["records"][0]["steps"][0].clone()
    };
    let step = latest(&mut r);
    let task = step["task_id"].as_str().unwrap();
    assert_eq!(r.rows[&format!("tasks|{task}")]["category"], "Internship");
    let event = r.rows[&format!("reminders|{task}")]
        .as_str()
        .unwrap()
        .to_string();
    let event_path = format!("/api/calendar/events/{event}");
    r.apply("PATCH", &event_path, json!(["2028-03-01", "2028-03-02"]))
        .unwrap();
    r.apply("DELETE", &format!("/api/tasks/{task}"), json!(null))
        .unwrap();
    let after = latest(&mut r);
    assert_eq!(after["task_id"], json!(null));
    assert_eq!(after["event_date"], "2028-03-02");
    assert_eq!(after["note"], "Portfolio");
    r.apply("DELETE", &event_path, json!(null)).unwrap();
    assert_eq!(latest(&mut r)["event_date"], json!(null));
    assert!(!r.rows.contains_key(&format!("reminders|{task}")));
    r.validate_archive().unwrap();
}

#[test]
fn vision_cards_reject_network_and_active_images() {
    let mut r = repo();
    for url in [
        "https://example.test/track",
        "http://localhost/private",
        "data:image/svg+xml;base64,PHN2Zz4=",
        "data:image/png;base64,invalid",
    ] {
        assert!(r
            .apply(
                "POST",
                "/api/vision-board",
                json!({"title":"Local","image_url":url})
            )
            .is_err());
    }
    assert!(r.rows.is_empty());
}

#[test]
fn monthly_review_uses_calendar_boundaries_and_preserves_private_edits() {
    let mut r = repo();
    for (day, income, amount) in [
        ("2028-02-01", true, "10.05"),
        ("2028-02-29", false, "3.12"),
        ("2028-03-01", false, "6.00"),
    ] {
        r.apply(
            "POST",
            "/api/finances/transactions",
            json!({"category":"Fixture","amount":amount,"is_income":income,"occurred_on":day}),
        )
        .unwrap();
    }
    let path = "/api/monthly-resets/summary?month_year=";
    assert!(r
        .apply("GET", &format!("{path}2028-13"), json!(null))
        .is_err());
    let summary: yearcraft_shared::MonthlySummary = serde_json::from_value(
        r.apply("GET", &format!("{path}2028-02"), json!(null))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(summary.net_balance, rust_decimal::Decimal::new(693, 2));
    let mut request = json!({"month_year":"2028-02","achievements":"one","challenges":"","lessons":"","next_priorities":""});
    let path = "/api/monthly-resets";
    let first = r.apply("PUT", path, request.clone()).unwrap();
    let address = "reflections|2028-02";
    r.rows.get_mut(address).unwrap()["goal_reflection"] = json!("prior link");
    request["achievements"] = json!("two");
    assert!(r.apply("PUT", path, request.clone()).is_err());
    request["previous"] = first["updated_at"].clone();
    let updated = r.apply("PUT", path, request).unwrap();
    assert_eq!(updated["id"], first["id"]);
    assert_eq!(updated["goal_reflection"], "prior link");
    assert_eq!(
        r.apply("GET", path, json!(null)).unwrap()[0]["achievements"],
        "two"
    );
    r.validate_archive().unwrap();
}

#[test]
fn local_actions_are_atomic_replay_safe_and_guard_undo() {
    for action in ["accepted", "milestone", "event", "deadline", "routine"] {
        let mut r = repo();
        let date = "2028-03-03";
        match action {
            "deadline" => {
                r.apply(
                    "PUT",
                    "/api/cash",
                    json!({"goal":{"id":Uuid::new_v4(),"title":"Bike","due":date,"target":"200"}}),
                )
                .unwrap();
            }
            "event" => {
                r.apply(
                    "POST",
                    "/api/tasks",
                    json!({"title":"Invoice","due_date":"2028-02-12"}),
                )
                .unwrap();
            }
            "routine" => {
                for name in ["One", "Two", "Three"] {
                    r.apply("POST", "/api/habits", json!({"name":name}))
                        .unwrap();
                }
            }
            _ => {
                r.apply(
                    "POST",
                    "/api/goals",
                    json!({"title":"Course","target_date":date}),
                )
                .unwrap();
            }
        }
        let rec = r
            .apply("GET", "/api/intelligence/recommendations", json!(null))
            .unwrap()[0]
            .clone();
        let path = "/api/intelligence/feedback";
        let title = match action {
            "deadline" | "event" => "2028-03-14",
            "routine" => "2",
            _ => "Read chapter",
        };
        let cmd = json!({"rec_key":rec["key"],"status":action,"title":title});
        r.apply("PUT", path, cmd.clone()).unwrap();
        let saved = r.rows.clone();
        r.apply("PUT", path, cmd).unwrap();
        assert_eq!(r.rows, saved);
        let history = r
            .apply("GET", "/api/intelligence/history", json!(null))
            .unwrap();
        assert_eq!(history["history"][0]["reversible"], true);
        let undo = json!({"rec_key":rec["key"],"status":"undo"});
        if action == "accepted" {
            let mut prefs = r
                .apply("GET", "/api/intelligence/preferences", json!(null))
                .unwrap();
            prefs["scheduling_enabled"] = json!(false);
            r.rows.insert("prefs|intelligence".into(), prefs);
            assert!(r.apply("PUT", path, undo.clone()).is_err());
            assert_eq!(
                r.apply("GET", "/api/intelligence/history", json!(null))
                    .unwrap()["history"],
                json!([])
            );
            r.rows = saved.clone();
            let id = history["history"][0]["result_id"].as_str().unwrap();
            r.apply(
                "PATCH",
                &format!("/api/tasks/{id}"),
                json!({"title":"Changed"}),
            )
            .unwrap();
            let edited = r.rows.clone();
            assert!(r.apply("PUT", path, undo.clone()).is_err());
            assert_eq!(edited, r.rows);
            r.rows = saved;
        }
        r.apply("PUT", path, undo.clone()).unwrap();
        let undone = r.rows.clone();
        r.apply("PUT", path, undo).unwrap();
        assert_eq!(r.rows, undone);
        let history = r
            .apply("GET", "/api/intelligence/history", json!(null))
            .unwrap();
        assert_eq!(history["history"][0]["undone"], true);
        let next = r
            .apply("GET", "/api/intelligence/recommendations", json!(null))
            .unwrap();
        assert!(next[0]["key"].is_string());
        assert_ne!(next[0]["key"], rec["key"]);
        r.validate_archive().unwrap();
    }
}
#[test]
fn scenario_counts_shared_work_once_and_keeps_missing_estimates_unknown() {
    let mut r = repo();
    let task = r
        .apply(
            "POST",
            "/api/tasks",
            json!({"title":"Future","due_date":"2028-05-01"}),
        )
        .unwrap();
    let other = r
        .apply("POST", "/api/tasks", json!({"title":"Inbox"}))
        .unwrap();
    let ids = json!([task["id"], other["id"]]);
    r.apply("PUT","/api/planning",json!({"task":{"id":task["id"],"estimate_minutes":45,"priority":1,"due_date":"2028-05-01"}})).unwrap();
    let goal = r
        .apply("POST", "/api/goals", json!({"title":"Read"}))
        .unwrap();
    r.apply(
        "PUT",
        "/api/goal-links",
        json!({"goal":goal["id"],"tasks":ids,"project":""}),
    )
    .unwrap();
    r.apply(
        "PUT",
        "/api/projects",
        json!({"name":"School","revision":0,"tasks":ids,"archived":false}),
    )
    .unwrap();
    let day = r.apply("GET", "/api/day-plan", json!(null)).unwrap();
    assert_eq!(day["workload"], 45);
    let recommendations = r
        .apply("GET", "/api/intelligence/recommendations", json!(null))
        .unwrap();
    let linked = recommendations
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["title"] == "Plan for Read")
        .unwrap();
    let evidence = linked["supporting_data"].as_str().unwrap();
    assert!(
        evidence.contains("45 min still to schedule")
            && evidence.contains("1 including other dated tasks need estimates"),
        "{evidence}"
    );
    assert_eq!(day["unknown"], 1);
    assert_eq!(
        day["targets"],
        json!([["Goal · Read", 45, 1], ["Project · School", 45, 1]])
    );
    let prefs = yearcraft_shared::intelligence::IntelligencePreferences {
        goals_enabled: false,
        ..Default::default()
    };
    r.apply("PUT", "/api/intelligence/preferences", json!(prefs))
        .unwrap();
    assert_eq!(
        r.apply("GET", "/api/day-plan", json!(null)).unwrap()["targets"],
        json!([["Project · School", 45, 1]])
    );
    r.apply(
        "DELETE",
        &format!("/api/tasks/{}", task["id"].as_str().unwrap()),
        json!(null),
    )
    .unwrap();
    r.apply(
        "PUT",
        "/api/intelligence/preferences",
        json!(yearcraft_shared::intelligence::IntelligencePreferences::default()),
    )
    .unwrap();
    let changed = r.apply("GET", "/api/day-plan", json!(null)).unwrap();
    assert_eq!(
        changed["targets"],
        json!([["Goal · Read", 0, 1], ["Project · School", 0, 1]])
    );
    r.validate_archive().unwrap();
}
#[test]
fn savings_pace_uses_issued_amounts_and_original_horizons() {
    let mut r = repo();
    let cash = |r: &mut Repository, v| r.apply("PUT", "/api/cash", v).unwrap();
    cash(
        &mut r,
        json!({"account":{"name":"Bank","balance":"200","reserve":"5"}}),
    );
    let account = r.apply("GET", "/api/cash", json!(null)).unwrap()["accounts"][0]["id"].clone();
    let mut goals = vec![];
    for i in 0..4 {
        let id = Uuid::new_v4();
        let due = if i == 3 { "2028-03-01" } else { "2028-03-30" };
        cash(
            &mut r,
            json!({"goal":{"id":id,"title":format!("Study {i}"),"target":"500","due":due}}),
        );
        cash(
            &mut r,
            json!({"contribution":{"id":Uuid::new_v4(),"goal":id,"account":account,"amount":"10"}}),
        );
        goals.push(id);
    }
    let summary = |r: &mut Repository| {
        r.apply("GET", "/api/intelligence/predictions", json!(null))
            .unwrap()["summaries"][0]
            .clone()
    };
    assert_eq!(summary(&mut r)["pending_count"], 4);
    assert!(summary(&mut r)["mae"].is_null());
    let recs = r
        .apply("GET", "/api/intelligence/recommendations", json!(null))
        .unwrap();
    assert!(recs
        .to_string()
        .contains("Insufficient data to establish a pattern"));
    r.today = "2028-03-15".parse().unwrap();
    for id in &goals[..3] {
        cash(
            &mut r,
            json!({"contribution":{"id":Uuid::new_v4(),"goal":id,"account":account,"amount":"8"}}),
        );
    }
    // 10 saved + 10 per 30 days, projected over 30 days. Actual 18, baseline 10.
    r.today = "2028-04-02".parse().unwrap();
    r.apply("PUT", "/api/local/checkpoint", json!(null))
        .unwrap();
    let result = summary(&mut r);
    assert_eq!(result["category"], "savings");
    assert_eq!(result["evaluated_count"], 3);
    assert_eq!(result["expired_count"], 1);
    for (key, value) in [("bias", 2), ("mae", 2), ("rmse", 2), ("baseline_mae", 8)] {
        let got: rust_decimal::Decimal = serde_json::from_value(result[key].clone()).unwrap();
        assert_eq!(got, rust_decimal::Decimal::from(value));
    }
    r.validate_archive().unwrap();
    let prefs = yearcraft_shared::intelligence::IntelligencePreferences {
        finance_enabled: false,
        ..Default::default()
    };
    r.apply("PUT", "/api/intelligence/preferences", json!(prefs))
        .unwrap();
    assert!(!r.rows.keys().any(|k| k.starts_with("pace|")));
    assert_eq!(
        r.apply("GET", "/api/cash", json!(null)).unwrap()["goals"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}
#[test]
fn monthly_forecasts_score_only_observed_months_and_forget_withdrawn_data() {
    let mut r = repo();
    let mut last_expense = serde_json::Value::Null;
    for month in 1..=9 {
        let day = chrono::NaiveDate::from_ymd_opt(2028, month, 1).unwrap();
        r.today = day;
        r.apply("PUT", "/api/local/checkpoint", json!(null))
            .unwrap();
        if month == 7 {
            let issued = r.rows.clone();
            r.apply("PUT", "/api/local/checkpoint", json!(null))
                .unwrap();
            assert_eq!(issued, r.rows);
        }
        r.today = day.succ_opt().unwrap();
        for (income, amount) in [(true, 150 + month * 10), (false, 100)] {
            last_expense=r.apply("POST","/api/finances/transactions",json!({
                "category":"Fixture","is_income":income,"occurred_on":r.today,"amount":amount.to_string()
            })).unwrap();
        }
    }
    r.today = "2028-11-07".parse().unwrap();
    r.apply("PUT", "/api/local/checkpoint", json!(null))
        .unwrap();
    let scores = |r: &mut Repository| {
        r.apply("GET", "/api/intelligence/predictions", json!(null))
            .unwrap()["summaries"]
            .clone()
    };
    let results = scores(&mut r);
    assert_eq!(results[0]["evaluated_count"], 3);
    // Last-month baseline predicts 110, 120, 130. Observations are 120, 130, 140.
    for (key, expected) in [
        ("mae", 10),
        ("rmse", 10),
        ("bias", -10),
        ("baseline_mae", 10),
    ] {
        let v: rust_decimal::Decimal = serde_json::from_value(results[0][key].clone()).unwrap();
        assert_eq!(v, rust_decimal::Decimal::from(expected));
    }
    assert!(!r.rows.contains_key("predictions|2028-10-01"));
    r.apply(
        "DELETE",
        &format!(
            "/api/finances/transactions/{}",
            last_expense["id"].as_str().unwrap()
        ),
        json!(null),
    )
    .unwrap();
    let corrected = scores(&mut r);
    assert_eq!(corrected[0]["evaluated_count"], 2);
    assert!(corrected[0]["mae"].is_null());
    let prefs = yearcraft_shared::intelligence::IntelligencePreferences {
        finance_enabled: false,
        ..Default::default()
    };
    r.apply("PUT", "/api/intelligence/preferences", json!(prefs))
        .unwrap();
    assert_eq!(scores(&mut r), json!([]));
}

#[test]
fn archive_rejects_malformed_future_and_foreign_records() {
    let mut r = repo();
    r.apply("POST", "/api/habits", json!({"name":"Walk"}))
        .unwrap();
    r.validate_archive().unwrap();
    r.rows.insert("schema|repository".into(), json!(2));
    assert!(r.validate_archive().is_err());
    r.rows.insert("schema|repository".into(), json!(1));
    r.rows.insert("notes|invalid".into(), json!({}));
    assert!(r.validate_archive().is_err());
    r.rows.remove("notes|invalid");
    r.owner = Uuid::new_v4();
    assert!(r.validate_archive().is_err());
}

#[test]
fn private_journal_survives_reopen_and_rejects_stale_edit() {
    let mut r = repo();
    let entry = json!({"entry_date":r.today,"title":"private","content":"secret"});
    r.apply("PUT", "/api/journal", entry.clone()).unwrap();
    r.rows = serde_json::from_slice(&serde_json::to_vec(&r.rows).unwrap()).unwrap();
    assert!(r.apply("PUT", "/api/journal", entry).is_err());
    for (area, n) in [("All", 0), ("Journal", 1)] {
        let hits = r
            .apply("POST", "/api/search", json!({"area":area,"term":"secret"}))
            .unwrap();
        assert_eq!(hits.as_array().unwrap().len(), n);
    }
}

#[test]
fn companion_compare_and_swap_and_selective_erasure() {
    let mut r = repo();
    let settings = json!({"yc_wellness_enabled":"true"});
    r.apply("PUT", "/api/local/companion", json!([{}, settings]))
        .unwrap();
    assert!(r
        .apply("PUT", "/api/local/companion", json!([{}, {}]))
        .is_err());
    let day = "health|2028-02-29";
    r.rows.insert(
        day.into(),
        json!({"logged_on":r.today,"sleep_hours":7,"water_ml":300}),
    );
    let mut erase = json!({"owner":Uuid::new_v4(),"start":r.today,"end":r.today,"category":"Sleep","confirmed":true});
    assert!(r
        .apply("POST", "/api/wellness/erase", erase.clone())
        .is_err());
    assert_eq!(r.rows[day]["sleep_hours"], 7);
    erase["owner"] = json!(r.owner);
    assert_eq!(r.apply("POST", "/api/wellness/erase", erase).unwrap(), 1);
    assert_eq!(r.rows[day]["water_ml"], 300);
    assert!(r.rows[day]["sleep_hours"].is_null());
    assert_eq!(r.rows["companion|settings"], settings);
}

#[test]
fn skip_keeps_quantity_target() {
    let mut r = repo();
    let h = r
        .apply("POST", "/api/habits", json!({"name":"Walk"}))
        .unwrap();
    let id = h["id"].as_str().unwrap();
    r.apply("PUT",&format!("/api/habits/{id}/routine"),json!({"quantity_target":20,"unit":"minutes","routine":"Morning","weekdays":"1234567","target":4,"position":1})).unwrap();
    let log = r
        .apply(
            "PUT",
            &format!("/api/habits/{id}/toggle"),
            json!({"logged_on":r.today,"skipped":true,"completed":false}),
        )
        .unwrap();
    assert_eq!(log["expected_target"], 20);
    assert_eq!(log["completed"], false);
}

#[test]
fn median_can_recover_after_three_baseline_selections() {
    let mut r = repo();
    for (i, net) in [0, 0, 20, 20, 10, 0, 10, 10, 0, 10].into_iter().enumerate() {
        let day = chrono::NaiveDate::from_ymd_opt(2028, i as u32 + 1, 1).unwrap();
        r.today = day;
        r.apply("PUT", "/api/local/checkpoint", json!(null))
            .unwrap();
        r.today = day.succ_opt().unwrap();
        for (income, amount) in [(true, 100 + net), (false, 100)] {
            r.apply("POST","/api/finances/transactions",json!({"category":"Fixture","is_income":income,"occurred_on":r.today,"amount":amount.to_string()})).unwrap();
        }
    }
    // Jul-Sep baseline errors -10, 0, 10. Unselected median errors 0, 0, 10.
    for m in 7..=9 {
        assert_eq!(
            r.rows[&format!("predictions|2028-0{m}-01")]["model"],
            "last-month-v1"
        );
    }
    assert_eq!(r.rows["predictions|2028-10-01"]["model"], "median-3-v1");
    r.today = "2028-11-01".parse().unwrap();
    r.apply("PUT", "/api/local/checkpoint", json!(null))
        .unwrap();
    let data = r
        .apply("GET", "/api/intelligence/predictions", json!(null))
        .unwrap();
    let scores = &data["summaries"][0];
    // October median predicts 10 exactly. Last month predicts 0.
    for (key, expected) in [
        ("mae", "5"),
        ("baseline_mae", "7.5"),
        ("rmse", "7.07"),
        ("bias", "0"),
    ] {
        let value: rust_decimal::Decimal = serde_json::from_value(scores[key].clone()).unwrap();
        assert_eq!(value, expected.parse::<rust_decimal::Decimal>().unwrap());
    }
}
