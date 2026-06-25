# Changelog

All notable changes to the `modiva` crate are documented here. This project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html) and the
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) format.

## [Unreleased]

## [0.1.0] - 2026-06-25

### Added

- Initial release of the hand-written Rust SDK for the Modiva API.
- Async [`Modiva`] client (Tokio + reqwest with rustls) plus a `builder()`,
  `new()`, and `from_env()` with `MODIVA_API_KEY` / `MODIVA_BASE_URL` fallback.
- Resources: `connections` (list / get / delete / create_url),
  `social.posts` / `comments` / `messages` / `analytics`, and `tools`
  (list / execute).
- `ModivaError` enum (thiserror) with one variant per HTTP status, carrying
  `status`, `code`, `message`, `details`, and `request_id`.
- Automatic retries on `429`/`5xx` and transport errors with exponential
  backoff honoring `Retry-After` (default 2 retries).
- Automatic `Idempotency-Key` (UUID) on create calls.
- Auto-paging `list_all()` methods returning a `futures::Stream`.
- `webhooks::verify` and `webhooks::construct_event` with constant-time HMAC
  comparison and a 5-minute default replay window.
