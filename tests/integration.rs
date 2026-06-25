//! Integration tests against a mock Modiva API (wiremock).

use futures::StreamExt;
use modiva::{CreatePost, ExecuteParams, Modiva, ModivaError};
use serde_json::json;
use wiremock::matchers::{header, header_exists, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn client(server: &MockServer) -> Modiva {
    Modiva::builder()
        .api_key("sk_test_123")
        .base_url(server.uri())
        .max_retries(2)
        .build()
        .expect("client builds")
}

#[tokio::test]
async fn sends_bearer_auth_on_every_request() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/connections"))
        .and(header("authorization", "Bearer sk_test_123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "data": [] })))
        .expect(1)
        .mount(&server)
        .await;

    let modiva = client(&server).await;
    let conns = modiva.connections().list().await.expect("ok");
    assert!(conns.is_empty());
}

#[tokio::test]
async fn attaches_idempotency_key_on_create_calls() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/social/posts"))
        .and(header_exists("idempotency-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": {
                "id": "post_1",
                "connectionId": "conn_1",
                "integrationSlug": "instagram",
                "status": "published"
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let modiva = client(&server).await;
    let post = CreatePost::new("conn_1").text("hi");
    let created = modiva.social().posts().create(&post).await.expect("ok");
    assert_eq!(created.id, "post_1");
}

#[tokio::test]
async fn maps_404_to_not_found_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/connections/missing"))
        .respond_with(
            ResponseTemplate::new(404)
                .insert_header("x-request-id", "req_abc")
                .set_body_json(json!({
                    "error": { "code": "NOT_FOUND", "message": "no such connection" }
                })),
        )
        .mount(&server)
        .await;

    let modiva = client(&server).await;
    let err = modiva.connections().get("missing").await.unwrap_err();
    assert!(err.is_not_found());
    assert!(matches!(err, ModivaError::NotFound(_)));
    assert_eq!(err.status(), Some(404));
    assert_eq!(err.code(), Some("NOT_FOUND"));
    assert_eq!(err.request_id(), Some("req_abc"));
}

#[tokio::test]
async fn retries_429_then_succeeds() {
    let server = MockServer::start().await;

    // First response: 429 with a short Retry-After.
    Mock::given(method("GET"))
        .and(path("/api/v1/connections"))
        .respond_with(
            ResponseTemplate::new(429)
                .insert_header("retry-after", "0")
                .set_body_json(json!({
                    "error": { "code": "RATE_LIMITED", "message": "slow down" }
                })),
        )
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;

    // Subsequent response: success.
    Mock::given(method("GET"))
        .and(path("/api/v1/connections"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{
                "id": "conn_1",
                "integrationSlug": "instagram",
                "status": "connected"
            }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let modiva = client(&server).await;
    let conns = modiva.connections().list().await.expect("ok after retry");
    assert_eq!(conns.len(), 1);
    assert_eq!(conns[0].id, "conn_1");
}

#[tokio::test]
async fn does_not_retry_on_400() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/v1/connections"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({
            "error": { "code": "BAD_REQUEST", "message": "nope" }
        })))
        .expect(1) // exactly once — no retries on 4xx (except 429)
        .mount(&server)
        .await;

    let modiva = client(&server).await;
    let err = modiva.connections().list().await.unwrap_err();
    assert!(matches!(err, ModivaError::BadRequest(_)));
}

#[tokio::test]
async fn auto_pager_walks_every_page() {
    let server = MockServer::start().await;

    Mock::given(method("GET"))
        .and(path("/api/v1/social/posts"))
        .and(query_param("page", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{ "id": "p1", "connectionId": "c", "integrationSlug": "x", "status": "published" }],
            "meta": { "page": 1, "pageSize": 1, "total": 2, "totalPages": 2 }
        })))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/v1/social/posts"))
        .and(query_param("page", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": [{ "id": "p2", "connectionId": "c", "integrationSlug": "x", "status": "published" }],
            "meta": { "page": 2, "pageSize": 1, "total": 2, "totalPages": 2 }
        })))
        .mount(&server)
        .await;

    let modiva = client(&server).await;
    let ids: Vec<String> = modiva
        .social()
        .posts()
        .list_all()
        .map(|r| r.unwrap().id)
        .collect()
        .await;
    assert_eq!(ids, vec!["p1", "p2"]);
}

#[tokio::test]
async fn executes_a_tool() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/v1/tools/instagram/get_profile"))
        .and(header_exists("idempotency-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": { "success": true, "data": { "followers": 42 } }
        })))
        .mount(&server)
        .await;

    let modiva = client(&server).await;
    let result = modiva
        .tools()
        .execute(
            "instagram",
            "get_profile",
            ExecuteParams::new().connection_id("conn_1"),
        )
        .await
        .expect("ok");
    assert!(result.success);
}

#[tokio::test]
async fn missing_api_key_errors() {
    // Ensure no ambient env var leaks into this test.
    std::env::remove_var("MODIVA_API_KEY");
    let err = Modiva::builder().build().unwrap_err();
    assert!(matches!(err, ModivaError::MissingApiKey));
}
