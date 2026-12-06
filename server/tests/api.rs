//! API integration-test contract.
//!
//! These tests require a running test server and PostgreSQL database. The current
//! server exposes its router only from the binary entry point, so the integration
//! suite is ignored until an application-builder API is exported without changing
//! runtime behavior.

#[tokio::test]
#[ignore = "requires a configured PostgreSQL test database and an exported test application builder"]
async fn register_user() {
    todo!("Build the test application and issue POST /api/auth/register");
}

#[tokio::test]
#[ignore = "requires a configured PostgreSQL test database and an exported test application builder"]
async fn duplicate_username_is_rejected() {
    todo!("Register the same username twice and expect HTTP 409");
}

#[tokio::test]
#[ignore = "requires a configured PostgreSQL test database and an exported test application builder"]
async fn wrong_password_is_rejected() {
    todo!("Register a user, log in with a wrong password and expect HTTP 401");
}

#[tokio::test]
#[ignore = "requires a configured PostgreSQL test database and an exported test application builder"]
async fn chats_require_authentication() {
    todo!("Request GET /api/chats without a token and expect HTTP 401");
}

#[tokio::test]
#[ignore = "requires a configured PostgreSQL test database and an exported test application builder"]
async fn direct_chat_can_be_created() {
    todo!("Create a direct chat and expect HTTP 200");
}

#[tokio::test]
#[ignore = "requires a configured PostgreSQL test database and an exported test application builder"]
async fn direct_chat_with_self_is_rejected() {
    todo!("Create a chat with the authenticated user's own UUID and expect HTTP 400");
}

#[tokio::test]
#[ignore = "requires a configured PostgreSQL test database and an exported test application builder"]
async fn message_can_be_sent_and_duplicate_is_rejected() {
    todo!("Send a message, repeat client_message_id and expect HTTP 409");
}

#[tokio::test]
#[ignore = "requires a configured PostgreSQL test database and an exported test application builder"]
async fn foreign_chat_is_forbidden() {
    todo!("Read another user's chat and expect HTTP 403");
}
