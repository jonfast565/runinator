import csv
import tempfile
import unittest
from decimal import Decimal
from pathlib import Path

import apsw
from helpers import RecordingContext, provider

DB = provider("db")


class DatabaseTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.root = Path(self.directory.name)
        self.context = RecordingContext(self.root)
        self.connection = f"sqlite://{self.root / 'data.sqlite'}"
        self.parameters = {"engine": "sqlite", "connection": self.connection}
        result = DB.provision(
            self.context,
            **self.parameters,
            schema=[
                {
                    "sql": "CREATE TABLE entries(id INTEGER PRIMARY KEY, active BOOLEAN, note TEXT, data BLOB)"
                }
            ],
            seed=[
                {
                    "table": "entries",
                    "rows": [
                        {"id": 1, "active": True, "note": "=a", "data": None},
                        {"id": 2, "active": False, "note": None, "data": None},
                    ],
                }
            ],
        )
        self.assertEqual(
            result,
            {
                "provider": "db",
                "engine": "sqlite",
                "created": True,
                "applied": 1,
                "seeded": 2,
            },
        )

    def tearDown(self):
        self.directory.cleanup()

    def test_typed_rows_empty_metadata_and_binary_precision(self):
        result = DB.query(
            self.context,
            **self.parameters,
            sql="SELECT id,active,note,x'00ff' AS bytes FROM entries WHERE id=?",
            params=[1],
        )
        self.assertEqual(
            result["rows"],
            [{"id": 1, "active": True, "note": "=a", "bytes": "\\x00ff"}],
        )
        self.assertEqual(
            [column["type"] for column in result["columns"]],
            ["integer", "boolean", "string", "binary"],
        )
        empty = DB.query(
            self.context,
            **self.parameters,
            sql="SELECT id,active,note FROM entries WHERE 0",
        )
        self.assertEqual(empty["row_count"], 0)
        self.assertEqual(empty["columns"], result["columns"][:3])
        self.assertEqual(DB.portable(Decimal("0.1")), 0.1)
        self.assertEqual(
            DB.portable(Decimal("12345678901234567890.12345678")),
            "12345678901234567890.12345678",
        )
        self.assertEqual(DB.portable(Decimal("1e999")), "1E+999")

    def test_inspect_counts_and_idempotent_conflict_seed(self):
        inspect = DB.inspect(self.context, **self.parameters)
        self.assertEqual(inspect["table_count"], 1)
        self.assertEqual(
            inspect["tables"][0]["columns"][1],
            {"name": "active", "type": "BOOLEAN", "nullable": True},
        )
        again = DB.provision(
            self.context,
            **self.parameters,
            seed=[
                {
                    "table": "entries",
                    "rows": [{"id": 1, "active": False}],
                    "on_conflict": "ignore",
                }
            ],
        )
        self.assertFalse(again["created"])
        self.assertEqual(again["seeded"], 0)
        changed = DB.execute(
            self.context,
            **self.parameters,
            sql="UPDATE entries SET note=? WHERE id=?",
            params=["hello", 1],
        )
        self.assertEqual(changed["rows_affected"], 1)

    def test_transaction_rolls_back_without_publishing_exports(self):
        statements = [
            {"sql": "INSERT INTO entries VALUES(3,TRUE,'new',NULL)"},
            {"sql": "SELECT * FROM entries"},
            {"sql": "INSERT INTO entries VALUES(1,FALSE,NULL,NULL)"},
        ]
        self.context.events.clear()
        with self.assertRaises(apsw.ConstraintError):
            DB.script(
                self.context,
                **self.parameters,
                statements=statements,
                transaction=True,
                export={"folder": str(self.root / "exports"), "format": "csv"},
            )
        self.assertEqual(
            DB.query(
                self.context, **self.parameters, sql="SELECT count(*) AS n FROM entries"
            )["rows"],
            [{"n": 2}],
        )
        self.assertFalse(
            any(event["type"] == "artifact" for event in self.context.events)
        )
        self.assertFalse((self.root / "exports").exists())

    def test_exports_match_table_strings_and_do_not_execute_formulas(self):
        result = DB.script(
            self.context,
            **self.parameters,
            transaction=True,
            statements=[
                {"name": "report", "sql": "SELECT id,note FROM entries ORDER BY id"},
                {"name": "report", "sql": "SELECT count(*) AS n FROM entries"},
            ],
            export={"folder": str(self.root), "format": "csv", "file_prefix": "db_"},
        )
        self.assertEqual(
            [Path(item["path"]).name for item in result["exports"]],
            ["db_report.csv", "db_report_01.csv"],
        )
        with Path(result["exports"][0]["path"]).open(newline="") as handle:
            self.assertEqual(
                list(csv.reader(handle)), [["id", "note"], ["1", "=a"], ["2", ""]]
            )
        excel = DB.query(
            self.context,
            **self.parameters,
            sql="SELECT note FROM entries WHERE id=1",
            export={"folder": str(self.root), "format": "excel"},
        )
        import openpyxl

        book = openpyxl.load_workbook(excel["exports"][0]["path"])
        self.assertEqual(book.active["A2"].value, "=a")
        self.assertEqual(book.active["A2"].data_type, "s")

    def test_missing_database_and_invalid_statements_fail_without_creating_files(self):
        absent = self.root / "absent.sqlite"
        with self.assertRaises(apsw.CantOpenError):
            DB.query(
                self.context,
                engine="sqlite",
                connection=f"sqlite://{absent}",
                sql="SELECT 1",
            )
        self.assertFalse(absent.exists())
        with self.assertRaises(ValueError):
            DB.script(
                self.context,
                **self.parameters,
                statements=[{"sql": "SELECT 1", "typo": 1}],
            )
        with self.assertRaises(ValueError):
            DB.query(
                self.context, **self.parameters, sql="SELECT 1; DROP TABLE entries"
            )

    def test_binding_parser_excludes_quotes_comments_and_dollar_bodies(self):
        rendered, values = DB._statement(
            "SELECT $2,$1,$2,'$1', $$ $1 $$ /* $2 */ -- $1\n",
            ["first", "second"],
            "postgres",
        )
        self.assertEqual(values, ("second", "first", "second"))
        self.assertEqual(rendered.count("%s"), 3)
        rendered, values = DB._statement(
            "SELECT ?, '?' AS literal, 9 % 2 -- ?\n", [3], "mariadb"
        )
        self.assertEqual(values, (3,))
        self.assertIn("9 %% 2", rendered)
        with self.assertRaises(ValueError):
            DB._statement("SELECT ?", [1, 2], "mariadb")


if __name__ == "__main__":
    unittest.main()
