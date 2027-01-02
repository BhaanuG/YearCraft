use serde_json::{json, Value};
use uuid::Uuid;
use yearcraft_shared::local::Repository;
fn empty() -> Repository {
    Repository {
        owner: Uuid::new_v4(),
        today: "2028-02-01".parse().unwrap(),
        rows: Default::default(),
    }
}
fn cash(r: &mut Repository, v: Value) {
    r.apply("PUT", "/api/cash", v).unwrap();
}
#[test]
fn account_moves_are_exact_atomic_and_idempotent() {
    let mut r = empty();
    cash(
        &mut r,
        json!({"account":{"name":"Bank","balance":"120.10","reserve":"10"}}),
    );
    let source = r.apply("GET", "/api/cash", Value::Null).unwrap()["accounts"][0]["id"].clone();
    cash(&mut r, json!({"debt":{"name":"Loan","outstanding":"100"}}));
    let book = r.apply("GET", "/api/cash", Value::Null).unwrap();
    let mut movement = json!({"move":{"id":Uuid::new_v4(),"source":source,"amount":"100.01","debt":book["debts"][0]["id"]}});
    let before = r.rows.clone();
    assert!(r.apply("PUT", "/api/cash", movement.clone()).is_err());
    assert_eq!(r.rows, before);
    movement["move"]["amount"] = json!("99.99");
    cash(&mut r, movement.clone());
    cash(&mut r, movement);
    let after = r.apply("GET", "/api/cash", Value::Null).unwrap();
    assert_eq!(after["debts"][0]["outstanding"], "0.01");
    assert_eq!(after["tracked_net"], book["tracked_net"]);
    assert_eq!(after["recent"].as_array().unwrap().len(), 1);
    assert!(r
        .apply(
            "PUT",
            "/api/preferences/locale",
            json!({"currency":"EUR","planning_year":2028})
        )
        .is_err());
}
#[test]
fn cash_edits_preserve_identity_and_monthly_limits() {
    let mut r = empty();
    r.today = "2028-02-29".parse().unwrap();
    for amount in ["25.00", "50.01"] {
        cash(
            &mut r,
            json!({"account":{"name":"Cash","balance":amount,"reserve":"5"}}),
        );
        cash(&mut r, json!({"debt":{"name":"Loan","outstanding":amount}}));
        cash(
            &mut r,
            json!({"rule":{"name":"Pass","amount":amount,"kind":"bill","due":"2028-03-01","monthly":true}}),
        );
        cash(
            &mut r,
            json!({"budget":{"category":"Books","limit":amount}}),
        );
    }
    let book = r.apply("GET", "/api/cash", json!(null)).unwrap();
    for (key, field) in [
        ("accounts", "balance"),
        ("debts", "outstanding"),
        ("rules", "amount"),
        ("budgets", "limit_amount"),
    ] {
        assert_eq!(book[key].as_array().unwrap().len(), 1);
        assert_eq!(book[key][0][field], "50.01");
    }
    let goal = Uuid::new_v4();
    let create = json!({"goal":{"title":"Study","target":"80","due":"2028-03-31","id":goal}});
    cash(&mut r, create.clone());
    let transfer = json!({"contribution":{"goal":goal,"id":Uuid::new_v4(),"account":book["accounts"][0]["id"],"amount":"20.01"}});
    cash(&mut r, transfer.clone());
    cash(&mut r, transfer);
    cash(&mut r, create.clone());
    let before = r.rows.clone();
    let mut changed = create;
    changed["goal"]["target"] = json!("10");
    assert!(r.apply("PUT", "/api/cash", changed).is_err());
    assert_eq!(before, r.rows);
    r.today = "2028-03-01".parse().unwrap();
    let march = r.apply("GET", "/api/cash", json!(null)).unwrap();
    assert_eq!(march["budgets"], json!([]));
    assert_eq!(march["goals"][0]["current_amount"], "20.01");
    assert_eq!(march["accounts"][0]["balance"], "30.00");
    for snapshot in [&book, &march] {
        let net: rust_decimal::Decimal =
            serde_json::from_value(snapshot["tracked_net"].clone()).unwrap();
        assert_eq!(net, rust_decimal::Decimal::ZERO);
    }
    r.validate_archive().unwrap();
}
#[test]
fn recurrence_and_bulk_rollback() {
    let mut r = empty();
    let t = r
        .apply(
            "POST",
            "/api/tasks",
            json!({"title":"Month close","due_date":"2028-01-31","recurrence":"month_end"}),
        )
        .unwrap();
    let path = format!("/api/tasks/{}", t["id"].as_str().unwrap());
    for completed in [true, false, true] {
        r.apply("PATCH", &path, json!({"completed":completed}))
            .unwrap();
    }
    let tasks = r.apply("GET", "/api/tasks", Value::Null).unwrap();
    assert_eq!(tasks.as_array().unwrap().len(), 2);
    assert_eq!(tasks[0]["due_date"], "2028-02-29");
    let open = &tasks[0]["id"];
    let planning = r.apply("GET", "/api/planning", Value::Null).unwrap();
    assert_eq!(planning["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(&planning["tasks"][0]["id"], open);
    let ids = json!([open, t["id"]]);
    r.apply("PUT","/api/planning",json!({"organize":{"ids":ids,"edit":{"tags":[" Garden ","garden","APPLE","書".repeat(32)]}}})).unwrap();
    for task in r
        .apply("GET", "/api/tasks", Value::Null)
        .unwrap()
        .as_array()
        .unwrap()
    {
        assert_eq!(task["tags"], json!(["apple", "garden", "書".repeat(32)]));
    }
    let before = r.rows.clone();
    for change in [
        json!({"ids":[open,open],"edit":{"priority":2}}),
        json!({"ids":ids,"edit":"stop_repeating"}),
        json!({"ids":ids,"edit":{"tags":["a".repeat(33)]}}),
        json!({"ids":ids,"edit":{"category":"a".repeat(61)}}),
    ] {
        assert!(r
            .apply("PUT", "/api/planning", json!({"organize":change}))
            .is_err());
        assert_eq!(before, r.rows);
    }
    let plan = r.rows[&format!("plans|{}", t["id"].as_str().unwrap())].clone();
    assert!(r
        .apply("PUT", "/api/planning", json!({"task":plan}))
        .is_err());
    assert!(r
        .apply(
            "PUT",
            "/api/planning",
            json!({"organize":{"ids":[t["id"],tasks[0]["id"]],"edit":{"parent":tasks[0]["id"]}}})
        )
        .is_err());
    assert_eq!(before, r.rows);
}
#[test]
fn csv_preview_and_repeat() {
    let mut r = empty();
    let csv="date,type,category,amount,currency,description\n2028-02-01,expense,Books,12.34,INR,\"One, two\"\n";
    let preview = r
        .apply("POST", "/api/finances/import", json!({"csv":csv}))
        .unwrap();
    assert!(r.rows.is_empty());
    let approval = json!({"csv":csv,"approved":preview});
    r.apply("POST", "/api/finances/import", approval.clone())
        .unwrap();
    assert!(r.apply("POST", "/api/finances/import", approval).is_err());
    let output = r
        .apply("GET", "/api/finances/export.csv", Value::Null)
        .unwrap();
    assert_eq!(output.as_str().unwrap().replace("\r\n", "\n"), csv);
}
