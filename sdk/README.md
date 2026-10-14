# Runinator package SDKs

Versioned authoring SDKs for all 22 package languages, plus TypeScript on Node.

Create a package with `runinatorctl packages init ./hello --language go --name hello`.
The generated README describes its build and invocation commands. Use native records and the
supported source annotations for automatic schema generation. Custom codecs and languages without
usable static signatures use explicit source contracts; these are runtime-validated, not inferred
from executing authored code.

`runinator-package-sdk` embeds SDK source bundles and templates. SDK-mode project dispatch lives in
`runinator-package-runtime`; inline foreign code keeps its separate ABI. The JSON invocation,
event, host-service, and numbered error protocols are shared with existing Python packages.
Native bindings share `native/` and json-c. C#, F#, and VB.NET share `dotnet/`.

All SDKs expose invocation-scoped services. Host-process calls are routed through the worker and
return stdout, stderr, and status; they do not spawn processes independently. Container execution
cannot use host-process RPC. Compiler installation requires an enabled preparation network budget;
invocation resource limits remain enforced. Native hosts supply toolchains, json-c/pkg-config for
C-backed bindings, and jq for Bash. Publishing supplies trusted SDK files and rejects modified
vendored copies; immutable archives retain the selected source bytes.

## Verification

```sh
PYTHONPATH=sdk/python python -m unittest discover -s sdk/python/tests -v
python -m unittest discover -s sdk/tests -v
node --test sdk/javascript/tests/*.test.mjs
cargo test -p runinator-package-sdk -p runinator-package-runtime
RUNINATOR_PYTHON=/path/to/python RUNINATOR_SDK_LANGUAGES=go \
  cargo test -p runinator-package-runtime --test sdk_conformance -- --ignored --nocapture
RUNINATOR_PYTHON=/path/to/python RUNINATOR_SDK_EXECUTION=container \
  cargo test -p runinator-package-runtime --test sdk_conformance -- --ignored --nocapture
```

The explicit conformance audit defaults to every language and TypeScript. Missing toolchains fail;
they are not silently skipped. CI runs one container audit per authoring language. The shared native
service fixture verifies events, binary artifacts, a correlated host-process exchange, cancellation,
and deadlines against protocol 1.
