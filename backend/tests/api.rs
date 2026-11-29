use axum::{
    body::Body,
    http::{header, Request, StatusCode},
    Router,
};
use dating_sim_backend::{app, config::Config, AppState};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use sqlx::PgPool;
use tower::ServiceExt;

fn test_app(pool: PgPool) -> Router {
    let config = Config {
        database_url: String::new(),
        bind_addr: String::new(),
        jwt_secret: "test-secret-test-secret-test-secret-123".into(),
        cookie_secure: false,
    };
    app(AppState::new(pool, config))
}

async fn call(app: &Router, method: &str, uri: &str, cookie: Option<&str>, body: Option<Value>) -> (StatusCode, Option<String>, Value) {
    let mut req = Request::builder().method(method).uri(uri);
    if let Some(c) = cookie {
        req = req.header(header::COOKIE, c);
    }
    let body = match body {
        Some(b) => {
            req = req.header(header::CONTENT_TYPE, "application/json");
            Body::from(b.to_string())
        }
        None => Body::empty(),
    };
    let res = app.clone().oneshot(req.body(body).unwrap()).await.unwrap();
    let status = res.status();
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .map(|v| v.to_str().unwrap().split(';').next().unwrap().to_string());
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let json = if bytes.is_empty() { Value::Null } else { serde_json::from_slice(&bytes).unwrap() };
    (status, set_cookie, json)
}

async fn register(app: &Router, email: &str, name: &str) -> String {
    let (status, cookie, _) = call(
        app,
        "POST",
        "/api/auth/register",
        None,
        Some(json!({ "email": email, "password": "password123", "display_name": name })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    cookie.expect("session cookie")
}

#[sqlx::test]
async fn register_login_and_me(pool: PgPool) {
    let app = test_app(pool);
    let cookie = register(&app, "An@Example.com", "An").await;

    let (status, _, me) = call(&app, "GET", "/api/me", Some(&cookie), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["user"]["email"], "an@example.com");
    assert!(me["couple"].is_null());

    // Duplicate email (case-insensitive) is rejected.
    let (status, _, _) = call(&app, "POST", "/api/auth/register", None,
        Some(json!({ "email": "an@example.com", "password": "password123", "display_name": "X" }))).await;
    assert_eq!(status, StatusCode::CONFLICT);

    let (status, _, _) = call(&app, "POST", "/api/auth/login", None,
        Some(json!({ "email": "an@example.com", "password": "wrong-pass" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, cookie2, _) = call(&app, "POST", "/api/auth/login", None,
        Some(json!({ "email": "AN@example.com", "password": "password123" }))).await;
    assert_eq!(status, StatusCode::OK);
    assert!(cookie2.is_some());

    let (status, _, _) = call(&app, "GET", "/api/me", None, None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = call(&app, "GET", "/api/me", Some("ds_session=garbage"), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[sqlx::test]
async fn pairing_flow(pool: PgPool) {
    let app = test_app(pool);
    let a = register(&app, "a@example.com", "A").await;
    let b = register(&app, "b@example.com", "B").await;
    let c = register(&app, "c@example.com", "C").await;

    let (status, _, invite) = call(&app, "POST", "/api/couple/invite", Some(&a), None).await;
    assert_eq!(status, StatusCode::CREATED);
    let code = invite["code"].as_str().unwrap().to_string();

    // Can't redeem your own code.
    let (status, _, _) = call(&app, "POST", "/api/couple/join", Some(&a), Some(json!({ "code": code }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    // B joins using a lowercase, dashed version of the code.
    let typed = format!("{}-{}", &code[..4], &code[4..]).to_lowercase();
    let (status, _, me) = call(&app, "POST", "/api/couple/join", Some(&b), Some(json!({ "code": typed }))).await;
    assert_eq!(status, StatusCode::OK, "{me}");
    assert_eq!(me["couple"]["partner"]["display_name"], "A");

    let (_, _, me_a) = call(&app, "GET", "/api/me", Some(&a), None).await;
    assert_eq!(me_a["couple"]["partner"]["display_name"], "B");

    // The code is used up.
    let (status, _, _) = call(&app, "POST", "/api/couple/join", Some(&c), Some(json!({ "code": code }))).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // A paired user can't create invites or join another couple.
    let (status, _, _) = call(&app, "POST", "/api/couple/invite", Some(&a), None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (_, _, inv_c) = call(&app, "POST", "/api/couple/invite", Some(&c), None).await;
    let (status, _, _) = call(&app, "POST", "/api/couple/join", Some(&b),
        Some(json!({ "code": inv_c["code"] }))).await;
    assert_eq!(status, StatusCode::CONFLICT);

    // Set the start date, then break up.
    let (status, _, me) = call(&app, "PATCH", "/api/couple", Some(&b), Some(json!({ "started_on": "2024-02-14" }))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(me["couple"]["started_on"], "2024-02-14");
    let (status, _, _) = call(&app, "PATCH", "/api/couple", Some(&b), Some(json!({ "started_on": "2999-01-01" }))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);

    let (status, _, _) = call(&app, "DELETE", "/api/couple", Some(&a), None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (_, _, me_b) = call(&app, "GET", "/api/me", Some(&b), None).await;
    assert!(me_b["couple"].is_null());

    // Now single, B can pair with C.
    let (status, _, _) = call(&app, "POST", "/api/couple/join", Some(&b), Some(json!({ "code": inv_c["code"] }))).await;
    assert_eq!(status, StatusCode::OK);
}

#[sqlx::test]
async fn concurrent_join_on_same_code_pairs_only_once(pool: PgPool) {
    let app = test_app(pool);
    let a = register(&app, "a@example.com", "A").await;
    let b = register(&app, "b@example.com", "B").await;
    let c = register(&app, "c@example.com", "C").await;
    let (_, _, invite) = call(&app, "POST", "/api/couple/invite", Some(&a), None).await;
    let body = json!({ "code": invite["code"] });

    let (rb, rc) = tokio::join!(
        call(&app, "POST", "/api/couple/join", Some(&b), Some(body.clone())),
        call(&app, "POST", "/api/couple/join", Some(&c), Some(body.clone())),
    );
    let ok = [rb.0, rc.0].iter().filter(|s| **s == StatusCode::OK).count();
    assert_eq!(ok, 1, "exactly one join must win: {:?} {:?}", rb.0, rc.0);
}
