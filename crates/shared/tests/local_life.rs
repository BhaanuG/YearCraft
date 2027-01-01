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
