//! Typed resource groups hung off the [`crate::Modiva`] client.

pub mod connections;
pub mod social;
pub mod tools;

use futures::stream::Stream;
use serde::de::DeserializeOwned;

use crate::error::Result;
use crate::http::{HttpClient, RequestOptions};

/// Build an auto-paging [`Stream`] over a list endpoint.
///
/// The stream lazily walks `page` until `page >= total_pages`, yielding each
/// item. Endpoints that return a bare `{ data }` (no `meta`) yield a single
/// page and then complete. A failed page request is yielded as a terminal
/// `Err` and ends the stream.
pub(crate) fn paginate<T>(
    http: HttpClient,
    path: String,
    base_query: Vec<(String, String)>,
) -> impl Stream<Item = Result<T>>
where
    T: DeserializeOwned + 'static,
{
    futures::stream::unfold(
        PagerState::new(http, path, base_query),
        |mut state| async move {
            // Drain any buffered items from the last fetched page first.
            if let Some(item) = state.buffer.pop() {
                return Some((Ok(item), state));
            }
            if state.done {
                return None;
            }

            let mut opts = RequestOptions::default().query("page", state.page);
            for (k, v) in &state.base_query {
                opts = opts.query(k, v);
            }

            match state
                .http
                .request_page::<Vec<T>>(reqwest::Method::GET, &state.path, opts)
                .await
            {
                Ok(page) => {
                    let empty = page.data.is_empty();
                    // Reverse so repeated `pop()` yields in original order.
                    state.buffer = page.data;
                    state.buffer.reverse();

                    let last_page = match page.meta {
                        Some(meta) => state.page >= meta.total_pages,
                        None => true, // no meta => single page
                    };
                    state.done = last_page || empty;
                    state.page += 1;

                    state.buffer.pop().map(|item| (Ok(item), state))
                }
                Err(err) => {
                    state.done = true;
                    Some((Err(err), state))
                }
            }
        },
    )
}

struct PagerState<T> {
    http: HttpClient,
    path: String,
    base_query: Vec<(String, String)>,
    page: u32,
    buffer: Vec<T>,
    done: bool,
}

impl<T> PagerState<T> {
    fn new(http: HttpClient, path: String, base_query: Vec<(String, String)>) -> Self {
        Self {
            http,
            path,
            base_query,
            page: 1,
            buffer: Vec::new(),
            done: false,
        }
    }
}
