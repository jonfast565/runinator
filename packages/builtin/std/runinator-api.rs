// Source-owned JSON API contracts for this package. Runtime policy stays in the manifest.

// @runinator
// {
//   "name": "code",
//   "handler": "std.code",
//   "description": "execute foreign compute code through the shared package runtime",
//   "input": [
//     {
//       "name": "language",
//       "type": {
//         "type": "enum",
//         "values": [
//           "python",
//           "javascript",
//           "bash",
//           "commonlisp",
//           "cobol",
//           "c",
//           "cpp",
//           "fortran",
//           "ada",
//           "haskell",
//           "ocaml",
//           "erlang",
//           "ruby",
//           "perl",
//           "php",
//           "go",
//           "swift",
//           "powershell",
//           "csharp",
//           "fsharp",
//           "vbnet",
//           "rust"
//         ]
//       },
//       "description": "Language used to compile or run the source code.",
//       "required": true,
//       "secret": false
//     },
//     {
//       "name": "source",
//       "type": {
//         "type": "string"
//       },
//       "description": "Source code prepared and executed by the selected runtime.",
//       "required": true,
//       "secret": false
//     },
//     {
//       "name": "runtime",
//       "type": {
//         "fields": {
//           "environment": {
//             "required": false,
//             "ty": {
//               "type": "map",
//               "values": {
//                 "type": "string"
//               }
//             }
//           },
//           "image": {
//             "required": false,
//             "ty": {
//               "type": "string"
//             }
//           },
//           "limits": {
//             "required": false,
//             "ty": {
//               "fields": {
//                 "cpu_millis": {
//                   "required": false,
//                   "ty": {
//                     "base": {
//                       "type": "integer"
//                     },
//                     "min": 1,
//                     "type": "range"
//                   }
//                 },
//                 "max_output_bytes": {
//                   "required": false,
//                   "ty": {
//                     "base": {
//                       "type": "integer"
//                     },
//                     "min": 1,
//                     "type": "range"
//                   }
//                 },
//                 "memory_mb": {
//                   "required": false,
//                   "ty": {
//                     "base": {
//                       "type": "integer"
//                     },
//                     "min": 1,
//                     "type": "range"
//                   }
//                 },
//                 "pids": {
//                   "required": false,
//                   "ty": {
//                     "base": {
//                       "type": "integer"
//                     },
//                     "min": 1,
//                     "type": "range"
//                   }
//                 },
//                 "tmpfs_mb": {
//                   "required": false,
//                   "ty": {
//                     "base": {
//                       "type": "integer"
//                     },
//                     "min": 1,
//                     "type": "range"
//                   }
//                 }
//               },
//               "type": "struct"
//             }
//           },
//           "toolchain": {
//             "required": false,
//             "ty": {
//               "fields": {
//                 "build_args": {
//                   "required": false,
//                   "ty": {
//                     "items": {
//                       "type": "string"
//                     },
//                     "type": "array"
//                   }
//                 },
//                 "executable": {
//                   "required": false,
//                   "ty": {
//                     "type": "string"
//                   }
//                 },
//                 "run_args": {
//                   "required": false,
//                   "ty": {
//                     "items": {
//                       "type": "string"
//                     },
//                     "type": "array"
//                   }
//                 }
//               },
//               "type": "struct"
//             }
//           },
//           "prepare": {
//             "required": false,
//             "ty": {
//               "type": "array",
//               "items": {
//                 "type": "array",
//                 "items": {
//                   "type": "string"
//                 }
//               }
//             }
//           },
//           "network": {
//             "required": false,
//             "ty": {
//               "type": "boolean"
//             }
//           },
//           "execution": {
//             "required": false,
//             "ty": {
//               "type": "enum",
//               "values": [
//                 "host",
//                 "container"
//               ]
//             }
//           }
//         },
//         "type": "struct"
//       },
//       "description": "Execution mode, optional container image, toolchain overrides, environment, and limits.",
//       "required": false,
//       "secret": false
//     },
//     {
//       "name": "context",
//       "type": {
//         "type": "any"
//       },
//       "description": "JSON value exposed to the foreign program as its input context.",
//       "required": false,
//       "secret": false
//     },
//     {
//       "name": "expected_output_type",
//       "type": {
//         "type": "any"
//       },
//       "description": "Optional Runinator type used to validate the returned JSON value.",
//       "required": false,
//       "secret": false
//     }
//   ],
//   "output": []
// }
// @endruninator

// @runinator
// {
//   "name": "http_get",
//   "handler": "std.http_get",
//   "description": "perform an HTTP GET request",
//   "input": [
//     {
//       "name": "url",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     }
//   ],
//   "output": [
//     {
//       "name": "response",
//       "type": {
//         "fields": {
//           "body": {
//             "required": true,
//             "ty": {
//               "type": "any"
//             }
//           },
//           "status": {
//             "required": true,
//             "ty": {
//               "type": "integer"
//             }
//           }
//         },
//         "type": "struct"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "http_post",
//   "handler": "std.http_post",
//   "description": "perform an HTTP POST request",
//   "input": [
//     {
//       "name": "url",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     },
//     {
//       "name": "body",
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
//         "fields": {
//           "body": {
//             "required": true,
//             "ty": {
//               "type": "any"
//             }
//           },
//           "status": {
//             "required": true,
//             "ty": {
//               "type": "integer"
//             }
//           }
//         },
//         "type": "struct"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "now",
//   "handler": "std.now",
//   "description": "current UTC timestamp in RFC 3339",
//   "input": [],
//   "output": [
//     {
//       "name": "result",
//       "type": {
//         "type": "string"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "uuid",
//   "handler": "std.uuid",
//   "description": "generate a random UUID v4",
//   "input": [],
//   "output": [
//     {
//       "name": "result",
//       "type": {
//         "type": "string"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "env",
//   "handler": "std.env",
//   "description": "read an environment variable",
//   "input": [
//     {
//       "name": "name",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     }
//   ],
//   "output": [
//     {
//       "name": "result",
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
//       }
//     }
//   ]
// }
// @endruninator
