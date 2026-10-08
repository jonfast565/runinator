//! Parsing the operations console run-history filter.

use runinator_models::runs::RunPageRequest;

pub(super) fn parse(mut request: RunPageRequest, source: &str) -> Result<RunPageRequest, String> {
    request.status = None;
    request.created_from = None;
    request.created_to = None;
    request.cursor = None;
    for part in source.split_whitespace() {
        let Some((key, value)) = part.split_once('=') else {
            return Err(format!("invalid filter term: {part}"));
        };
        match key {
            "status" => {
                if value != "all"
                    && runinator_models::workflows::WorkflowStatus::try_from(value).is_err()
                {
                    return Err(format!("unknown run status: {value}"));
                }
                request.status = (value != "all").then(|| value.to_string());
            }
            "from" | "to" => {
                let Some(date) = chrono::NaiveDate::parse_from_str(value, "%Y-%m-%d").ok() else {
                    return Err(format!("invalid date: {value}; use YYYY-MM-DD"));
                };
                let time = if key == "to" {
                    date.and_hms_opt(23, 59, 59)
                } else {
                    date.and_hms_opt(0, 0, 0)
                };
                let Some(time) = time else {
                    return Err(format!("invalid date: {value}"));
                };
                let timestamp = time.and_utc().timestamp();
                if key == "to" {
                    request.created_to = Some(timestamp);
                } else {
                    request.created_from = Some(timestamp);
                }
            }
            "order" if value == "asc" || value == "desc" => request.descending = value == "desc",
            _ => {
                return Err(format!("unknown filter: {key}"));
            }
        }
    }
    if request
        .created_from
        .zip(request.created_to)
        .is_some_and(|(from, to)| from > to)
    {
        return Err("from date must be at or before to date".into());
    }
    Ok(request)
}

#[cfg(test)]
#[path = "run_filter_tests.rs"]
mod tests;
