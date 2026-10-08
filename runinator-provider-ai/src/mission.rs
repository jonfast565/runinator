use runinator_models::json;

pub(crate) fn mcp_config(mission_id: Option<&str>) -> String {
    json!({
        "mcpServers": {
            "runinator-mission": {
                "command": "runinatorctl",
                "args": ["mcp", "--mission-only", "--mission-id", mission_id],
            }
        }
    })
    .to_string()
}
