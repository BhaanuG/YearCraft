#!/usr/bin/env bash
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && ${PG_CONTAINER:-} =~ ^[a-f0-9]{64}$ ]]
pg() { docker exec -i "$PG_CONTAINER" "$@"; }
pg createdb -U postgres upgrade
pg createdb -U postgres restored
apply_sql() { pg psql -Xq -v ON_ERROR_STOP=1 -U postgres upgrade; }
for f in migrations/*.sql; do
  if [[ $f == migrations/20270101000022_* ]]; then
    apply_sql <<'SQL'
INSERT INTO users(email,password_hash) VALUES ('upgrade@example.test','disabled');
INSERT INTO user_preferences(user_id,display_name) SELECT id,'Test Reader' FROM users;
INSERT INTO tasks(user_id,title,estimate_minutes,due_date) SELECT id,'Read',35,'2028-02-29' FROM users;
INSERT INTO cash_accounts(user_id,name,balance,reserve) SELECT id,'Cash',1234.56,20 FROM users;
INSERT INTO health_logs(user_id,logged_on,sleep_hours) SELECT id,'2028-02-29',7.25 FROM users;
SQL
  fi
  apply_sql < "$f"
done
pg pg_dump -U postgres -Fc upgrade | pg pg_restore -U postgres --exit-on-error -d restored
for db in upgrade restored; do
  result=$(pg psql -XAt -U postgres "$db" -c "SELECT count(*) FROM users u JOIN tasks t ON t.user_id=u.id JOIN cash_accounts a ON a.user_id=u.id JOIN health_logs h ON h.user_id=u.id JOIN user_preferences p ON p.user_id=u.id WHERE p.display_name='Test Reader' AND t.title='Read' AND t.estimate_minutes=35 AND t.due_date=h.logged_on AND h.sleep_hours=7.25 AND a.balance=1234.56 AND a.reserve=20 AND cardinality(p.hidden_home)=0")
  [[ $result == 1 ]]
  echo "$db preserved synthetic records"
done
