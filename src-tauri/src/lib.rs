mod db;

use db::{Db, Message};
use std::sync::Mutex;
use tauri::Manager;

const VPS_HOST: &str = "127.0.0.1";
const VPS_PORT: u16 = 8080;
const VPS_USERS: &[&str] = &["bob", "charlie", "diana", "eve"];

struct AppState {
    db: Mutex<Db>,
}

#[tauri::command]
fn send_message(
    state: tauri::State<'_, AppState>,
    from_peer: String,
    to_peer: String,
    body: String,
) -> Result<Message, String> {
    let from_peer = from_peer.trim();
    let to_peer = to_peer.trim();
    let body = body.trim();

    if from_peer.is_empty() || to_peer.is_empty() || body.is_empty() {
        return Err("Профили и текст сообщения не должны быть пустыми".to_string());
    }

    let message = Message::new(from_peer, to_peer, body);
    state
        .db
        .lock()
        .map_err(|_| "Не удалось получить доступ к базе данных".to_string())?
        .save(&message)
        .map_err(|error| error.to_string())?;

    Ok(message)
}

#[tauri::command]
fn server_status() -> Result<String, String> {
    Ok(format!("VPS заглушка: {VPS_HOST}:{VPS_PORT}"))
}

#[tauri::command]
fn search_users(query: String) -> Result<Vec<String>, String> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Ok(Vec::new());
    }

    Ok(VPS_USERS
        .iter()
        .filter(|user| user.contains(&query))
        .map(|user| (*user).to_string())
        .collect())
}

#[tauri::command]
fn get_history(
    state: tauri::State<'_, AppState>,
    local_peer: String,
    peer: String,
) -> Result<Vec<Message>, String> {
    state
        .db
        .lock()
        .map_err(|_| "Не удалось получить доступ к базе данных".to_string())?
        .history_between(local_peer.trim(), peer.trim())
        .map_err(|error| error.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let db = Db::open("messages.sqlite").expect("не удалось открыть базу сообщений");

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .manage(AppState { db: Mutex::new(db) })
        .invoke_handler(tauri::generate_handler![
            send_message,
            get_history,
            server_status,
            search_users
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
