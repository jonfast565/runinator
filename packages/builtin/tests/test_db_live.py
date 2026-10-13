import psycopg
import pymysql

"""Set RUNINATOR_TEST_POSTGRES_URL / RUNINATOR_TEST_MARIADB_URL to run live dialect tests."""

import os
import tempfile
import unittest
from pathlib import Path

from helpers import RecordingContext, provider

DB = provider("db")


class LiveDatabaseTests(unittest.TestCase):
    def run_dialect(self, engine, url):
        with tempfile.TemporaryDirectory() as directory:
            context = RecordingContext(directory)
            parameters = {"engine": engine, "connection": url}
            types = (
                "active BOOLEAN, counter SMALLINT, doc JSON, exact DECIMAL(38,8), raw BYTEA"
                if engine == "postgres"
                else "active BOOLEAN, counter TINYINT(1), doc JSON, exact DECIMAL(38,8), raw BLOB"
            )
            provision = DB.provision(
                context,
                **parameters,
                schema=[
                    {"sql": "DROP TABLE IF EXISTS package_parity"},
                    {
                        "sql": f"CREATE TABLE package_parity(id INTEGER PRIMARY KEY,{types})"
                    },
                ],
                seed=[
                    {
                        "table": "package_parity",
                        "rows": [
                            {
                                "id": 1,
                                "active": True,
                                "counter": 4,
                                "doc": {"nested": [1, True]},
                                "exact": "12345678901234567890.12345678",
                                "raw": None,
                            }
                        ],
                    }
                ],
            )
            self.assertEqual(provision["seeded"], 1)
            result = DB.query(context, **parameters, sql="SELECT * FROM package_parity")
            self.assertEqual(
                result["rows"][0],
                {
                    "id": 1,
                    "active": True,
                    "counter": 4,
                    "doc": {"nested": [1, True]},
                    "exact": "12345678901234567890.12345678",
                    "raw": None,
                },
            )
            kinds = {column["name"]: column["type"] for column in result["columns"]}
            self.assertEqual(kinds["active"], "boolean")
            self.assertEqual(kinds["counter"], "integer")
            self.assertEqual(kinds["doc"], "json")
            self.assertEqual(kinds["raw"], "binary")
            empty = DB.query(
                context, **parameters, sql="SELECT * FROM package_parity WHERE id=0"
            )
            self.assertEqual(
                [column["name"] for column in empty["columns"]],
                [column["name"] for column in result["columns"]],
            )
            placeholder = "$1" if engine == "postgres" else "?"
            self.assertEqual(
                DB.query(
                    context,
                    **parameters,
                    sql=f"SELECT id FROM package_parity WHERE active={placeholder}",
                    params=[True],
                )["rows"],
                [{"id": 1}],
            )
            with self.assertRaises(
                psycopg.IntegrityError
                if engine == "postgres"
                else pymysql.IntegrityError
            ):
                DB.script(
                    context,
                    **parameters,
                    transaction=True,
                    statements=[
                        {"sql": "INSERT INTO package_parity(id) VALUES(2)"},
                        {"sql": "INSERT INTO package_parity(id) VALUES(1)"},
                    ],
                )
            self.assertEqual(
                DB.query(
                    context,
                    **parameters,
                    sql="SELECT count(*) AS n FROM package_parity",
                )["rows"],
                [{"n": 1}],
            )
            ignored = DB.provision(
                context,
                **parameters,
                seed=[
                    {
                        "table": "package_parity",
                        "rows": [{"id": 1}],
                        "on_conflict": "ignore",
                    }
                ],
            )
            self.assertEqual(ignored["seeded"], 0)
            inspection = DB.inspect(context, **parameters)
            self.assertTrue(
                any(table["name"] == "package_parity" for table in inspection["tables"])
            )
            table = DB.query(
                context,
                **parameters,
                sql="SELECT id,active FROM package_parity",
                shape="table",
                export={"folder": directory, "format": "csv"},
            )
            self.assertEqual(table["rows"], [["1", "true"]])
            self.assertTrue(Path(table["exports"][0]["path"]).is_file())
            binary_sql = (
                "SELECT '\\x00ff'::bytea AS raw,0.1::numeric AS amount"
                if engine == "postgres"
                else "SELECT x'00ff' AS raw,CAST(0.1 AS DECIMAL(2,1)) AS amount"
            )
            self.assertEqual(
                DB.query(context, **parameters, sql=binary_sql)["rows"],
                [{"raw": "\\x00ff", "amount": 0.1}],
            )
            DB.execute(context, **parameters, sql="DROP TABLE package_parity")

    @unittest.skipUnless(
        os.environ.get("RUNINATOR_TEST_POSTGRES_URL"), "requires live PostgreSQL URL"
    )
    def test_postgres_actions_and_exact_decoding(self):
        self.run_dialect("postgres", os.environ["RUNINATOR_TEST_POSTGRES_URL"])

    @unittest.skipUnless(
        os.environ.get("RUNINATOR_TEST_MARIADB_URL"), "requires live MariaDB URL"
    )
    def test_mariadb_actions_and_wire_metadata(self):
        self.run_dialect("mariadb", os.environ["RUNINATOR_TEST_MARIADB_URL"])


if __name__ == "__main__":
    unittest.main()
