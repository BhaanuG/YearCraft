use crate::api;
use leptos::prelude::*;
use yearcraft_shared::{ImportRequest, LedgerRow};

#[component]
pub fn LedgerImport(reload: RwSignal<u32>) -> impl IntoView {
    let csv = RwSignal::new(String::new());
    let preview = RwSignal::new(Vec::<LedgerRow>::new());
    let message = RwSignal::new(String::new());
    let pending = RwSignal::new(false);
    let submit = move |confirm: bool| {
        if pending.get_untracked() {
            return;
        }
        let input = ImportRequest {
            csv: csv.get_untracked(),
            approved: confirm.then(|| preview.get_untracked()),
        };
        pending.set(true);
        api::spawn(async move {
            match api::send_json::<_, Vec<LedgerRow>>("POST", "/api/finances/import", &input).await
            {
                Ok(rows) => {
                    let new = rows.iter().filter(|r| !r.duplicate).count();
                    if confirm {
                        message.set(format!("Added {new} transactions."));
                        csv.set(String::new());
                        preview.set(Vec::new());
                        reload.update(|v| *v += 1);
                    } else {
                        message.set(format!(
                            "{new} new · {} possible duplicates skipped",
                            rows.len() - new
                        ));
                        preview.set(rows);
                    }
                }
                Err(e) => {
                    message.set(e);
                    preview.set(Vec::new())
                }
            }
            pending.set(false)
        })
    };
    view! {
    <details><summary>"Import transactions from CSV"</summary>
    <p>"Paste up to 500 rows with the same currency and column order as Export CSV. Matching dates, categories, amounts, types and descriptions are skipped."</p>
    <label>"CSV including header"<textarea class="yc-input" rows="5" maxlength="262144" placeholder="date,type,category,amount,currency,description" disabled=pending prop:value=csv on:input=move |e|{
     csv.set(event_target_value(&e));preview.set(Vec::new());message.set(String::new())
    }></textarea></label>
    <button class="yc-btn" disabled=move ||pending.get()||csv.with(|s|s.trim().is_empty()) on:click=move |_|submit(false)>"Preview CSV"</button>
    <p role="status">{message}</p>
    <ol style="max-height:18rem;overflow:auto;overflow-wrap:anywhere">{move ||preview.get().into_iter().map(|r|view!{
    <li>{format!("{} · {} · {} · {} · {} · {}",if r.duplicate{"Skip"}else{"Add"},r.date,if r.income{"Income"}else{"Expense"},r.category,r.amount,r.description)}</li>}).collect_view()}</ol>
    <Show when=move ||preview.with(|rows|rows.iter().any(|r|!r.duplicate))>
    <button class="yc-btn yc-btn-primary" disabled=pending on:click=move |_|submit(true)>"Confirm import"</button>
    </Show>
    </details>
    }
}
