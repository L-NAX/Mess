use axum::{
    extract::{Path, Query, State},
    http::{header, HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sqlx::{postgres::PgPoolOptions, PgPool};
use std::env;
use tower_http::{cors::CorsLayer, trace::TraceLayer};
use uuid::Uuid;

#[derive(Clone)]
struct AppState {
    db: PgPool,
    jwt_secret: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    sub: Uuid,
    exp: usize,
}

#[derive(Debug, Deserialize)]
struct RegisterRequest {
    username: String,
    display_name: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct LoginRequest {
    username: String,
    password: String,
}

#[derive(Debug, Deserialize)]
struct SearchQuery {
    q: String,
}

#[derive(Debug, Deserialize)]
struct PaginationQuery {
    limit: Option<i64>,
    offset: Option<i64>,
    latest: Option<bool>,
}

#[derive(Debug, Serialize)]
struct UserResponse {
    id: Uuid,
    username: String,
    display_name: String,
}

#[derive(Debug, Serialize)]
struct AuthResponse {
    token: String,
    user: UserResponse,
}

#[derive(Debug, Serialize)]
struct ErrorResponse {
    error: String,
}

#[derive(Debug, Deserialize)]
struct DirectChatRequest {
    user_id: Uuid,
}

#[derive(Debug, Deserialize)]
struct SendMessageRequest {
    body: String,
    client_message_id: Uuid,
}

#[derive(Debug, Serialize)]
struct ChatResponse {
    id: Uuid,
    peer: UserResponse,
    created_at: chrono::DateTime<Utc>,
    last_message_at: Option<chrono::DateTime<Utc>>,
    unread_count: i64,
}

#[derive(Debug, Serialize)]
struct MessageResponse {
    id: Uuid,
    chat_id: Uuid,
    sender_id: Uuid,
    body: String,
    client_message_id: Uuid,
    created_at: chrono::DateTime<Utc>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    let database_url = env::var("DATABASE_URL")?;
    let jwt_secret = env::var("JWT_SECRET")?;
    let bind_address = env::var("BIND_ADDRESS").unwrap_or_else(|_| "127.0.0.1:8080".to_string());

    let db = PgPoolOptions::new()
        .max_connections(10)
        .connect(&database_url)
        .await?;
    let state = AppState { db, jwt_secret };
    let app = Router::new()
        .route("/health", get(health))
        .route("/api/auth/register", post(register))
        .route("/api/auth/login", post(login))
        .route("/api/users/search", get(search_users))
        .route("/api/chats", get(list_chats).post(create_chat))
        .route("/api/chats/direct", post(create_direct_chat))
        .route("/api/chats/:chat_id/read/:message_id", post(mark_read))
        .route("/api/chats/:chat_id/messages", get(get_messages).post(send_server_message))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(&bind_address).await?;
    println!("mess-server listening on {bind_address}");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> &'static str {
    "ok"
}

async fn register(
    State(state): State<AppState>,
    Json(payload): Json<RegisterRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<ErrorResponse>)> {
    let username = payload.username.trim().to_lowercase();
    let display_name = payload.display_name.trim().to_string();

    if !valid_username(&username) || display_name.is_empty() || !valid_password(&payload.password) {
        return Err(error(StatusCode::BAD_REQUEST, "Некорректные данные регистрации"));
    }

    let password_hash = hash_password(&payload.password)
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Не удалось обработать пароль"))?;
    let user = sqlx::query_as::<_, (Uuid, String, String)>(
        "INSERT INTO users (username, display_name, password_hash)
         VALUES ($1, $2, $3)
         RETURNING id, username, display_name",
    )
    .bind(&username)
    .bind(&display_name)
    .bind(password_hash)
    .fetch_one(&state.db)
    .await
    .map_err(|db_error| {
        if db_error.to_string().contains("duplicate key") {
            error(StatusCode::CONFLICT, "Такой username уже занят")
        } else {
            error(StatusCode::INTERNAL_SERVER_ERROR, "Не удалось создать пользователя")
        }
    })?;

    make_auth_response(&state, user).map(Json)
}

async fn login(
    State(state): State<AppState>,
    Json(payload): Json<LoginRequest>,
) -> Result<Json<AuthResponse>, (StatusCode, Json<ErrorResponse>)> {
    let username = payload.username.trim().to_string();
    if !valid_username(&username) {
        return Err(error(StatusCode::BAD_REQUEST, "Некорректный username"));
    }
    let row = sqlx::query_as::<_, (Uuid, String, String, String)>(
        "SELECT id, username, display_name, password_hash FROM users WHERE username = $1",
    )
    .bind(username)
    .fetch_optional(&state.db)
    .await
    .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?
    .ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Неверный username или пароль"))?;

    if !verify_password(&payload.password, &row.3) {
        return Err(error(StatusCode::UNAUTHORIZED, "Неверный username или пароль"));
    }

    make_auth_response(&state, (row.0, row.1, row.2)).map(Json)
}

async fn search_users(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<SearchQuery>,
) -> Result<Json<Vec<UserResponse>>, (StatusCode, Json<ErrorResponse>)> {
    let current_user = authenticated_user(&headers, &state.jwt_secret)?;
    let pattern = format!("%{}%", query.q.trim().to_lowercase());
    let users = sqlx::query_as::<_, (Uuid, String, String)>(
        "SELECT id, username, display_name FROM users
         WHERE id <> $2 AND (username LIKE $1 OR display_name ILIKE $1)
         ORDER BY username LIMIT 20",
    )
    .bind(pattern)
    .bind(current_user)
    .fetch_all(&state.db)
    .await
    .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?
    .into_iter()
    .map(|row| UserResponse { id: row.0, username: row.1, display_name: row.2 })
    .collect();

    Ok(Json(users))
}

async fn create_chat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<DirectChatRequest>,
) -> Result<Json<ChatResponse>, (StatusCode, Json<ErrorResponse>)> {
    create_direct_chat_impl(state, headers, payload).await
}

async fn create_direct_chat(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(payload): Json<DirectChatRequest>,
) -> Result<Json<ChatResponse>, (StatusCode, Json<ErrorResponse>)> {
    create_direct_chat_impl(state, headers, payload).await
}

async fn create_direct_chat_impl(
    state: AppState,
    headers: HeaderMap,
    payload: DirectChatRequest,
) -> Result<Json<ChatResponse>, (StatusCode, Json<ErrorResponse>)> {
    let user_id = authenticated_user(&headers, &state.jwt_secret)?;
    if user_id == payload.user_id {
        return Err(error(StatusCode::BAD_REQUEST, "Нельзя создать чат с собой"));
    }

    let mut transaction = state.db.begin().await.map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;
    let chat_id = sqlx::query_scalar::<_, Uuid>("SELECT id FROM chats WHERE chat_type = 'direct' AND (SELECT count(*) FROM chat_members WHERE chat_id = chats.id) = 2 AND id IN (SELECT chat_id FROM chat_members WHERE user_id = $1) AND id IN (SELECT chat_id FROM chat_members WHERE user_id = $2) LIMIT 1")
        .bind(user_id).bind(payload.user_id).fetch_optional(&mut *transaction).await
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;
    let chat_id = match chat_id {
        Some(id) => id,
        None => {
            let id = sqlx::query_scalar::<_, Uuid>("INSERT INTO chats (chat_type) VALUES ('direct') RETURNING id")
                .fetch_one(&mut *transaction).await.map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;
            sqlx::query("INSERT INTO chat_members (chat_id, user_id) VALUES ($1, $2), ($1, $3)")
                .bind(id).bind(user_id).bind(payload.user_id).execute(&mut *transaction).await
                .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;
            id
        }
    };
    transaction.commit().await.map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;
    let peer = sqlx::query_as::<_, (Uuid, String, String)>("SELECT id, username, display_name FROM users WHERE id = $1")
        .bind(payload.user_id).fetch_one(&state.db).await.map_err(|_| error(StatusCode::NOT_FOUND, "Пользователь не найден"))?;
    let created_at = sqlx::query_scalar::<_, chrono::DateTime<Utc>>("SELECT created_at FROM chats WHERE id = $1")
        .bind(chat_id).fetch_one(&state.db).await
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;
    Ok(Json(ChatResponse { id: chat_id, peer: UserResponse { id: peer.0, username: peer.1, display_name: peer.2 }, created_at, last_message_at: None, unread_count: 0 }))
}

async fn list_chats(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ChatResponse>>, (StatusCode, Json<ErrorResponse>)> {
    let user_id = authenticated_user(&headers, &state.jwt_secret)?;
    let rows = sqlx::query_as::<_, (Uuid, Uuid, String, String, chrono::DateTime<Utc>, Option<chrono::DateTime<Utc>>, i64)>(
        "SELECT c.id, u.id, u.username, u.display_name, c.created_at,
                MAX(m.created_at) AS last_message_at,
                COUNT(m.id) FILTER (WHERE m.sender_id <> $1 AND (
                    mine.last_read_message_id IS NULL OR
                    marker.id IS NULL OR (m.created_at, m.id) > (marker.created_at, marker.id)
                )) AS unread_count
         FROM chats c
         JOIN chat_members mine ON mine.chat_id = c.id AND mine.user_id = $1
         JOIN chat_members other ON other.chat_id = c.id AND other.user_id <> $1
         JOIN users u ON u.id = other.user_id
         LEFT JOIN messages marker ON marker.id = mine.last_read_message_id
         LEFT JOIN messages m ON m.chat_id = c.id AND m.deleted_at IS NULL
         WHERE c.chat_type = 'direct'
         GROUP BY c.id, u.id, u.username, u.display_name, c.created_at, mine.last_read_message_id, marker.id
         ORDER BY COALESCE(MAX(m.created_at), c.created_at) DESC",
    )
    .bind(user_id)
    .fetch_all(&state.db)
    .await
    .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;

    Ok(Json(rows.into_iter().map(|row| ChatResponse {
        id: row.0,
        peer: UserResponse { id: row.1, username: row.2, display_name: row.3 },
        created_at: row.4,
        last_message_at: row.5,
        unread_count: row.6,
    }).collect()))
}

async fn get_messages(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(chat_id): Path<Uuid>,
    Query(pagination): Query<PaginationQuery>,
) -> Result<Json<Vec<MessageResponse>>, (StatusCode, Json<ErrorResponse>)> {
    let user_id = authenticated_user(&headers, &state.jwt_secret)?;
    ensure_member(&state.db, chat_id, user_id).await?;
    let limit = pagination.limit.unwrap_or(50).clamp(1, 100);
    let offset = pagination.offset.unwrap_or(0).max(0);
    let latest = pagination.latest.unwrap_or(false);
    let order = if latest { "DESC" } else { "ASC" };
    let query = format!("SELECT id, sender_id, body_ciphertext, client_message_id, created_at FROM messages WHERE chat_id = $1 AND deleted_at IS NULL ORDER BY created_at {order}, id {order} LIMIT $2 OFFSET $3");
    let mut rows = sqlx::query_as::<_, (Uuid, Uuid, String, Uuid, chrono::DateTime<Utc>)>(&query)
        .bind(chat_id).bind(limit).bind(offset).fetch_all(&state.db).await.map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;
    if latest { rows.reverse(); }

    Ok(Json(rows.into_iter().map(|row| MessageResponse { id: row.0, chat_id, sender_id: row.1, body: row.2, client_message_id: row.3, created_at: row.4 }).collect()))
}

async fn mark_read(State(state): State<AppState>, headers: HeaderMap, Path((chat_id, message_id)): Path<(Uuid, Uuid)>) -> Result<StatusCode, (StatusCode, Json<ErrorResponse>)> {
    let user_id = authenticated_user(&headers, &state.jwt_secret)?;
    ensure_member(&state.db, chat_id, user_id).await?;
    sqlx::query("UPDATE chat_members cm SET last_read_message_id = m.id FROM messages m
        WHERE cm.chat_id = $1 AND cm.user_id = $2 AND m.id = $3 AND m.chat_id = cm.chat_id
        AND NOT EXISTS (SELECT 1 FROM messages prior WHERE prior.id = cm.last_read_message_id
                        AND (prior.created_at, prior.id) >= (m.created_at, m.id))")
        .bind(chat_id).bind(user_id).bind(message_id).execute(&state.db).await
        .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;
    Ok(StatusCode::NO_CONTENT)
}

async fn send_server_message(
    State(state): State<AppState>, headers: HeaderMap, Path(chat_id): Path<Uuid>, Json(payload): Json<SendMessageRequest>,
) -> Result<Json<MessageResponse>, (StatusCode, Json<ErrorResponse>)> {
    let user_id = authenticated_user(&headers, &state.jwt_secret)?;
    ensure_member(&state.db, chat_id, user_id).await?;
    let body = payload.body.trim();
    if !valid_message_body(body) { return Err(error(StatusCode::BAD_REQUEST, "Некорректный текст сообщения")); }
    let row = sqlx::query_as::<_, (Uuid, Uuid, String, Uuid, chrono::DateTime<Utc>)>("INSERT INTO messages (chat_id, sender_id, body_ciphertext, client_message_id) VALUES ($1, $2, $3, $4) RETURNING id, sender_id, body_ciphertext, client_message_id, created_at")
        .bind(chat_id).bind(user_id).bind(body).bind(payload.client_message_id).fetch_one(&state.db).await
        .map_err(|db_error| if db_error.to_string().contains("duplicate") { error(StatusCode::CONFLICT, "Дубликат сообщения") } else { error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных") })?;
    Ok(Json(MessageResponse { id: row.0, chat_id, sender_id: row.1, body: row.2, client_message_id: row.3, created_at: row.4 }))
}

async fn ensure_member(db: &PgPool, chat_id: Uuid, user_id: Uuid) -> Result<(), (StatusCode, Json<ErrorResponse>)> {
    let member = sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT 1 FROM chat_members WHERE chat_id = $1 AND user_id = $2)")
        .bind(chat_id).bind(user_id).fetch_one(db).await.map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Ошибка базы данных"))?;
    if !member { return Err(error(StatusCode::FORBIDDEN, "Нет доступа к чату")); }
    Ok(())
}

fn authenticated_user(headers: &HeaderMap, secret: &str) -> Result<Uuid, (StatusCode, Json<ErrorResponse>)> {
    let value = headers.get(header::AUTHORIZATION).and_then(|value| value.to_str().ok()).unwrap_or("");
    let token = value.strip_prefix("Bearer ").ok_or_else(|| error(StatusCode::UNAUTHORIZED, "Требуется авторизация"))?;
    decode::<Claims>(token, &DecodingKey::from_secret(secret.as_bytes()), &Validation::default())
        .map(|data| data.claims.sub).map_err(|_| error(StatusCode::UNAUTHORIZED, "Недействительная сессия"))
}

fn make_auth_response(
    state: &AppState,
    user: (Uuid, String, String),
) -> Result<AuthResponse, (StatusCode, Json<ErrorResponse>)> {
    let claims = Claims {
        sub: user.0,
        exp: (Utc::now() + Duration::hours(24)).timestamp() as usize,
    };
    let token = encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(state.jwt_secret.as_bytes()),
    )
    .map_err(|_| error(StatusCode::INTERNAL_SERVER_ERROR, "Не удалось создать сессию"))?;

    Ok(AuthResponse {
        token,
        user: UserResponse { id: user.0, username: user.1, display_name: user.2 },
    })
}

fn valid_username(username: &str) -> bool {
    (3..=32).contains(&username.len())
        && username.chars().all(|character| character.is_ascii_alphanumeric() || character == '_' || character == '-')
}

fn valid_password(password: &str) -> bool {
    password.len() >= 8
}

fn valid_message_body(body: &str) -> bool {
    let body = body.trim();
    !body.is_empty() && body.len() <= 4000
}

fn hash_password(password: &str) -> anyhow::Result<String> {
    use argon2::{password_hash::{PasswordHasher, SaltString}, Argon2};
    use rand_core::OsRng;
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|hash| hash.to_string())
        .map_err(|error| anyhow::anyhow!(error.to_string()))
}

fn verify_password(password: &str, hash: &str) -> bool {
    use argon2::{password_hash::{PasswordHash, PasswordVerifier}, Argon2};
    PasswordHash::new(hash)
        .ok()
        .map(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
        .unwrap_or(false)
}

fn error(status: StatusCode, message: &str) -> (StatusCode, Json<ErrorResponse>) {
    (status, Json(ErrorResponse { error: message.to_string() }))
}

impl IntoResponse for ErrorResponse {
    fn into_response(self) -> axum::response::Response {
        Json(self).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};


    #[test]
    fn username_validation_covers_length_and_allowed_characters() {
        assert!(!valid_username("ab"));
        assert!(valid_username("abc"));
        assert!(valid_username(&"a".repeat(32)));
        assert!(!valid_username(&"a".repeat(33)));
        assert!(valid_username("user_name-42"));
        assert!(!valid_username("user.name"));
        assert!(!valid_username("имя"));
    }

    #[test]
    fn password_validation_requires_at_least_eight_characters() {
        assert!(valid_password("12345678"));
        assert!(valid_password("пароль12"));
        assert!(!valid_password("1234567"));
    }

    #[test]
    fn message_validation_rejects_empty_and_messages_over_4000_bytes() {
        assert!(!valid_message_body("   "));
        assert!(valid_message_body("hello"));
        assert!(valid_message_body(&"a".repeat(4000)));
        assert!(!valid_message_body(&"a".repeat(4001)));
    }

    #[test]
    fn argon2_hash_verifies_only_the_original_password() {
        let hash = hash_password("correct horse battery staple").expect("password should hash");
        assert_ne!(hash, "correct horse battery staple");
        assert!(verify_password("correct horse battery staple", &hash));
        assert!(!verify_password("wrong password", &hash));
    }

    #[test]
    fn jwt_is_created_and_verified_with_the_correct_secret() {
        let secret = "unit-test-secret";
        let claims = Claims {
            sub: Uuid::new_v4(),
            exp: (Utc::now() + Duration::hours(1)).timestamp() as usize,
        };
        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .expect("JWT should be created");
        let decoded = decode::<Claims>(
            &token,
            &DecodingKey::from_secret(secret.as_bytes()),
            &Validation::default(),
        )
        .expect("JWT should verify");
        assert_eq!(decoded.claims.sub, claims.sub);
    }

    #[test]
    fn expired_jwt_is_rejected() {
        let secret = "unit-test-secret";
        let claims = Claims {
            sub: Uuid::new_v4(),
            exp: (Utc::now() - Duration::hours(1)).timestamp() as usize,
        };
        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(secret.as_bytes()),
        )
        .expect("JWT should be created");
        assert!(decode::<Claims>(
            &token,
            &DecodingKey::from_secret(secret.as_bytes()),
            &Validation::default(),
        )
        .is_err());
    }

    #[test]
    fn jwt_with_a_foreign_signature_is_rejected() {
        let claims = Claims {
            sub: Uuid::new_v4(),
            exp: (Utc::now() + Duration::hours(1)).timestamp() as usize,
        };
        let token = encode(
            &Header::default(),
            &claims,
            &EncodingKey::from_secret(b"first-secret"),
        )
        .expect("JWT should be created");
        assert!(decode::<Claims>(
            &token,
            &DecodingKey::from_secret(b"different-secret"),
            &Validation::default(),
        )
        .is_err());
    }
}
