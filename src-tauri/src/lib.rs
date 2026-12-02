use std::collections::{HashMap, HashSet};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager, WindowEvent};

mod auth;
mod backup;
mod badge;
mod commands;
mod db;
mod files;
mod gmail;
mod imap;
mod later;
mod mime_build;
mod model;
mod outbox;
mod parse;
mod popup;
mod secrets;
mod settings;
mod sync;
mod toast;
mod updater;
mod util;

pub(crate) struct AppState {
    pub db: Mutex<rusqlite::Connection>,
    pub http: reqwest::Client,
    pub tokens: Mutex<HashMap<String, auth::CachedToken>>,
    /// Connections and inbox state of the accounts reached over IMAP.
    pub imap: imap::State,
    pub data_dir: std::path::PathBuf,
    pub syncing_accounts: Mutex<HashSet<String>>,
    /// When each account's labels were last compared with Gmail's lists.
    pub label_checks: Mutex<HashMap<String, std::time::Instant>>,
    pub sync_all_running: AtomicBool,
    /// Set while an older mailbox gets its list indexes; the database is busy until it clears.
    pub preparing: AtomicBool,
    pub close_to_tray: AtomicBool,
    /// Accounts whose notifications are paused, kept here so counting unread mail for the
    /// badge does not read the settings file each time.
    pub muted: Mutex<HashSet<String>>,
    /// The unread count now drawn on the taskbar button and tray icon.
    pub badge_shown: std::sync::atomic::AtomicI64,
    pub due_running: AtomicBool,
    pub sign_in_cancel: Arc<AtomicBool>,
}

pub fn refresh_badge(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    let counts = state.db.lock().ok().and_then(|db| db::unread_counts(&db).ok()).unwrap_or_default();
    // An account with notifications paused keeps its unread mail to itself.
    let unread: i64 = match state.muted.lock() {
        Ok(muted) => counts.iter().filter(|(account_id, _)| !muted.contains(*account_id)).map(|(_, count)| *count).sum(),
        Err(_) => counts.values().sum(),
    };
    if let Some(window) = app.get_webview_window("main") {
        let title = if unread > 0 {
            format!("Novabox ({unread})")
        } else {
            "Novabox".into()
        };
        let _ = window.set_title(&title);
    }
    if let Some(tray) = app.tray_by_id("novabox") {
        let tip = if unread > 0 {
            format!("Novabox — {unread} unread")
        } else {
            "Novabox".into()
        };
        let _ = tray.set_tooltip(Some(tip));
    }
    badge::show(app, unread, false);
}

pub(crate) fn reveal(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    // The taskbar button is new each time the window comes back from the tray.
    let unread = app.state::<AppState>().badge_shown.load(std::sync::atomic::Ordering::Relaxed);
    badge::show(app, unread, true);
}

fn setup_tray(app: &tauri::App) -> bool {
    let Some(icon) = app.default_window_icon().cloned() else {
        eprintln!("Novabox: no window icon, so the tray icon is disabled.");
        return false;
    };
    let show = match MenuItem::with_id(app, "show", "Open Novabox", true, None::<&str>) {
        Ok(item) => item,
        Err(err) => {
            eprintln!("Novabox tray: {err}");
            return false;
        }
    };
    let sync_item = match MenuItem::with_id(app, "sync", "Sync now", true, None::<&str>) {
        Ok(item) => item,
        Err(err) => {
            eprintln!("Novabox tray: {err}");
            return false;
        }
    };
    let quit = match MenuItem::with_id(app, "quit", "Quit Novabox", true, None::<&str>) {
        Ok(item) => item,
        Err(err) => {
            eprintln!("Novabox tray: {err}");
            return false;
        }
    };
    let menu = match Menu::with_items(app, &[&show, &sync_item, &quit]) {
        Ok(menu) => menu,
        Err(err) => {
            eprintln!("Novabox tray: {err}");
            return false;
        }
    };
    let built = TrayIconBuilder::with_id("novabox")
        .tooltip("Novabox")
        .icon(icon)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => reveal(app),
            "sync" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = sync::sync_all(&app).await;
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                reveal(tray.app_handle());
            }
        })
        .build(app);
    match built {
        Ok(_) => true,
        Err(err) => {
            eprintln!("Novabox tray: {err}");
            false
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(popup::PopupState::default())
        .manage(updater::UpdateState::default())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            toast::register(&app.config().identifier, &dir);
            let db = db::open(&dir.join("novabox.db"))?;
            let muted: HashSet<String> = settings::load(&dir)
                .map(|saved| saved.muted_accounts.into_iter().collect())
                .unwrap_or_default();
            let prepare = db::needs_list_indexes(&db);
            let http = reqwest::Client::builder()
                .user_agent("Novabox/0.1")
                .timeout(Duration::from_secs(120))
                // Google's front end rejects HTTP/2 posts that omit Content-Length.
                .http1_only()
                .build()
                .map_err(|err| std::io::Error::other(err.to_string()))?;
            app.manage(AppState {
                db: Mutex::new(db),
                http,
                tokens: Mutex::new(HashMap::new()),
                imap: imap::State::default(),
                data_dir: dir,
                syncing_accounts: Mutex::new(HashSet::new()),
                label_checks: Mutex::new(HashMap::new()),
                sync_all_running: AtomicBool::new(false),
                preparing: AtomicBool::new(prepare),
                close_to_tray: AtomicBool::new(false),
                muted: Mutex::new(muted),
                badge_shown: std::sync::atomic::AtomicI64::new(0),
                due_running: AtomicBool::new(false),
                sign_in_cancel: Arc::new(AtomicBool::new(false)),
            });
            if prepare {
                // Done here, with the window already up, because it can take a minute for a
                // large mailbox. Everything that needs the database waits on its lock meanwhile.
                let handle = app.handle().clone();
                std::thread::spawn(move || {
                    let state = handle.state::<AppState>();
                    match state.db.lock() {
                        Ok(db) => {
                            if let Err(err) = db::build_list_indexes(&db) {
                                eprintln!("Novabox: {err}");
                            }
                        }
                        Err(err) => eprintln!("Novabox: {err}"),
                    }
                    state.preparing.store(false, std::sync::atomic::Ordering::Relaxed);
                    let _ = handle.emit("mail://updated", serde_json::json!({}));
                });
            }
            let outbox = outbox::start(app.handle());
            app.manage(outbox);
            updater::start_background_checks(app.handle().clone());
            if setup_tray(app) {
                app.state::<AppState>()
                    .close_to_tray
                    .store(true, std::sync::atomic::Ordering::Relaxed);
            }
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let startup = handle.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = later::release_due(&startup).await;
                    let _ = sync::sync_all(&startup).await;
                });
                std::thread::sleep(Duration::from_secs(6));
                // Every 10s: a cheap check for new mail. Every 2 min: the full sync
                // (labels, older mail, spam/trash, drafts).
                let mut ticks = 0u32;
                loop {
                    ticks += 1;
                    let handle = handle.clone();
                    let full_sync_due = ticks % 12 == 0;
                    tauri::async_runtime::spawn(async move {
                        let _ = later::release_due(&handle).await;
                        if full_sync_due {
                            let _ = sync::sync_all(&handle).await;
                        } else {
                            sync::check_new_mail(&handle).await;
                        }
                    });
                    std::thread::sleep(Duration::from_secs(10));
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == popup::LABEL {
                // The pop-up really closes; it is not sent to the tray.
                if let WindowEvent::Destroyed = event {
                    popup::on_destroyed(window.app_handle());
                }
                return;
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                let hide = window
                    .try_state::<AppState>()
                    .map(|state| state.close_to_tray.load(std::sync::atomic::Ordering::Relaxed))
                    .unwrap_or(false);
                if hide {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::settings_get,
            commands::settings_save,
            commands::mailbox_query,
            commands::thread_get,
            commands::sign_in,
            commands::sign_in_password,
            commands::sign_in_cancel,
            commands::account_remove,
            commands::account_set_signature,
            commands::threads_modify,
            commands::threads_delete,
            commands::trash_empty,
            commands::local_label_save,
            commands::local_label_delete,
            commands::local_label_assign,
            commands::mail_send,
            commands::draft_save,
            commands::draft_delete,
            commands::remote_search,
            commands::sync_now,
            commands::check_connection,
            commands::attachment_get,
            commands::attachment_save,
            commands::threads_snooze,
            commands::threads_unsnooze,
            commands::mail_schedule,
            commands::schedule_cancel,
            commands::schedule_send_now,
            commands::templates_list,
            commands::template_save,
            commands::template_delete,
            toast::notify_show,
            backup::backup_export,
            backup::backup_import,
            popup::popup_push,
            popup::popup_list,
            popup::popup_layout,
            popup::popup_dismiss,
            popup::popup_open,
            updater::update_check,
            updater::update_install
        ])
        .run(tauri::generate_context!())
        .expect("error while running Novabox");
}
