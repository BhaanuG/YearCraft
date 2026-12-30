-- Literal matching, no query text in URLs. Journal bodies require explicit scope.
WITH records(area,label,details,link,extra) AS (
 SELECT 'Tasks',title,concat_ws(' · ',CASE WHEN completed THEN 'Completed' ELSE 'Open' END,due_date),'/Today.rs',concat_ws(' ',notes,category,array_to_string(tags,' ')) FROM tasks WHERE user_id=$1
 UNION ALL SELECT 'Projects',name,CASE WHEN archived THEN 'Archived' ELSE 'Project' END,'/Goals.rs',NULL FROM projects WHERE user_id=$1
 UNION ALL SELECT 'Goals',title,concat_ws(' · ',category,target_date),'/Goals/'||id,description FROM goals WHERE user_id=$1
 UNION ALL SELECT 'Events',title,concat_ws(' · ',event_date,start_time),'/Calendar.rs',description FROM calendar_events WHERE user_id=$1
 UNION ALL SELECT 'Habits',name,target_per_week||' per week','/Today.rs',NULL FROM habits WHERE user_id=$1 AND active
 UNION ALL SELECT 'Books',title,concat_ws(' · ',nullif(author,''),page||' / '||pages),'/Library.rs',author FROM reading_books WHERE user_id=$1
 UNION ALL SELECT 'Finances',category,concat_ws(' · ',occurred_on,CASE WHEN is_income THEN 'Income' ELSE 'Expense' END,amount),'/Finances.rs',description FROM transactions WHERE user_id=$1
 UNION ALL SELECT 'Journal',coalesce(nullif(title,''),'Daily journal'),entry_date::text,'/Today.rs',content FROM journal_entries WHERE user_id=$1 AND $2='Journal'
)
SELECT area,label,details,link FROM records
WHERE ($2='All' OR area=$2)
 AND (strpos(lower(label),lower($3))>0 OR strpos(lower(extra),lower($3))>0 OR strpos(lower(details),lower($3))>0)
ORDER BY lower(label)=lower($3) DESC,area,label,details DESC LIMIT 51
