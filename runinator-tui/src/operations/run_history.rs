//! Run pages can be empty after permission filtering while still having a next cursor.

use super::*;
use std::future::Future;

async fn visible_page<T, F, Fut>(
    mut request: RunPageRequest,
    mut fetch: F,
) -> Result<(Option<String>, RunPage<T>), runinator_api::ApiError>
where
    F: FnMut(RunPageRequest) -> Fut,
    Fut: Future<Output = Result<RunPage<T>, runinator_api::ApiError>>,
{
    for index in 0..10 {
        let page = fetch(request.clone()).await?;
        if !page.items.is_empty()
            || page.next_cursor.is_none()
            || page.next_cursor == request.cursor
            || index == 9
        {
            return Ok((request.cursor, page));
        }
        request.cursor = page.next_cursor;
    }
    unreachable!("the last page is returned at the retry bound")
}

pub(super) async fn workflows(
    client: &Client,
    request: RunPageRequest,
) -> Result<(Option<String>, RunPage<WorkflowRun>), runinator_api::ApiError> {
    visible_page(request, |request| {
        let client = client.clone();
        async move { client.fetch_workflow_runs_page(&request).await }
    })
    .await
}

pub(super) async fn pipelines(
    client: &Client,
    request: RunPageRequest,
) -> Result<(Option<String>, RunPage<PipelineRun>), runinator_api::ApiError> {
    visible_page(request, |request| {
        let client = client.clone();
        async move { client.fetch_pipeline_runs_page(&request).await }
    })
    .await
}
