"""Portable, all-string table exports shared by data providers."""

import csv
import json
from itertools import chain
from pathlib import Path


def stringify(value):
    if value is None:
        return ""
    return (
        value
        if isinstance(value, str)
        else json.dumps(value, ensure_ascii=False, allow_nan=False, separators=(",", ":"))
    )


def file_stem(value):
    value = "".join(
        "_" if character in '<>:"/\\|?*' or ord(character) < 32 else character
        for character in value
    )
    return value.strip().strip(".").strip("'").encode()[:120].decode("utf-8", errors="ignore")


def write_table(path, headers, rows, format, sheet_name=None):
    """Write the same table cells to CSV and Excel without numeric coercion."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    if format == "csv":
        with path.open("w", encoding="utf-8", newline="") as handle:
            writer = csv.writer(handle, lineterminator="\n")
            writer.writerow(headers)
            writer.writerows(rows)
        return "text/csv"
    if format != "excel":
        raise ValueError(f"unsupported export format {format}")
    import openpyxl

    workbook = openpyxl.Workbook()
    sheet = workbook.active
    sheet.title = (
        "".join("_" if c in "\\/*?:[]" else c for c in (sheet_name or "Sheet1"))[:31] or "Sheet1"
    )
    for values in chain([headers], rows):
        sheet.append(values)
        # Excel formulas are data in a workflow export, including cells starting with '='.
        for cell in sheet[sheet.max_row]:
            cell.data_type = "s"
    workbook.save(path)
    return "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"
