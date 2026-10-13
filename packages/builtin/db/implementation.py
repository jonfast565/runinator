"""Database actions with explicit dialect metadata and portable JSON values."""

import datetime
import json
import math
import re
import uuid
from contextlib import contextmanager
from dataclasses import dataclass
from decimal import Decimal
from pathlib import Path
from urllib.parse import urlsplit, urlunsplit

from runinator_sdk.table_export import file_stem, stringify, write_table

_KIND_NAMES = {
    "boolean": {"BOOL", "BOOLEAN"},
    "integer": {
        "INT2",
        "INT4",
        "INT8",
        "SMALLINT",
        "INTEGER",
        "INT",
        "BIGINT",
        "TINYINT",
        "MEDIUMINT",
        "SERIAL",
        "BIGSERIAL",
        "OID",
        "BIT",
        "YEAR",
    },
    "number": {
        "FLOAT4",
        "FLOAT8",
        "FLOAT",
        "DOUBLE",
        "REAL",
        "NUMERIC",
        "DECIMAL",
        "NEWDECIMAL",
    },
    "datetime": {"DATE", "TIME", "TIMETZ", "TIMESTAMP", "TIMESTAMPTZ", "DATETIME"},
    "json": {"JSON", "JSONB"},
    "binary": {
        "BYTEA",
        "BLOB",
        "BINARY",
        "VARBINARY",
        "TINYBLOB",
        "MEDIUMBLOB",
        "LONGBLOB",
    },
    "string": {
        "TEXT",
        "VARCHAR",
        "CHAR",
        "BPCHAR",
        "NAME",
        "UUID",
        "TINYTEXT",
        "MEDIUMTEXT",
        "LONGTEXT",
        "ENUM",
        "SET",
    },
    "null": {"NULL"},
}


def portable(value):
    if isinstance(value, Decimal):
        number = float(value)
        return (
            number
            if math.isfinite(number) and Decimal(str(number)) == value
            else str(value)
        )
    if isinstance(value, float) and not math.isfinite(value):
        return None
    if isinstance(value, datetime.datetime):
        return value.replace(tzinfo=value.tzinfo or datetime.UTC).isoformat()
    if isinstance(value, (datetime.date, datetime.time)):
        return value.isoformat()
    if isinstance(value, datetime.timedelta):
        total = int(value.total_seconds())
        sign = "-" if total < 0 else ""
        hours, remainder = divmod(abs(total), 3600)
        minutes, seconds = divmod(remainder, 60)
        return f"{sign}{hours:02}:{minutes:02}:{seconds:02}"
    if isinstance(value, (bytes, bytearray, memoryview)):
        return "\\x" + bytes(value).hex()
    if isinstance(value, uuid.UUID):
        return str(value)
    if isinstance(value, dict):
        return {key: portable(item) for key, item in value.items()}
    if isinstance(value, (list, tuple)):
        return [portable(item) for item in value]
    return value


def _kind(native):
    name = native.upper().removesuffix(" UNSIGNED")
    return next(
        (kind for kind, names in _KIND_NAMES.items() if name in names), "unknown"
    )


def _sqlite_type(declared, value):
    if declared:
        upper = declared.upper()
        if "BOOL" in upper:
            return "BOOLEAN"
        if "INT" in upper:
            return "INTEGER"
        if any(token in upper for token in ("CHAR", "CLOB", "TEXT")):
            return "TEXT"
        if any(token in upper for token in ("REAL", "FLOA", "DOUB")):
            return "REAL"
        if "BLOB" in upper:
            return "BLOB"
    if value is None:
        return "NULL"
    if isinstance(value, int):
        return "INTEGER"
    if isinstance(value, float):
        return "REAL"
    if isinstance(value, bytes):
        return "BLOB"
    return "TEXT"


def _parameter(value, engine):
    if not isinstance(value, (dict, list)):
        return value
    if engine == "postgres":
        from psycopg.types.json import Jsonb

        return Jsonb(value)
    return json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"))


def _statement(sql, params, engine):
    if not isinstance(sql, str) or not sql.strip():
        raise ValueError("statement requires nonempty SQL")
    values = [_parameter(value, engine) for value in (params or [])]
    if engine == "sqlite":
        return sql, tuple(values)
    # Quoted strings, identifiers, comments and dollar-quoted bodies cannot contain bindings.
    token = re.compile(
        r"'(?:''|[^'])*'|\"(?:\"\"|[^\"])*\"|`(?:``|[^`])*`|--[^\n]*|/\*[\s\S]*?\*/|\$(?P<tag>[A-Za-z_][A-Za-z_0-9]*|)\$[\s\S]*?\$(?P=tag)\$|\$\d+|\?"
    )
    selected = []
    position = 0
    if values:
        sql = sql.replace("%", "%%")

    def replace(match):
        nonlocal position
        text = match.group(0)
        if engine == "postgres" and re.fullmatch(r"\$\d+", text):
            index = int(text[1:]) - 1
            if not 0 <= index < len(values):
                raise ValueError("SQL parameter index is out of range")
            selected.append(values[index])
            return "%s"
        if engine == "mariadb" and text == "?":
            if position >= len(values):
                raise ValueError("SQL parameter count does not match")
            selected.append(values[position])
            position += 1
            return "%s"
        return text

    rendered = token.sub(replace, sql)
    if engine == "mariadb" and position != len(values):
        raise ValueError("SQL parameter count does not match")
    return rendered, tuple(selected or values)


@dataclass
class Result:
    columns: list
    rows: list
    rows_affected: int
    last_insert_id: object

    @property
    def returns_rows(self):
        return bool(self.columns)


def _mysql_column(field, value):
    from pymysql.constants import FIELD_TYPE, FLAG

    types = {
        FIELD_TYPE.DECIMAL: "DECIMAL",
        FIELD_TYPE.NEWDECIMAL: "DECIMAL",
        FIELD_TYPE.TINY: "TINYINT",
        FIELD_TYPE.SHORT: "SMALLINT",
        FIELD_TYPE.LONG: "INT",
        FIELD_TYPE.LONGLONG: "BIGINT",
        FIELD_TYPE.INT24: "MEDIUMINT",
        FIELD_TYPE.FLOAT: "FLOAT",
        FIELD_TYPE.DOUBLE: "DOUBLE",
        FIELD_TYPE.NULL: "NULL",
        FIELD_TYPE.TIMESTAMP: "TIMESTAMP",
        FIELD_TYPE.DATE: "DATE",
        FIELD_TYPE.TIME: "TIME",
        FIELD_TYPE.DATETIME: "DATETIME",
        FIELD_TYPE.YEAR: "YEAR",
        FIELD_TYPE.BIT: "BIT",
        FIELD_TYPE.JSON: "JSON",
        FIELD_TYPE.ENUM: "ENUM",
        FIELD_TYPE.SET: "SET",
    }
    native = types.get(field.type_code)
    if native is None:
        native = (
            "BLOB"
            if field.charsetnr == 63 or field.flags & FLAG.BINARY
            else "TEXT"
            if field.type_code in (249, 250, 251, 252)
            else "VARCHAR"
        )
    if native == "TINYINT" and field.length == 1:
        native = "BOOLEAN"
    elif (
        native in ("TINYINT", "SMALLINT", "MEDIUMINT", "INT", "BIGINT")
        and field.flags & FLAG.UNSIGNED
    ):
        native += " UNSIGNED"
    kind = _kind(native)
    if native == "BOOLEAN" and value not in (None, 0, 1):
        kind = "integer"
    if native == "BLOB" and isinstance(value, (str, bytes)):
        try:
            if isinstance(json.loads(value), (dict, list)):
                kind = "json"
        except (ValueError, UnicodeDecodeError):
            pass
    return {"name": field.name, "type": kind, "native_type": native}


def _decode(value, column, engine):
    native = column["native_type"]
    if value is None:
        return None
    if native == "BOOLEAN" and column["type"] == "boolean":
        return bool(value) if value in (0, 1) else portable(value)
    if engine == "mariadb" and native == "BIT" and isinstance(value, bytes):
        return int.from_bytes(value, "big")
    if column["type"] == "json" and isinstance(value, (str, bytes)):
        return portable(json.loads(value))
    if engine == "mariadb" and column["type"] == "binary" and isinstance(value, str):
        return portable(value.encode("utf-8"))
    return portable(value)


class Session:
    def __init__(self, engine, connection, context, create=False):
        self.engine, self.context = engine, context
        self.transaction = False
        if engine == "sqlite":
            import apsw

            filename = connection.removeprefix("sqlite://").removeprefix("sqlite:")
            if filename == "/:memory:":
                filename = ":memory:"
            flags = apsw.SQLITE_OPEN_READWRITE | apsw.SQLITE_OPEN_URI
            if create or filename == ":memory:":
                flags |= apsw.SQLITE_OPEN_CREATE
            self.connection = apsw.Connection(filename, flags=flags)
            self.connection.set_busy_timeout(
                max(1, int(context.deadline_seconds * 1000))
            )

            def interrupted():
                try:
                    context.checkpoint()
                    return False
                except (TimeoutError, InterruptedError):
                    return True

            self.connection.set_progress_handler(interrupted, 1000)
        elif engine == "postgres":
            import psycopg

            self.connection = psycopg.connect(
                connection,
                connect_timeout=max(1, math.ceil(context.deadline_seconds)),
                autocommit=True,
            )
        elif engine == "mariadb":
            import pymysql

            parsed = urlsplit(connection)
            from urllib.parse import parse_qs, unquote

            options = parse_qs(parsed.query)
            self.connection = pymysql.connect(
                host=parsed.hostname or "localhost",
                port=parsed.port or 3306,
                user=unquote(parsed.username or ""),
                password=unquote(parsed.password or ""),
                database=unquote(parsed.path.lstrip("/")),
                charset=options.get("charset", ["utf8mb4"])[0],
                connect_timeout=max(1, math.ceil(context.deadline_seconds)),
                read_timeout=max(1, math.ceil(context.deadline_seconds)),
                write_timeout=max(1, math.ceil(context.deadline_seconds)),
                autocommit=True,
            )
        else:
            raise ValueError(f"unsupported database engine {engine}")

    def execute(self, sql, params=None):
        self.context.checkpoint()
        sql, bindings = _statement(sql, params, self.engine)
        if self.engine == "sqlite":
            import apsw.ext

            details = apsw.ext.query_info(self.connection, sql, bindings)
            if details.query_remaining and details.query_remaining.strip():
                raise ValueError(
                    "each statement must contain exactly one SQL statement"
                )
            before = self.connection.total_changes()
            raw = list(self.connection.execute(sql, bindings))
            columns = [
                {
                    "name": name,
                    "native_type": _sqlite_type(
                        declared, raw[0][index] if raw else None
                    ),
                }
                for index, (name, declared) in enumerate(details.description)
            ]
            for column in columns:
                column["type"] = _kind(column["native_type"])
            affected = (
                self.connection.changes()
                if self.connection.total_changes() != before
                else 0
            )
            identifier = self.connection.last_insert_rowid() or None
        else:
            with self.connection.cursor() as cursor:
                if self.engine == "postgres":
                    cursor.execute(
                        "SELECT set_config('statement_timeout', %s, false)",
                        (str(max(1, int(self.context.deadline_seconds * 1000))),),
                    )
                cursor.execute(sql, bindings or None)
                description = cursor.description
                fields = getattr(getattr(cursor, "_result", None), "fields", [])
                raw = cursor.fetchall() if description else []
                if self.engine == "postgres":
                    import psycopg

                    columns = []
                    for field in description or []:
                        info = psycopg.postgres.types.get(field.type_code)
                        native = info.name.upper() if info else f"OID:{field.type_code}"
                        columns.append(
                            {
                                "name": field.name,
                                "type": _kind(native),
                                "native_type": native,
                            }
                        )
                    identifier = None
                else:
                    columns = [
                        _mysql_column(field, raw[0][index] if raw else None)
                        for index, field in enumerate(fields)
                    ]
                    identifier = cursor.lastrowid or None
                affected = max(cursor.rowcount, 0)
        rows = [
            [_decode(value, column, self.engine) for value, column in zip(row, columns)]
            for row in raw
        ]
        self.context.checkpoint()
        return Result(columns, rows, affected, portable(identifier))

    @contextmanager
    def atomic(self):
        self.execute("BEGIN")
        self.transaction = True
        try:
            yield self
            self.execute("COMMIT")
        except BaseException:
            # Rollback must still run after the deadline or cancellation check failed.
            if self.engine == "sqlite":
                self.connection.execute("ROLLBACK")
            else:
                self.connection.rollback()
            raise
        finally:
            self.transaction = False

    def close(self):
        self.connection.close()

    def __enter__(self):
        return self

    def __exit__(self, *exception):
        self.close()


def _rowset(result, shape):
    names = [column["name"] for column in result.columns]
    if shape == "table":
        return {
            "headers": names,
            "rows": [[stringify(value) for value in row] for row in result.rows],
            "row_count": len(result.rows),
        }
    if shape != "rows":
        raise ValueError(f"unsupported result shape {shape}")
    return {
        "columns": result.columns,
        "rows": [dict(zip(names, row)) for row in result.rows],
        "row_count": len(result.rows),
    }


def _export(context, result, spec, fallback, used, index=0):
    display = spec.get("name") if spec.get("name") is not None else fallback
    stem = file_stem(display) or f"statement_{index + 1:02}"
    prefix = spec.get("file_prefix") or ""
    if Path(prefix).name != prefix:
        raise ValueError("file_prefix must not contain path separators")
    stem = prefix + stem
    count = used.get(stem, 0)
    used[stem] = count + 1
    stem = stem if count == 0 else f"{stem}_{count:02}"
    format = spec.get("format", "excel")
    path = Path(spec["folder"]) / f"{stem}.{'csv' if format == 'csv' else 'xlsx'}"
    mime = write_table(
        path,
        [column["name"] for column in result.columns],
        [[stringify(value) for value in row] for row in result.rows],
        format,
        display,
    )
    rows, size = len(result.rows), path.stat().st_size
    context.emit(
        {
            "type": "artifact",
            "name": path.name,
            "mime_type": mime,
            "size_bytes": size,
            "uri": str(path),
            "metadata": {
                "provider": "db",
                "statement_name": display,
                "rows": rows,
                "format": format,
            },
        }
    )
    return {
        "name": display,
        "rows": rows,
        "path": str(path),
        "format": format,
        "size_bytes": size,
    }


def query(
    context,
    *,
    engine,
    connection,
    sql=None,
    params=None,
    name=None,
    shape="rows",
    export=None,
):
    with Session(engine, connection, context) as session:
        result = session.execute(sql, params)
        if not result.returns_rows:
            raise ValueError("query requires a row-returning SQL statement")
    output = {
        "provider": "db",
        "engine": engine,
        "shape": shape,
        **_rowset(result, shape),
    }
    if export:
        output["exports"] = [_export(context, result, export, name or "query", {})]
    context.message(f"Returned {len(result.rows)} row(s)")
    return output


def execute(context, *, engine, connection, sql=None, params=None, name=None):
    with Session(engine, connection, context) as session:
        result = session.execute(sql, params)
    context.message(f"Affected {result.rows_affected} row(s)")
    return {
        "provider": "db",
        "engine": engine,
        "rows_affected": result.rows_affected,
        "last_insert_id": result.last_insert_id,
    }


def _fields(statement):
    unknown = statement.keys() - {"name", "sql", "params"}
    if unknown:
        raise ValueError(f"unknown statement field {next(iter(unknown))}")
    return statement.get("sql"), statement.get("params")


def script(
    context,
    *,
    engine,
    connection,
    statements,
    transaction=False,
    shape="rows",
    export=None,
):
    if not statements:
        raise ValueError("statements must not be empty")
    steps, exports, used, row_results = [], [], {}, []
    with Session(engine, connection, context) as session:

        def run():
            for index, statement in enumerate(statements):
                name = statement.get("name") or f"statement_{index + 1:02}"
                result = session.execute(*_fields(statement))
                if result.returns_rows:
                    step = {"name": name, "kind": "rows", **_rowset(result, shape)}
                    row_results.append((index, name, result, step))
                else:
                    step = {
                        "name": name,
                        "kind": "affected",
                        "rows_affected": result.rows_affected,
                        "last_insert_id": result.last_insert_id,
                    }
                steps.append(step)

        if transaction:
            with session.atomic():
                run()
        else:
            run()
    if export:
        for index, name, result, step in row_results:
            step["export"] = _export(context, result, export, name, used, index)
            exports.append(step["export"])
    context.message(f"Ran {len(steps)} statement(s)")
    return {
        "provider": "db",
        "engine": engine,
        "shape": shape,
        "transaction": transaction,
        "steps": steps,
        "step_count": len(steps),
        "row_count": sum(step.get("row_count", 0) for step in steps),
        "rows_affected": sum(step.get("rows_affected", 0) for step in steps),
        "exports": exports,
    }


_INSPECT_SQL = {
    "sqlite": "SELECT '' AS table_schema,m.name AS table_name,p.name AS column_name,p.type AS data_type,CASE p.\"notnull\" WHEN 0 THEN 'YES' ELSE 'NO' END AS is_nullable FROM sqlite_master m JOIN pragma_table_info(m.name) p WHERE m.type='table' AND m.name NOT LIKE 'sqlite_%' ORDER BY m.name,p.cid",
    "postgres": "SELECT table_schema,table_name,column_name,data_type,is_nullable FROM information_schema.columns WHERE table_schema NOT IN ('pg_catalog','information_schema') ORDER BY table_schema,table_name,ordinal_position",
    "mariadb": "SELECT CAST(table_schema AS CHAR) AS table_schema,CAST(table_name AS CHAR) AS table_name,CAST(column_name AS CHAR) AS column_name,CAST(data_type AS CHAR) AS data_type,CAST(is_nullable AS CHAR) AS is_nullable FROM information_schema.columns WHERE table_schema=DATABASE() ORDER BY table_name,ordinal_position",
}


def inspect(context, *, engine, connection):
    with Session(engine, connection, context) as session:
        result = session.execute(_INSPECT_SQL[engine])
    tables = []
    for row in _rowset(result, "rows")["rows"]:
        schema, name = row["table_schema"], row["table_name"]
        if (
            not tables
            or tables[-1]["name"] != name
            or tables[-1].get("schema", "") != schema
        ):
            table = {"name": name, "columns": []}
            if schema:
                table["schema"] = schema
            tables.append(table)
        tables[-1]["columns"].append(
            {
                "name": row["column_name"],
                "type": row["data_type"],
                "nullable": row["is_nullable"].upper() == "YES",
            }
        )
    context.message(f"Found {len(tables)} table(s)")
    return {
        "provider": "db",
        "engine": engine,
        "tables": tables,
        "table_count": len(tables),
    }


def _quote(identifier, engine):
    if not isinstance(identifier, str) or not identifier:
        raise ValueError("SQL identifier must not be empty")
    delimiter = "`" if engine == "mariadb" else '"'
    return delimiter + identifier.replace(delimiter, delimiter * 2) + delimiter


def provision(
    context,
    *,
    engine,
    connection,
    admin_connection=None,
    database=None,
    schema=None,
    seed=None,
):
    created = False
    if engine == "sqlite":
        filename = connection.removeprefix("sqlite://").removeprefix("sqlite:")
        created = filename == ":memory:" or not Path(filename).exists()
        if filename != ":memory:":
            Path(filename).parent.mkdir(parents=True, exist_ok=True)
        with Session(engine, connection, context, create=True):
            pass
    else:
        parsed = urlsplit(connection)
        target = database or parsed.path.lstrip("/")
        if not target:
            raise ValueError("database name is required")
        maintenance = admin_connection or urlunsplit(
            parsed._replace(
                path="/postgres" if engine == "postgres" else "/information_schema"
            )
        )
        with Session(engine, maintenance, context) as session:
            exists = session.execute(
                "SELECT 1 FROM pg_database WHERE datname=$1"
                if engine == "postgres"
                else "SELECT 1 FROM information_schema.schemata WHERE schema_name=?",
                [target],
            )
            if not exists.rows:
                session.execute("CREATE DATABASE " + _quote(target, engine))
                created = True
    with Session(engine, connection, context) as session:
        if schema:
            with session.atomic():
                for statement in schema:
                    session.execute(*_fields(statement))
        seeded = 0
        if seed:
            with session.atomic():
                for group in seed:
                    conflict = group.get("on_conflict", "error")
                    if conflict not in ("error", "ignore"):
                        raise ValueError("on_conflict must be error or ignore")
                    for row in group["rows"]:
                        if not row:
                            raise ValueError("seed rows must have at least one column")
                        names = sorted(row)
                        prefix = (
                            "INSERT OR IGNORE"
                            if engine == "sqlite" and conflict == "ignore"
                            else "INSERT IGNORE"
                            if engine == "mariadb" and conflict == "ignore"
                            else "INSERT"
                        )
                        placeholders = [
                            f"${index + 1}" if engine == "postgres" else "?"
                            for index in range(len(names))
                        ]
                        sql = f"{prefix} INTO {_quote(group['table'], engine)} ({','.join(_quote(name, engine) for name in names)}) VALUES ({','.join(placeholders)})"
                        if engine == "postgres" and conflict == "ignore":
                            sql += " ON CONFLICT DO NOTHING"
                        seeded += session.execute(
                            sql, [row[name] for name in names]
                        ).rows_affected
    context.message(
        f"Database {'created' if created else 'already present'}; applied {len(schema or [])} schema statement(s), seeded {seeded} row(s)"
    )
    return {
        "provider": "db",
        "engine": engine,
        "created": created,
        "applied": len(schema or []),
        "seeded": seeded,
    }
