//! CLI helpers for AI features: read messages from the store, build `MailForAi`, call the AI
//! features and print structured output to stdout. Exit codes: 0 = success, 1 = error.

use rusty_inbox_ai::features::compose;
use rusty_inbox_ai::features::Lang;
use rusty_inbox_ai::features::read::PhishingEvidence;
use rusty_inbox_ai::features::organize;
use rusty_inbox_ai::features::read;
use rusty_inbox_ai::ChatOutput;
use rusty_inbox_core::store::{MessageRow, Store};
use std::sync::atomic::AtomicBool;

/// Convert a store message row into a `MailForAi` the AI features understand.
fn to_ai(m: MessageRow) -> rusty_inbox_ai::features::MailForAi {
    let mine = vec![m.account.clone()];
    let from_me = mine.iter().any(|a| a.eq_ignore_ascii_case(&m.from_addr));
    let attachments: Vec<String> = m
        .attachments
        .into_iter()
        .filter_map(|(_, name, _, _, _)| Some(name))
        .collect();
    let to_str = m.to.as_str().unwrap_or_default().to_string();
    let cc_str = m.cc.as_str().unwrap_or_default().to_string();
    rusty_inbox_ai::features::MailForAi {
        id: m.id,
        from: m
            .from_name
            .unwrap_or_else(|| m.from_addr.clone()),
        to: to_str,
        cc: cc_str,
        date: m.date_ms.to_string(),
        subject: m.subject,
        body: m.body_text.unwrap_or_default(),
        attachments,
        from_me,
    }
}

/// Get all accounts' emails for the `me` parameter.
fn my_accounts(store: &Store) -> Vec<String> {
    store.accounts().unwrap_or_default().into_iter().map(|a| a.email).collect()
}

/// Print a JSON object to stdout; exit 1 on error.
fn print_json(value: serde_json::Value) {
    println!("{}", serde_json::to_string_pretty(&value).unwrap_or_else(|_| "{}".to_string()));
}

/// Print a plain-text result (with error handling).
fn print_text(text: &str, error: Option<&str>) {
    if let Some(e) = error {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
    print!("{text}");
}

/// Get messages from a thread, converted to `MailForAi`.
fn thread_to_ai(store: &Store, thread_id: i64) -> Result<Vec<rusty_inbox_ai::features::MailForAi>, String> {
    let msgs = store.thread_messages(thread_id).map_err(|e| e.to_string())?;
    Ok(msgs.into_iter().map(to_ai).collect())
}

/// Get unread messages for briefing, converted to `MailForAi`.
fn unread_to_ai(store: &Store) -> Result<Vec<rusty_inbox_ai::features::MailForAi>, String> {
    let threads = store
        .thread_rows(&rusty_inbox_core::store::ListFilter::Inbox { account: None, done: false, category: None, with_done: false }, 100)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for t in threads {
        if t.unseen {
            let msgs = store.thread_messages(t.thread_id).unwrap_or_default();
            out.extend(msgs.into_iter().map(to_ai));
        }
    }
    Ok(out)
}

/// Get messages from a folder for classification.
fn folder_to_ai(store: &Store, folder_id: i64) -> Result<Vec<rusty_inbox_ai::features::MailForAi>, String> {
    let threads = store
        .thread_rows(&rusty_inbox_core::store::ListFilter::Folder(folder_id), 100)
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for t in threads {
        let msgs = store.thread_messages(t.thread_id).unwrap_or_default();
        out.extend(msgs.into_iter().map(to_ai));
    }
    Ok(out)
}

/// Get a single message by ID (returns the MessageRow, not the tuple).
fn message_by_id(store: &Store, id: i64) -> Result<MessageRow, String> {
    store.message(id).map_err(|e| e.to_string())?.map(|(_, m)| m).ok_or("message not found".to_string())
}

/// `--ai-briefing`: generate a daily briefing from unread mail.
pub fn briefing() -> Result<(), String> {
    let store = crate::engine::core().store();
    let unread = unread_to_ai(store)?;
    if unread.is_empty() {
        println!("No unread messages to brief.");
        return Ok(());
    }
    let accounts = my_accounts(store);
    let me_line = format!("The user owns these addresses: {}", accounts.join(", "));
    let lang = crate::ai::lang();
    let req = organize::briefing(&unread, &me_line, &lang);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => {
            match organize::parse_briefing(&text, &unread) {
                Some(briefing) => print_text(&briefing, None),
                None => print_text(&output, Some("Could not parse the briefing")),
            }
        }
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}

/// `--ai-summarize --thread=ID`: summarize a conversation.
pub fn summarize(thread_id: i64) -> Result<(), String> {
    let store = crate::engine::core().store();
    let thread = thread_to_ai(store, thread_id)?;
    if thread.is_empty() {
        print_text("", Some("thread not found"));
        return Ok(());
    }
    let accounts = my_accounts(store);
    let me_line = format!("The user owns these addresses: {}", accounts.join(", "));
    let lang = crate::ai::lang();
    let req = read::summarize_thread(&thread, &me_line, &lang);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => match read::parse_summary(&text) {
            Some(summary) => {
                let action_items = if summary.actions.is_empty() {
                    "  (none)".to_string()
                } else {
                    summary.actions.iter().map(|a| {
                        let mut s = format!("  - {}", a.task);
                        if !a.owner.is_empty() { s.push_str(&format!(" (owner: {})", a.owner)); }
                        if !a.due.is_empty() { s.push_str(&format!(" (due: {})", a.due)); }
                        s
                    }).collect::<Vec<_>>().join("\n")
                };
                print_text(&format!("{}\n\nAction items:\n{action_items}", summary.summary), None)
            }
            None => print_text(&output, Some("Could not parse the summary")),
        },
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}

/// `--ai-phishing --message=ID`: check a message for phishing.
pub fn phishing(message_id: i64) -> Result<(), String> {
    let store = crate::engine::core().store();
    let row = store.message(message_id).map_err(|e| e.to_string())?.map(|(_, m)| m).ok_or("message not found".to_string())?;
    let ai_msg = to_ai(row);
    let lang = crate::ai::lang();
    // Build phishing evidence from the message metadata
    let evidence = PhishingEvidence {
        from: String::new(),
        reply_to: ai_msg.to.clone(),
        return_path: String::new(),
        authentication_results: String::new(),
        links: Vec::new(),
    };
    let req = read::phishing_check(&ai_msg, &evidence, &lang);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => match read::parse_phishing(&text) {
            Some(verdict) => {
                let json = serde_json::json!({
                    "risk": verdict.risk,
                    "reasons": verdict.reasons,
                });
                print_json(json);
            }
            None => print_text(&output, Some("Could not parse the phishing verdict")),
        },
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}

/// `--ai-classify --folder=ID`: classify messages in a folder.
pub fn classify(folder_id: Option<i64>) -> Result<(), String> {
    let store = crate::engine::core().store();
    let messages = match folder_id {
        Some(fid) => folder_to_ai(store, fid)?,
        None => unread_to_ai(store)?,
    };
    if messages.is_empty() {
        println!("No messages to classify.");
        return Ok(());
    }
    let accounts = my_accounts(store);
    let first = accounts.first().cloned().unwrap_or_default();
    let req = organize::classify(&messages, &first);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => {
            let labels = organize::parse_labels(&text, &messages);
            let json: Vec<serde_json::Value> = labels.iter().map(|l| {
                serde_json::json!({
                    "id": l.id,
                    "category": l.category,
                    "needs_reply": l.needs_reply,
                    "priority": l.priority,
                    "reason": l.reason,
                })
            }).collect();
            print_json(serde_json::json!(json));
        }
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}

/// `--ai-search "query"`: convert natural language to a search query.
pub fn search(question: &str) -> Result<(), String> {
    let store = crate::engine::core().store();
    let accounts = my_accounts(store);
    let today = chrono::Utc::now().format("%Y-%m-%d").to_string();
    let req = organize::search_query(question, &today, &accounts);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => match organize::parse_search_query(&text) {
            Some(query) => print_text(&query, None),
            None => print_text("", Some("Could not convert to a search query")),
        },
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}

/// `--ai-smart-replies --thread=ID`: get smart replies for a conversation.
pub fn smart_replies(thread_id: i64) -> Result<(), String> {
    let store = crate::engine::core().store();
    let thread = thread_to_ai(store, thread_id)?;
    if thread.is_empty() {
        print_text("", Some("thread not found"));
        return Ok(());
    }
    let accounts = my_accounts(store);
    let me_line = format!("The user owns these addresses: {}", accounts.join(", "));
    let lang = crate::ai::lang();
    let req = read::smart_replies(&thread, &me_line, &lang);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => {
            let replies = read::parse_smart_replies(&text);
            if replies.is_empty() {
                print_text(&output, Some("Could not parse smart replies"));
            } else {
                print_json(serde_json::json!(replies));
            }
        }
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}

/// `--ai-expects-reply --message=ID`: check if a sent email expects a reply.
pub fn expects_reply(message_id: i64) -> Result<(), String> {
    let store = crate::engine::core().store();
    let msg = message_by_id(store, message_id)?;
    let mail_for_ai = to_ai(msg);
    let lang = crate::ai::lang();
    let req = organize::expects_reply_in(&mail_for_ai, &lang);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => match organize::parse_expects_reply(&text) {
            Some((expects, awaiting)) => {
                let json = serde_json::json!({
                    "expects_reply": expects,
                    "awaiting": awaiting,
                });
                print_json(json);
            }
            None => print_text(&output, Some("Could not parse the result")),
        },
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}

/// `--ai-proofread "text"`: proofread a draft.
pub fn proofread(text: &str) -> Result<(), String> {
    let req = compose::proofread(text);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => print_text(&text, None),
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}

/// `--ai-translate-draft "text" --to=LANGUAGE`: translate a draft.
pub fn translate_draft(text: &str, target: &str) -> Result<(), String> {
    let req = compose::translate(text, target);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => print_text(&text, None),
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}

/// `--ai-subject-ideas --body="text"`: generate subject line ideas.
pub fn subject_ideas(body: &str) -> Result<(), String> {
    let lang = crate::ai::lang();
    let req = compose::subject_ideas(body, &lang);
    let cancel = AtomicBool::new(false);
    let mut output = String::new();
    let result = rusty_inbox_ai::chat(
        &rusty_inbox_ai::Connection::with_base_url(rusty_inbox_ai::ProviderKind::Custom, ""),
        &rusty_inbox_ai::MemorySecrets::default(),
        &req,
        &mut |delta| output.push_str(delta),
        &cancel,
    );
    match result {
        Ok(ChatOutput { text, .. }) => {
            let subjects = compose::parse_subject_ideas(&text);
            if subjects.is_empty() {
                print_text(&output, Some("Could not parse subject ideas"));
            } else {
                print_json(serde_json::json!(subjects));
            }
        }
        Err(e) => print_text("", Some(&format!("AI request failed: {e}"))),
    }
    Ok(())
}
