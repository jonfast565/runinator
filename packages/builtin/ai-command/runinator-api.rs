// Source-owned JSON API contracts for this package. Runtime policy stays in the manifest.

// @runinator
// {
//   "name": "execute",
//   "handler": "ai-command.execute",
//   "description": "Run an AI command via shell",
//   "input": [
//     {
//       "name": "command",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     },
//     {
//       "name": "input",
//       "type": {
//         "type": "any"
//       },
//       "required": false
//     }
//   ],
//   "output": [
//     {
//       "name": "response",
//       "type": {
//         "type": "any"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "claude_code",
//   "handler": "ai-command.claude_code",
//   "description": "Invoke Claude Code as a one-shot command, interactive terminal, or steerable JSONL harness session",
//   "input": [
//     {
//       "name": "prompt",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     },
//     {
//       "name": "prompt_asset",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "prompt_override",
//       "type": {
//         "type": "union",
//         "variants": [
//           {
//             "type": "string"
//           },
//           {
//             "type": "null"
//           }
//         ]
//       },
//       "required": false
//     },
//     {
//       "name": "prompt_context",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "interactive",
//       "type": {
//         "type": "boolean"
//       },
//       "required": false,
//       "default_value": false
//     },
//     {
//       "name": "model",
//       "type": {
//         "type": "string"
//       },
//       "required": false,
//       "default_value": "claude-opus-5-5"
//     },
//     {
//       "name": "effort",
//       "type": {
//         "type": "string"
//       },
//       "required": false,
//       "default_value": "medium"
//     },
//     {
//       "name": "binary",
//       "type": {
//         "type": "string"
//       },
//       "required": false,
//       "default_value": "claude"
//     },
//     {
//       "name": "working_dir",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "allowed_tools",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "output_format",
//       "type": {
//         "type": "string"
//       },
//       "required": false,
//       "default_value": "json"
//     },
//     {
//       "name": "permission_mode",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "harnessed",
//       "type": {
//         "type": "boolean"
//       },
//       "required": false,
//       "default_value": false
//     },
//     {
//       "name": "role",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "resume_session",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "mcp_config",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "mission_mcp",
//       "type": {
//         "type": "boolean"
//       },
//       "required": false,
//       "default_value": false
//     },
//     {
//       "name": "mission_id",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "max_turns",
//       "type": {
//         "type": "integer"
//       },
//       "required": false
//     },
//     {
//       "name": "output_schema",
//       "type": {
//         "type": "any"
//       },
//       "required": false
//     },
//     {
//       "name": "extra_args",
//       "type": {
//         "items": {
//           "type": "string"
//         },
//         "type": "array"
//       },
//       "required": false
//     },
//     {
//       "name": "env",
//       "type": {
//         "type": "map",
//         "values": {
//           "type": "string"
//         }
//       },
//       "required": false
//     }
//   ],
//   "output": [
//     {
//       "name": "response",
//       "type": {
//         "type": "any"
//       }
//     },
//     {
//       "name": "prompt",
//       "type": {
//         "type": "any"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "codex",
//   "handler": "ai-command.codex",
//   "description": "Invoke Codex CLI as a one-shot command or steerable app-server session",
//   "input": [
//     {
//       "name": "prompt",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     },
//     {
//       "name": "api_key",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "binary",
//       "type": {
//         "type": "string"
//       },
//       "required": false,
//       "default_value": "codex"
//     },
//     {
//       "name": "model",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "reasoning_effort",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "working_dir",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "harnessed",
//       "type": {
//         "type": "boolean"
//       },
//       "required": false,
//       "default_value": false
//     },
//     {
//       "name": "role",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "resume_thread",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "session_slot",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "mission_mcp",
//       "type": {
//         "type": "boolean"
//       },
//       "required": false,
//       "default_value": false
//     },
//     {
//       "name": "mission_id",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "sandbox",
//       "type": {
//         "type": "string"
//       },
//       "required": false,
//       "default_value": "read_only"
//     },
//     {
//       "name": "output_schema",
//       "type": {
//         "type": "any"
//       },
//       "required": false
//     },
//     {
//       "name": "extra_args",
//       "type": {
//         "items": {
//           "type": "string"
//         },
//         "type": "array"
//       },
//       "required": false
//     }
//   ],
//   "output": [
//     {
//       "name": "response",
//       "type": {
//         "type": "any"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "copilot",
//   "handler": "ai-command.copilot",
//   "description": "Invoke GitHub Copilot CLI as a one-shot command or steerable ACP session",
//   "input": [
//     {
//       "name": "prompt",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     },
//     {
//       "name": "token",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "binary",
//       "type": {
//         "type": "string"
//       },
//       "required": false,
//       "default_value": "copilot"
//     },
//     {
//       "name": "model",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "reasoning_effort",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "working_dir",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "harnessed",
//       "type": {
//         "type": "boolean"
//       },
//       "required": false,
//       "default_value": false
//     },
//     {
//       "name": "role",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "resume_session",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "session_slot",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "mission_mcp",
//       "type": {
//         "type": "boolean"
//       },
//       "required": false,
//       "default_value": false
//     },
//     {
//       "name": "mission_id",
//       "type": {
//         "type": "string"
//       },
//       "required": false
//     },
//     {
//       "name": "allow_tools",
//       "type": {
//         "items": {
//           "type": "string"
//         },
//         "type": "array"
//       },
//       "required": false
//     },
//     {
//       "name": "allow_urls",
//       "type": {
//         "items": {
//           "type": "string"
//         },
//         "type": "array"
//       },
//       "required": false
//     },
//     {
//       "name": "available_tools",
//       "type": {
//         "items": {
//           "type": "string"
//         },
//         "type": "array"
//       },
//       "required": false
//     }
//   ],
//   "output": [
//     {
//       "name": "response",
//       "type": {
//         "type": "any"
//       }
//     }
//   ]
// }
// @endruninator
