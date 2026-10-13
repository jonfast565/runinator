import base64
import json
import os
from decimal import Decimal
from pathlib import Path

import boto3
import errors
from boto3.dynamodb.types import TypeSerializer
from botocore.config import Config
from runinator_sdk.table_export import file_stem, stringify, write_table


def _attribute(value):
    """Accept typed DynamoDB values as well as ordinary JSON parameters."""
    if isinstance(value, dict):
        normalized = {key.upper(): item for key, item in value.items()}
        for key in ("S", "N", "BOOL", "NULL", "B", "SS", "NS", "BS", "L", "M"):
            if key not in normalized:
                continue
            item = normalized[key]
            if key == "N":
                return {key: str(item)}
            if key == "NS":
                return {key: [str(number) for number in item]}
            if key in ("B", "BS"):
                return {
                    key: base64.b64decode(item, validate=True)
                    if key == "B"
                    else [base64.b64decode(part, validate=True) for part in item]
                }
            if key == "L":
                return {key: [_attribute(part) for part in item]}
            if key == "M":
                return {key: {name: _attribute(part) for name, part in item.items()}}
            return {key: item}

    def decimalize(item):
        if isinstance(item, float):
            return Decimal(str(item))
        if isinstance(item, list):
            return [decimalize(part) for part in item]
        if isinstance(item, dict):
            return {key: decimalize(part) for key, part in item.items()}
        return item

    return TypeSerializer().serialize(decimalize(value))


def _value(attribute):
    """Numbers retain exact DynamoDB digits; binary values use base64."""
    if "S" in attribute:
        return attribute["S"]
    if "N" in attribute:
        return attribute["N"]
    if "BOOL" in attribute:
        return attribute["BOOL"]
    if "NULL" in attribute:
        return None
    if "B" in attribute:
        return base64.b64encode(attribute["B"]).decode("ascii")
    if "SS" in attribute:
        return attribute["SS"]
    if "NS" in attribute:
        return attribute["NS"]
    if "BS" in attribute:
        return [base64.b64encode(value).decode("ascii") for value in attribute["BS"]]
    if "L" in attribute:
        return [_value(value) for value in attribute["L"]]
    if "M" in attribute:
        return {key: _value(value) for key, value in attribute["M"].items()}
    raise ValueError("unsupported DynamoDB attribute value")


def dynamo_dump(
    context,
    *,
    table_name,
    dump_folder,
    region=None,
    query_type="query",
    key_condition_expression=None,
    partiql_statement=None,
    format="excel",
    index_name=None,
    filter_expression=None,
    projection_expression=None,
    expression_attribute_values=None,
    expression_attribute_names=None,
    file_name=None,
    sheet_name=None,
    limit=None,
    consistent_read=None,
    scan_index_forward=None,
    partiql_parameters=None,
):
    if query_type not in ("query", "partiql"):
        raise ValueError("query_type must be query or partiql")
    if query_type == "query" and key_condition_expression is None:
        raise errors.MISSING_KEY_CONDITION.error()
    if query_type == "partiql" and partiql_statement is None:
        raise errors.MISSING_PARTIQL_STATEMENT.error()
    credentials = {}
    if context.request.get("execution_profile") is not None:
        exported = json.loads(
            context.exec(
                ["aws", "configure", "export-credentials", "--format", "process"]
            )["stdout"]
        )
        credentials = {
            "aws_access_key_id": exported["AccessKeyId"],
            "aws_secret_access_key": exported["SecretAccessKey"],
        }
        if exported.get("SessionToken"):
            credentials["aws_session_token"] = exported["SessionToken"]
    region = (
        region
        or os.environ.get("AWS_REGION")
        or os.environ.get("AWS_DEFAULT_REGION")
        or "us-east-1"
    )
    client = boto3.client(
        "dynamodb",
        region_name=region,
        **credentials,
        config=Config(
            connect_timeout=context.deadline_seconds,
            read_timeout=context.deadline_seconds,
            retries={"total_max_attempts": 1},
        ),
    )
    operation = "execute_statement" if query_type == "partiql" else "query"
    arguments = (
        {"Statement": partiql_statement}
        if query_type == "partiql"
        else {
            "TableName": table_name,
            "KeyConditionExpression": key_condition_expression,
        }
    )
    if query_type == "partiql":
        if partiql_parameters:
            arguments["Parameters"] = [
                _attribute(value) for value in partiql_parameters
            ]
    else:
        for key, value in {
            "IndexName": index_name,
            "FilterExpression": filter_expression,
            "ProjectionExpression": projection_expression,
            "ExpressionAttributeValues": {
                key: _attribute(value)
                for key, value in (expression_attribute_values or {}).items()
            },
            "ExpressionAttributeNames": expression_attribute_names,
            "ScanIndexForward": scan_index_forward,
        }.items():
            if value is not None and value != {}:
                arguments[key] = value
    if limit is not None and limit > 0:
        arguments["Limit"] = limit
    if consistent_read is not None:
        arguments["ConsistentRead"] = consistent_read
    rows, seen = [], set()
    try:
        while True:
            context.checkpoint()
            response = getattr(client, operation)(**arguments)
            rows.extend(
                {key: _value(value) for key, value in row.items()}
                for row in response.get("Items", [])
            )
            cursor = (
                response.get("NextToken")
                if query_type == "partiql"
                else response.get("LastEvaluatedKey")
            )
            if not cursor:
                break
            encoded = repr(cursor)
            if encoded in seen:
                raise ValueError("DynamoDB repeated a pagination cursor")
            seen.add(encoded)
            arguments[
                "NextToken" if query_type == "partiql" else "ExclusiveStartKey"
            ] = cursor
    finally:
        client.close()
    columns = sorted({key for row in rows for key in row})
    stem = file_stem(file_name or "") or file_stem(table_name)
    if not stem:
        raise ValueError("table_name or file_name must provide an export filename")
    path = Path(dump_folder) / f"{stem}.{'csv' if format == 'csv' else 'xlsx'}"
    mime = write_table(
        path,
        columns,
        [[stringify(row.get(column)) for column in columns] for row in rows],
        format,
        sheet_name or table_name,
    )
    artifact = {
        "name": path.name,
        "mime_type": mime,
        "size_bytes": path.stat().st_size,
        "uri": str(path),
        "metadata": {
            "provider": "AWS",
            "service": "DynamoDB",
            "table_name": table_name,
            "query_type": query_type,
            "rows": len(rows),
            "format": format,
        },
    }
    context.emit({"type": "artifact", **artifact})
    context.message(f"Exported {len(rows)} DynamoDB row(s) to {path}")
    return {
        "provider": "AWS",
        "service": "DynamoDB",
        "rows": len(rows),
        "artifact": artifact,
    }
