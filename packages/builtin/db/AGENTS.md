# Database package guidance

This outbound provider executes inspect/query/execute/script/provision actions. Control-plane
persistence and schema upgrades belong to `runinator-database`, not this package.

- SQLite uses APSW to retain declared column metadata even when a query returns no rows.
  PostgreSQL uses psycopg; MariaDB uses PyMySQL and `mysql://` URLs.
- Locked binary dependencies support shipped macOS, Windows x64, and Linux glibc/musl targets.
  CPython3.14 musllinux x64/ARM64 wheels have been hash-verified. Windows ARM64 is not a managed
  release target; its cryptography wheel is unavailable at the pinned version.
- Reconcile MariaDB JSON/BLOB and BOOLEAN/tinyint(1) metadata with decoded values. Preserve actual
  0/1 booleans, wider tinyint values, BIT/YEAR integers, nested JSON, and binary `\\x` hex output.
- Decode DECIMAL/NUMERIC through Decimal. Emit a JSON number only when its serialized floating-point
  text round-trips unchanged; otherwise keep every digit as a string. PostgreSQL may normalize
  trailing-zero scale, so tests must not assert insignificant trailing zeros.
- Preserve portable row/table schemas, statement order, transaction rollback, provision/seed
  conflict handling, and all-string CSV/Excel exports. Publish exports after SQL succeeds.
- Never recreate a missing database during an ordinary query. Creation is explicit through provision.
- Run `PYTHONPATH=sdk/python python -m unittest discover -s packages/builtin/tests -v` with
  `RUNINATOR_TEST_POSTGRES_URL` and `RUNINATOR_TEST_MARIADB_URL` for decode changes. The local
  databases are defined by `../tests/docker-compose.yml`.
