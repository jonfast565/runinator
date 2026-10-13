"""Typed db package API."""

from typing import Any, Literal, NotRequired, TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class Column(TypedDict):
    name: str
    native_type: str
    type: str


class TableExport(TypedDict):
    format: str
    name: str
    path: str
    rows: int
    size_bytes: int


class QueryResult(TypedDict, total=False):
    provider: str
    engine: str
    shape: str
    columns: list[Column]
    rows: list[Any]
    headers: list[str]
    row_count: int
    exports: list[TableExport]


class ExportOptions(TypedDict):
    file_prefix: NotRequired[str]
    folder: str
    format: NotRequired[str]
    name: NotRequired[str]


class ExecuteResult(TypedDict, total=False):
    provider: str
    engine: str
    rows_affected: int
    last_insert_id: Any


class ScriptResult(TypedDict, total=False):
    provider: str
    engine: str
    shape: str
    transaction: bool
    steps: list[Any]
    step_count: int
    row_count: int
    rows_affected: int
    exports: list[TableExport]


class ProvisionResult(TypedDict, total=False):
    provider: str
    engine: str
    created: bool
    applied: int
    seeded: int


class SeedTable(TypedDict):
    on_conflict: NotRequired[str]
    rows: list[Any]
    table: str


class TableInfo(TypedDict):
    columns: list[Any]
    name: str
    schema: str


class InspectResult(TypedDict, total=False):
    provider: str
    engine: str
    tables: list[TableInfo]
    table_count: int


@action(error_handler=errors.translate, metadata=_actions["query"])
def query(
    context: Context,
    *,
    engine: Literal["sqlite", "postgres", "mariadb"],
    connection: str,
    name: str | None = None,
    sql: str | None = None,
    params: list[Any] | None = None,
    shape: Literal["rows", "table"] = "rows",
    export: ExportOptions | None = None,
) -> QueryResult:
    """Run a row-returning statement and return the rows, optionally exporting them"""
    return implementation.query(
        context,
        engine=engine,
        connection=connection,
        name=name,
        sql=sql,
        params=params,
        shape=shape,
        export=export,
    )


@action(error_handler=errors.translate, metadata=_actions["execute"])
def execute(
    context: Context,
    *,
    engine: Literal["sqlite", "postgres", "mariadb"],
    connection: str,
    name: str | None = None,
    sql: str | None = None,
    params: list[Any] | None = None,
) -> ExecuteResult:
    """Run a non-query statement (insert, update, delete, or DDL) and return the affected count"""
    return implementation.execute(
        context,
        engine=engine,
        connection=connection,
        name=name,
        sql=sql,
        params=params,
    )


@action(error_handler=errors.translate, metadata=_actions["script"])
def script(
    context: Context,
    *,
    engine: Literal["sqlite", "postgres", "mariadb"],
    connection: str,
    statements: list[Any],
    transaction: bool = False,
    shape: Literal["rows", "table"] = "rows",
    export: ExportOptions | None = None,
) -> ScriptResult:
    """Run an ordered list of statements, optionally in a single transaction"""
    return implementation.script(
        context,
        engine=engine,
        connection=connection,
        statements=statements,
        transaction=transaction,
        shape=shape,
        export=export,
    )


@action(error_handler=errors.translate, metadata=_actions["provision"])
def provision(
    context: Context,
    *,
    engine: Literal["sqlite", "postgres", "mariadb"],
    connection: str,
    admin_connection: str | None = None,
    database: str | None = None,
    schema: list[Any] | None = None,
    seed: list[SeedTable] | None = None,
) -> ProvisionResult:
    """Ensure the database exists, apply schema statements, then seed rows"""
    return implementation.provision(
        context,
        engine=engine,
        connection=connection,
        admin_connection=admin_connection,
        database=database,
        schema=schema,
        seed=seed,
    )


@action(error_handler=errors.translate, metadata=_actions["inspect"])
def inspect(
    context: Context,
    *,
    engine: Literal["sqlite", "postgres", "mariadb"],
    connection: str,
) -> InspectResult:
    """List tables and their columns"""
    return implementation.inspect(
        context,
        engine=engine,
        connection=connection,
    )
