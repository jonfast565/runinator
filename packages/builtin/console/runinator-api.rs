// Source-owned JSON API contracts for this package. Runtime policy stays in the manifest.

// @runinator
// {
//   "name": "run",
//   "handler": "console.run",
//   "description": "Run a shell command",
//   "input": [
//     {
//       "name": "command",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     },
//     {
//       "name": "interactive",
//       "type": {
//         "type": "boolean"
//       },
//       "required": false
//     }
//   ],
//   "output": [
//     {
//       "name": "success",
//       "type": {
//         "type": "boolean"
//       }
//     },
//     {
//       "name": "exit_code",
//       "type": {
//         "type": "integer"
//       }
//     },
//     {
//       "name": "duration_ms",
//       "type": {
//         "type": "integer"
//       }
//     },
//     {
//       "name": "command",
//       "type": {
//         "type": "string"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "input",
//   "handler": "console.input",
//   "description": "Prompt for one line of terminal input",
//   "input": [
//     {
//       "name": "prompt",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     }
//   ],
//   "output": [
//     {
//       "name": "value",
//       "type": {
//         "type": "string"
//       }
//     }
//   ]
// }
// @endruninator
