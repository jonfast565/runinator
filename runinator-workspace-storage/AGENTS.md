# Workspace storage

- `runinator-workspace-storage` owns backend-neutral immutable storage algorithms. It must not
  depend on workspace integration, SQL, HTTP, brokers, or services. Workspace integration
  materializes provider directories; the engine owns publication, auth, blobs, and retention.
- Object identities describe canonical uncompressed logical objects, never physical pack layout.
  Repacking must preserve logical identities and reconstruct physical delta dependencies.
- Namespace and path projection roots change together or neither changes.
- Transactions stage immutable objects; only the engine publishes cluster workspace versions.
  The filesystem repository is a reference backend, never cluster authority.
- Bound traversal, range reads, compression groups, and transfer buffers. Retention roots are
  explicit; ancestry does not retain ancestor contents.
- Validate portable paths/links at materialization as well as import.
- Namespace and projection paths share component validation and the 4096-byte/128-component
  limits. Projection mutation paths additionally require a non-empty relative path.
- Run `cargo test -p runinator-workspace-storage` with format, corruption, namespace,
  compression, OCI, and reference-backend coverage. Object, receipt, or retention changes also
  need workspace/engine/database integration tests.
