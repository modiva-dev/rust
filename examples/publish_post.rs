//! Publish (or schedule) a post through the first connected account.
//!
//! Run with:
//!
//! ```sh
//! MODIVA_API_KEY=sk_... cargo run --example publish_post
//! ```

use modiva::{CreatePost, Modiva, ModivaError};

#[tokio::main]
async fn main() -> Result<(), ModivaError> {
    // Reads MODIVA_API_KEY (and optionally MODIVA_BASE_URL) from the environment.
    let modiva = Modiva::from_env()?;

    // Find an account to publish through.
    let connections = modiva.connections().list().await?;
    let Some(connection) = connections.into_iter().next() else {
        eprintln!("No connected accounts. Create one with connections().create_url(...).");
        return Ok(());
    };
    println!(
        "Publishing through {} ({})",
        connection.integration_slug, connection.id
    );

    // Build and publish a post. The SDK attaches an Idempotency-Key
    // automatically, so a retried create never double-posts.
    let post = CreatePost::new(&connection.id)
        .text("Hello from the Modiva Rust SDK!")
        .link("https://modiva.ai");

    let created = modiva.social().posts().create(&post).await?;
    println!(
        "Created post {} with status {:?}",
        created.id, created.status
    );

    Ok(())
}
