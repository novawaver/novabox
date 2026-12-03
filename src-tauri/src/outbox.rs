//! Mail actions take effect on this PC at once, so the window never waits on the network.
//! The mail service is told afterwards, one change at a time in the order they were made, so
//! an action and its undo can't reach it the wrong way round. A change it refuses is rolled
//! back here and reported with a `mail://action-failed` event. One change can cover many
//! conversations of an account: everything selected when the action was taken.

use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};

use crate::commands::{local_change, remote_change, with_db, Change};
use crate::db;
use crate::model::ThreadTarget;

pub enum Job {
    /// A label change already applied locally to these conversations of one account.
    Change {
        account_id: String,
        change: Change,
        items: Vec<Queued>,
    },
    /// Nothing to do but report that every change queued before it has been dealt with.
    Settled(tokio::sync::oneshot::Sender<()>),
}

/// A conversation in a queued change; `before` is each of its messages' labels before it.
pub struct Queued {
    pub thread_id: String,
    pub before: Vec<(String, Vec<String>)>,
}

pub struct Outbox(UnboundedSender<Job>);

pub fn start(app: &AppHandle) -> Outbox {
    let (sender, mut jobs) = unbounded_channel::<Job>();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(job) = jobs.recv().await {
            run(&app, job).await;
        }
    });
    Outbox(sender)
}

pub fn push(app: &AppHandle, job: Job) {
    let _ = app.state::<Outbox>().0.send(job);
}

/// Waits until the changes made so far have reached the mail service (or been refused).
/// Deleting for good goes after this, so mail just moved to Trash is really there.
pub async fn settle(app: &AppHandle) {
    let (done, waiting) = tokio::sync::oneshot::channel();
    push(app, Job::Settled(done));
    let _ = waiting.await;
}

async fn run(app: &AppHandle, job: Job) {
    match job {
        Job::Settled(done) => {
            let _ = done.send(());
        }
        Job::Change { account_id, change, items } => {
            let target = |item: &Queued| ThreadTarget {
                account_id: account_id.clone(),
                thread_id: item.thread_id.clone(),
            };
            let undo = |item: &Queued| {
                let _ = with_db(app, |conn| db::restore_labels(conn, &account_id, &item.before));
            };
            let mut refused: Option<String> = None;
            if crate::imap::uses(app, &account_id) {
                // One visit to the server for the lot. Conversation by conversation, each one
                // would list both folders again, and that listing would put the ones still
                // waiting back where they were.
                let thread_ids = items.iter().map(|item| item.thread_id.clone()).collect();
                match crate::imap::change(app, &account_id, thread_ids, &change).await {
                    Ok(()) => {
                        for item in &items {
                            let _ = local_change(app, &target(item), &change);
                        }
                    }
                    Err(err) => {
                        items.iter().for_each(undo);
                        refused = Some(err);
                    }
                }
            } else {
                for item in &items {
                    match remote_change(app, &target(item), &change).await {
                        // Applying it again undoes a sync that stored Gmail's old labels in the meantime.
                        Ok(()) => {
                            let _ = local_change(app, &target(item), &change);
                        }
                        // The conversation is gone from Gmail; the next sync clears it here too.
                        Err(err) if err.starts_with("gmail_404") => {}
                        Err(err) => {
                            undo(item);
                            refused.get_or_insert(err);
                        }
                    }
                }
            }
            if let Some(err) = refused {
                let service = if crate::imap::uses(app, &account_id) { "The mail server" } else { "Gmail" };
                fail(app, &format!("{service} didn't accept that change, so it was undone. {err}"));
            }
        }
    }
}

fn refreshed(app: &AppHandle) {
    crate::refresh_badge(app);
    let _ = app.emit("mail://updated", json!({}));
}

fn fail(app: &AppHandle, message: &str) {
    refreshed(app);
    let _ = app.emit("mail://action-failed", json!({ "message": message }));
}
