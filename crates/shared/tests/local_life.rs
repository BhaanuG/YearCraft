use serde_json::json;
use uuid::Uuid;
use yearcraft_shared::local::Repository;

fn repo() -> Repository {
    Repository {
        owner: Uuid::new_v4(),
        today: "2028-02-29".parse().unwrap(),
        rows: Default::default(),
    }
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
