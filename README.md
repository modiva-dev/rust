# modiva

Official Rust SDK for the [Modiva](https://modiva.ai) API — one typed, async
client for 94 social & ads integrations, with auth, retries, pagination,
idempotency and the full tool surface already handled.

[![crates.io](https://img.shields.io/crates/v/modiva.svg)](https://crates.io/crates/modiva)
[![docs.rs](https://docs.rs/modiva/badge.svg)](https://docs.rs/modiva)
[![CI](https://github.com/modiva-ai/modiva-rust/actions/workflows/ci.yml/badge.svg)](https://github.com/modiva-ai/modiva-rust/actions/workflows/ci.yml)

## Install

```sh
cargo add modiva
```

The crate is async and expects a Tokio runtime. If you don't already depend on
it:

```sh
cargo add tokio --features macros,rt-multi-thread
```

## Authentication

The client sends `Authorization: Bearer <key>` on every request. Provide the
key explicitly, or let it fall back to the `MODIVA_API_KEY` environment
variable. The base URL defaults to `https://api.modiva.ai` and can be
overridden with `MODIVA_BASE_URL`.

```rust
use modiva::Modiva;

// Explicit key:
let modiva = Modiva::new("sk_live_...")?;

// From the environment (MODIVA_API_KEY, optional MODIVA_BASE_URL):
let modiva = Modiva::from_env()?;

// Full control via the builder:
use std::time::Duration;
let modiva = Modiva::builder()
    .api_key("sk_live_...")
    .base_url("https://api.modiva.ai")
    .timeout(Duration::from_secs(30))
    .max_retries(2)
    .build()?;
# Ok::<(), modiva::ModivaError>(())
```

| Setting     | Default                   | Env var           |
|-------------|---------------------------|-------------------|
| API key     | —                         | `MODIVA_API_KEY`  |
| Base URL    | `https://api.modiva.ai`   | `MODIVA_BASE_URL` |
| Timeout     | `30s`                     | —                 |
| Max retries | `2`                       | —                 |

## Quickstart

```rust
use modiva::{CreatePost, Modiva};

#[tokio::main]
async fn main() -> Result<(), modiva::ModivaError> {
    let modiva = Modiva::from_env()?;

    // List connected accounts.
    let connections = modiva.connections().list().await?;

    // Publish (or schedule) a post. The SDK attaches an Idempotency-Key
    // automatically, so retries never double-post.
    if let Some(conn) = connections.first() {
        let post = CreatePost::new(&conn.id)
            .text("Hello from the Modiva Rust SDK!")
            .link("https://modiva.ai");
        let created = modiva.social().posts().create(&post).await?;
        println!("published {}", created.id);
    }

    Ok(())
}
```

### Resources

```rust
# async fn demo(modiva: modiva::Modiva) -> Result<(), modiva::ModivaError> {
use modiva::{CreateUrlParams, CreatePost, ExecuteParams, Target};

// Connections
modiva.connections().list().await?;
modiva.connections().get("conn_1").await?;
modiva.connections().delete("conn_1").await?;
modiva.connections()
    .create_url(&CreateUrlParams::new("instagram").redirect_uri("https://app.example.com/done"))
    .await?;

// Social — posts
modiva.social().posts().create(&CreatePost::new("conn_1").text("hi")).await?;
modiva.social().posts().list().await?;
modiva.social().posts().get("post_1").await?;
modiva.social().posts().delete("post_1").await?;

// Social — comments / messages / analytics
let target = Target::new("instagram").connection_id("conn_1");
modiva.social().comments().list(&target).await?;
modiva.social().comments().reply("comment_1", "thanks!", None).await?;
modiva.social().messages().list(&target).await?;
modiva.social().messages().send("thread_1", "hi there", &target).await?;
modiva.social().analytics().account(&target).await?;

// Tools — the full per-integration surface
modiva.tools().list().await?;
modiva.tools()
    .execute("instagram", "get_profile", ExecuteParams::new().connection_id("conn_1"))
    .await?;
# Ok(()) }
```

### Pagination

`list()` returns the first page as a `Vec`. For large collections, `list_all()`
returns a [`Stream`](https://docs.rs/futures) that walks every page lazily:

```rust
# async fn demo(modiva: modiva::Modiva) -> Result<(), modiva::ModivaError> {
use futures::StreamExt;

let mut posts = modiva.social().posts().list_all();
while let Some(post) = posts.next().await {
    let post = post?;
    println!("{}", post.id);
}
# Ok(()) }
```

## Errors

Every call returns `Result<T, ModivaError>`. `ModivaError` is a `thiserror` enum
with one variant per HTTP status; API-level variants carry `status`, `code`,
`message`, `details`, and `request_id` (from the `x-request-id` header).

```rust
# async fn demo(modiva: modiva::Modiva) {
use modiva::ModivaError;

match modiva.connections().get("missing").await {
    Ok(conn) => println!("{}", conn.id),
    Err(ModivaError::NotFound(detail)) => {
        eprintln!("not found (request {:?})", detail.request_id);
    }
    Err(ModivaError::RateLimited { retry_after, .. }) => {
        eprintln!("rate limited; retry after {:?}s", retry_after);
    }
    Err(err) => eprintln!("{err}"),
}
# }
```

Convenience predicates: `err.is_rate_limited()`, `err.is_auth_error()`,
`err.is_not_found()`, plus accessors `err.status()`, `err.code()`,
`err.request_id()`.

Requests on `429`/`5xx` and transport errors are retried automatically (up to
`max_retries`, default 2) with exponential backoff that honors `Retry-After`.
`4xx` other than `429` are never retried; POSTs are only retried when an
`Idempotency-Key` was sent (the SDK adds one for create calls automatically).

## Webhooks

Verify inbound deliveries with the stateless helpers in `modiva::webhooks`. The
signature header is `t=<unixSeconds>,v1=<hex>`; the signed string is
`"{t}.{rawBody}"` HMAC-SHA256'd with your endpoint secret. Comparison is
constant-time, and deliveries older than the tolerance window (default 5
minutes) are rejected.

```rust
use std::time::Duration;
use modiva::webhooks;

fn handle(raw_body: &str, signature: Option<&str>, secret: &str) {
    // Boolean check:
    if webhooks::verify(raw_body, signature, secret, webhooks::DEFAULT_TOLERANCE) {
        println!("signature ok");
    }

    // Or verify-and-parse in one call:
    match webhooks::construct_event(raw_body, signature, secret, Duration::from_secs(300)) {
        Ok(event) => println!("received {} ({})", event.event_type, event.id),
        Err(err) => eprintln!("rejected: {err}"),
    }
}
```

Pass the **raw** request body exactly as received — do not re-serialize it.

## License

MIT © 2026 Modiva. See [LICENSE](./LICENSE).
