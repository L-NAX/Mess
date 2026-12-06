# Messenger server

Rust/Axum backend for the VPS. It provides health, registration, login and user search.

## Local setup

1. Create PostgreSQL database and user.
2. Copy `env.example` to `.env` and replace every placeholder.
3. Run the server from this directory:

```sh
cargo run
```

The server listens on `127.0.0.1:8080` by default. Put Caddy or Nginx in front of it for public HTTPS.

## Endpoints

- `GET /health`
- `POST /api/auth/register`
- `POST /api/auth/login`
- `GET /api/users/search?q=alice`
- `POST /api/chats` with `{ "user_id": "<uuid>" }`
- `GET /api/chats`
- `POST /api/chats/:id/messages` with `{ "body": "...", "client_message_id": "<uuid>" }`
- `GET /api/chats/:id/messages?limit=50&offset=0`

Chat and message endpoints require `Authorization: Bearer <jwt>`. The server verifies chat membership on every chat operation. Message `client_message_id` is unique per sender to make retries safe.

## Deploy updated server to VPS

The server-side files that must be deployed are `server/src/main.rs` and, if migrations changed, the complete `server/migrations/` directory. `Cargo.toml` and `Cargo.lock` are also needed when dependencies change.

From the project root, copy the server source to the VPS with SSH (the password is entered interactively):

```sh
scp -r server/src server/migrations server/Cargo.toml server/Cargo.lock USER@31.76.21.152:/opt/mess-app/server/
```

Then SSH to the VPS, build and restart the service:

```sh
ssh USER@31.76.21.152
cd /opt/mess-app/server
cargo build --release
sudo systemctl restart mess-server
curl https://mess-app.duckdns.org/health
```

If the service uses Docker instead:

```sh
cd /opt/mess-app
docker compose build mess-server
 docker compose up -d mess-server
```

The migration in `server/migrations/0001_initial.sql` already contains the required `chats`, `chat_members` and `messages` tables. Because SQLx runs migrations at startup, restart the server after copying them. Do not overwrite the VPS `.env`; keep its `DATABASE_URL` and `JWT_SECRET` private.

Phone verification and WebSocket delivery are not included yet.
