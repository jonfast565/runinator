use std::future::Future;

/// One page returned by an externally supplied polling function.
pub struct PollPage<T, C> {
    pub items: Vec<T>,
    pub next_cursor: Option<C>,
}

mod poll_limit;
pub use self::poll_limit::PollLimit;

/// Repeatedly invoke a blocking page function until it reports no next cursor.
///
/// Bounded twice: by `max_pages`, and by a repeated cursor. See [`PollLimit::RepeatedCursor`] for
/// what the second bound does and does not cover — it is not protection against a source that
/// ignores the cursor it is handed.
pub fn poll_pages<T, C, E>(
    initial_cursor: Option<C>,
    max_pages: usize,
    mut fetch: impl FnMut(Option<C>) -> Result<PollPage<T, C>, E>,
    failure: impl Fn(PollLimit) -> E,
) -> Result<Vec<T>, E>
where
    C: Clone + Eq,
{
    if max_pages == 0 {
        return Err(failure(PollLimit::PageBudget { max_pages }));
    }
    let mut cursor = initial_cursor;
    let mut seen_cursors = cursor.iter().cloned().collect::<Vec<_>>();
    let mut items = Vec::new();
    for page_number in 0..max_pages {
        let page = fetch(cursor.clone())?;
        items.extend(page.items);
        let Some(next_cursor) =
            advance_cursor(page.next_cursor, &mut seen_cursors, page_number, max_pages)
                .map_err(&failure)?
        else {
            return Ok(items);
        };
        cursor = Some(next_cursor);
    }
    Ok(items)
}

/// Repeatedly invoke an async page function until it reports no next cursor.
///
/// Bounded twice: by `max_pages`, and by a repeated cursor. See [`PollLimit::RepeatedCursor`] for
/// what the second bound does and does not cover — it is not protection against a source that
/// ignores the cursor it is handed.
pub async fn poll_pages_async<T, C, E, F, Fut>(
    initial_cursor: Option<C>,
    max_pages: usize,
    mut fetch: F,
    failure: impl Fn(PollLimit) -> E,
) -> Result<Vec<T>, E>
where
    C: Clone + Eq,
    F: FnMut(Option<C>) -> Fut,
    Fut: Future<Output = Result<PollPage<T, C>, E>>,
{
    if max_pages == 0 {
        return Err(failure(PollLimit::PageBudget { max_pages }));
    }
    let mut cursor = initial_cursor;
    let mut seen_cursors = cursor.iter().cloned().collect::<Vec<_>>();
    let mut items = Vec::new();
    for page_number in 0..max_pages {
        let page = fetch(cursor.clone()).await?;
        items.extend(page.items);
        let Some(next_cursor) =
            advance_cursor(page.next_cursor, &mut seen_cursors, page_number, max_pages)
                .map_err(&failure)?
        else {
            return Ok(items);
        };
        cursor = Some(next_cursor);
    }
    Ok(items)
}

fn advance_cursor<C: Clone + Eq>(
    next_cursor: Option<C>,
    seen_cursors: &mut Vec<C>,
    page_number: usize,
    max_pages: usize,
) -> Result<Option<C>, PollLimit> {
    let Some(next_cursor) = next_cursor else {
        return Ok(None);
    };
    if seen_cursors.contains(&next_cursor) {
        return Err(PollLimit::RepeatedCursor);
    }
    if page_number + 1 == max_pages {
        return Err(PollLimit::PageBudget { max_pages });
    }
    seen_cursors.push(next_cursor.clone());
    Ok(Some(next_cursor))
}

#[cfg(test)]
#[path = "polling_tests.rs"]
mod tests;

#[cfg(feature = "native")]
pub fn poll_until(
    timeout: std::time::Duration,
    interval: std::time::Duration,
    mut ready: impl FnMut() -> bool,
) -> bool {
    let started = std::time::Instant::now();
    while started.elapsed() < timeout {
        if ready() {
            return true;
        }
        std::thread::sleep(interval.min(timeout.saturating_sub(started.elapsed())));
    }
    false
}
