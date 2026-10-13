// Source-owned JSON API contracts for this package. Runtime policy stays in the manifest.

// @runinator
// {
//   "name": "read_file",
//   "handler": "local.read_file",
//   "description": "Read a file from the local sandbox",
//   "input": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     }
//   ],
//   "output": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       }
//     },
//     {
//       "name": "size_bytes",
//       "type": {
//         "type": "integer"
//       }
//     },
//     {
//       "name": "mime_type",
//       "type": {
//         "type": "string"
//       }
//     },
//     {
//       "name": "location",
//       "type": {
//         "type": "string"
//       }
//     },
//     {
//       "name": "content",
//       "type": {
//         "type": "string"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "write_file",
//   "handler": "local.write_file",
//   "description": "Write a file into the local sandbox",
//   "input": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     },
//     {
//       "name": "content",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     }
//   ],
//   "output": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       }
//     },
//     {
//       "name": "size_bytes",
//       "type": {
//         "type": "integer"
//       }
//     },
//     {
//       "name": "location",
//       "type": {
//         "type": "string"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "list_dir",
//   "handler": "local.list_dir",
//   "description": "List a directory in the local sandbox",
//   "input": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     }
//   ],
//   "output": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       }
//     },
//     {
//       "name": "entries",
//       "type": {
//         "items": {
//           "type": "any"
//         },
//         "type": "array"
//       }
//     },
//     {
//       "name": "location",
//       "type": {
//         "type": "string"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "stat",
//   "handler": "local.stat",
//   "description": "Stat a path in the local sandbox",
//   "input": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     }
//   ],
//   "output": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       }
//     },
//     {
//       "name": "exists",
//       "type": {
//         "type": "boolean"
//       }
//     },
//     {
//       "name": "is_dir",
//       "type": {
//         "type": "boolean"
//       }
//     },
//     {
//       "name": "size_bytes",
//       "type": {
//         "type": "integer"
//       }
//     },
//     {
//       "name": "location",
//       "type": {
//         "type": "string"
//       }
//     }
//   ]
// }
// @endruninator

// @runinator
// {
//   "name": "delete",
//   "handler": "local.delete",
//   "description": "Delete a file in the local sandbox",
//   "input": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       },
//       "required": true
//     }
//   ],
//   "output": [
//     {
//       "name": "path",
//       "type": {
//         "type": "string"
//       }
//     },
//     {
//       "name": "deleted",
//       "type": {
//         "type": "boolean"
//       }
//     },
//     {
//       "name": "location",
//       "type": {
//         "type": "string"
//       }
//     }
//   ]
// }
// @endruninator
