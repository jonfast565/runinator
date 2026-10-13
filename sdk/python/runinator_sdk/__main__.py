import argparse
import importlib
import json
import sys
from pathlib import Path

from . import describe

parser = argparse.ArgumentParser()
parser.add_argument("command", choices=["describe"])
parser.add_argument("module")
parser.add_argument("--name", required=True)
parser.add_argument("--namespace", required=True)
parser.add_argument("--provider")
parser.add_argument("--directory", default=".")
args = parser.parse_args()
sys.path.insert(0, str(Path(args.directory).resolve()))
json.dump(
    describe(
        importlib.import_module(args.module),
        name=args.name,
        namespace=args.namespace,
        provider_name=args.provider,
    ),
    sys.stdout,
    allow_nan=False,
    indent=2,
)
sys.stdout.write("\n")
