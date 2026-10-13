"""Typed aws package API."""

from typing import Any, Literal, TypedDict

import errors
import implementation
from runinator_sdk import Context, action, manifest_actions

_actions = manifest_actions(__file__)


class Artifact(TypedDict):
    metadata: dict[str, Any]
    mime_type: str
    name: str
    size_bytes: int
    uri: str


class DynamoDumpResult(TypedDict, total=False):
    provider: str
    service: str
    rows: int
    artifact: Artifact


@action(error_handler=errors.translate, metadata=_actions["dynamo_dump"])
def dynamo_dump(
    context: Context,
    *,
    table_name: str,
    dump_folder: str,
    region: str | None = None,
    query_type: Literal["query", "partiql"] = "query",
    key_condition_expression: str | None = None,
    partiql_statement: str | None = None,
    format: Literal["excel", "csv"] = "excel",
    index_name: str | None = None,
    filter_expression: str | None = None,
    projection_expression: str | None = None,
    file_name: str | None = None,
    sheet_name: str | None = None,
    limit: int | None = None,
    consistent_read: bool | None = None,
    scan_index_forward: bool | None = None,
    expression_attribute_values: dict[str, Any] | None = None,
    expression_attribute_names: dict[str, str] | None = None,
    partiql_parameters: list[Any] | None = None,
) -> DynamoDumpResult:
    """Export DynamoDB rows to an artifact"""
    return implementation.dynamo_dump(
        context,
        table_name=table_name,
        dump_folder=dump_folder,
        region=region,
        query_type=query_type,
        key_condition_expression=key_condition_expression,
        partiql_statement=partiql_statement,
        format=format,
        index_name=index_name,
        filter_expression=filter_expression,
        projection_expression=projection_expression,
        file_name=file_name,
        sheet_name=sheet_name,
        limit=limit,
        consistent_read=consistent_read,
        scan_index_forward=scan_index_forward,
        expression_attribute_values=expression_attribute_values,
        expression_attribute_names=expression_attribute_names,
        partiql_parameters=partiql_parameters,
    )
