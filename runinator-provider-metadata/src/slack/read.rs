use super::*;
// the scalar shape of a query parameter; controls metadata typing and how the
// json value is rendered into the get query string.
#[derive(Clone, Copy)]
pub enum ParamKind {
    Str,
    Int,
    Bool,
    // comma-separated list of strings (e.g. conversations.list `types`).
    StrList,
}

// shared pagination params for cursor-based conversations.* endpoints.
const LIMIT: ReadParam = ReadParam {
    name: "limit",
    kind: ParamKind::Int,
    required: false,
    description: "Maximum items to return (Slack caps per method).",
};
const CURSOR: ReadParam = ReadParam {
    name: "cursor",
    kind: ParamKind::Str,
    required: false,
    description: "Pagination cursor from a prior response_metadata.next_cursor.",
};

pub const READ_ACTIONS: &[ReadAction] = &[
    ReadAction {
        function: "conversations_list",
        summary: "List channels/conversations the token can see",
        endpoint: "conversations.list",
        params: &[
            ReadParam {
                name: "types",
                kind: ParamKind::StrList,
                required: false,
                description: "Channel types: public_channel, private_channel, mpim, im.",
            },
            ReadParam {
                name: "exclude_archived",
                kind: ParamKind::Bool,
                required: false,
                description: "Omit archived channels.",
            },
            LIMIT,
            CURSOR,
        ],
        result_key: "channels",
        result_is_array: true,
    },
    ReadAction {
        function: "conversations_history",
        summary: "Fetch messages in a channel",
        endpoint: "conversations.history",
        params: &[
            ReadParam {
                name: "channel",
                kind: ParamKind::Str,
                required: true,
                description: "Channel ID to read.",
            },
            ReadParam {
                name: "oldest",
                kind: ParamKind::Str,
                required: false,
                description: "Only messages after this ts (inclusive with `inclusive`).",
            },
            ReadParam {
                name: "latest",
                kind: ParamKind::Str,
                required: false,
                description: "Only messages before this ts.",
            },
            ReadParam {
                name: "inclusive",
                kind: ParamKind::Bool,
                required: false,
                description: "Include messages exactly at oldest/latest.",
            },
            LIMIT,
            CURSOR,
        ],
        result_key: "messages",
        result_is_array: true,
    },
    ReadAction {
        function: "conversations_replies",
        summary: "Fetch a thread's replies",
        endpoint: "conversations.replies",
        params: &[
            ReadParam {
                name: "channel",
                kind: ParamKind::Str,
                required: true,
                description: "Channel ID containing the thread.",
            },
            ReadParam {
                name: "ts",
                kind: ParamKind::Str,
                required: true,
                description: "Thread parent message ts.",
            },
            ReadParam {
                name: "oldest",
                kind: ParamKind::Str,
                required: false,
                description: "Only replies after this ts.",
            },
            ReadParam {
                name: "latest",
                kind: ParamKind::Str,
                required: false,
                description: "Only replies before this ts.",
            },
            ReadParam {
                name: "inclusive",
                kind: ParamKind::Bool,
                required: false,
                description: "Include messages exactly at oldest/latest.",
            },
            LIMIT,
            CURSOR,
        ],
        result_key: "messages",
        result_is_array: true,
    },
    ReadAction {
        function: "conversations_info",
        summary: "Fetch a single channel's metadata",
        endpoint: "conversations.info",
        params: &[
            ReadParam {
                name: "channel",
                kind: ParamKind::Str,
                required: true,
                description: "Channel ID.",
            },
            ReadParam {
                name: "include_num_members",
                kind: ParamKind::Bool,
                required: false,
                description: "Include the member count.",
            },
        ],
        result_key: "channel",
        result_is_array: false,
    },
    ReadAction {
        function: "users_info",
        summary: "Fetch a single user's profile",
        endpoint: "users.info",
        params: &[ReadParam {
            name: "user",
            kind: ParamKind::Str,
            required: true,
            description: "User ID.",
        }],
        result_key: "user",
        result_is_array: false,
    },
    ReadAction {
        function: "search_messages",
        summary: "Search messages (requires a user token with search:read)",
        endpoint: "search.messages",
        params: &[
            ReadParam {
                name: "query",
                kind: ParamKind::Str,
                required: true,
                description: "Search query, e.g. \"in:#bugs after:2026-06-01\".",
            },
            ReadParam {
                name: "count",
                kind: ParamKind::Int,
                required: false,
                description: "Results per page.",
            },
            ReadParam {
                name: "page",
                kind: ParamKind::Int,
                required: false,
                description: "Page number (1-based).",
            },
            ReadParam {
                name: "sort",
                kind: ParamKind::Str,
                required: false,
                description: "score or timestamp.",
            },
            ReadParam {
                name: "sort_dir",
                kind: ParamKind::Str,
                required: false,
                description: "asc or desc.",
            },
        ],
        result_key: "messages",
        result_is_array: false,
    },
];

pub fn find_action(function: &str) -> Option<&'static ReadAction> {
    READ_ACTIONS
        .iter()
        .find(|action| action.function == function)
}

// builds the advertised metadata for every read action from the table.
pub fn read_action_metadata() -> Vec<ActionMetadata> {
    READ_ACTIONS
        .iter()
        .map(|action| {
            let mut params = vec![token_param()];
            for param in action.params {
                let meta = if param.required {
                    ParameterMetadata::required(param.name, param.kind.ty())
                } else {
                    ParameterMetadata::optional(param.name, param.kind.ty())
                };
                params.push(meta.with_description(param.description));
            }

            let mut results = vec![ResultMetadata::new("ok", RuninatorType::Boolean)];
            if !action.result_key.is_empty() {
                let ty = if action.result_is_array {
                    RuninatorType::array(RuninatorType::map(RuninatorType::Any))
                } else {
                    RuninatorType::map(RuninatorType::Any)
                };
                results.push(ResultMetadata::new(action.result_key, ty));
            }
            results.push(ResultMetadata::new(
                "response_metadata",
                RuninatorType::map(RuninatorType::Any),
            ));

            ActionMetadata::new(action.function, action.summary)
                .with_parameters(params)
                .with_results(results)
        })
        .collect()
}

impl ParamKind {
    fn ty(self) -> RuninatorType {
        match self {
            ParamKind::Str | ParamKind::StrList => RuninatorType::String,
            ParamKind::Int => RuninatorType::Integer,
            ParamKind::Bool => RuninatorType::Boolean,
        }
    }
}

mod read_param;
pub use read_param::ReadParam;
mod read_action;
pub use read_action::ReadAction;
