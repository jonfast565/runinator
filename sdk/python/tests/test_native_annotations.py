"""Native declarations own schemas; no authored program is evaluated."""

import unittest

from runinator_sdk.native_annotations import infer

FIXTURES = {
    "haskell": (
        "Main.hs",
        """
data Input = Input {name :: Text}
data Output = Output {message :: Text}
greet :: Input -> Context -> IO Output
greet input context = error "must not execute"
""",
    ),
    "ocaml": (
        "main.ml",
        """
type input = { name : string }
type output = { message : string }
let greet (input : input) (context : Runinator.context) : output = failwith "must not execute"
""",
    ),
    "erlang": (
        "main.erl",
        """
-type input() :: #{<<"name">> := binary()}.
-type output() :: #{<<"message">> := binary()}.
-spec greet(input(), runinator:context()) -> output().
greet(Input,Context) -> error(must_not_execute).
""",
    ),
    "ruby": (
        "actions.rbs",
        """
type input = { name: String }
type output = { message: String }
class Actions
  def self.greet: (input, Runinator::Context) -> output
end
""",
    ),
    "php": (
        "actions.php",
        """
<?php
class Input { public string $name; }
class Output { public string $message; }
function greet(Input $input, Runinator\\Context $context): Output { throw new Exception('must not execute'); }
""",
    ),
    "powershell": (
        "main.ps1",
        """
class Input {
 [string] $name
}
class Output {
 [string] $message
}
[OutputType([Output])] function greet {
 param([Input] $input, [RuninatorContext] $context)
 throw 'must not execute'
}
""",
    ),
    "ada": (
        "main.adb",
        """
 subtype NameText is String(1..80);
type Input is record
 name : NameText;
end record;
type Output is record
 message : NameText;
end record;
function Greet(Argument : Input; Services : Runinator.Context) return Output is
begin raise Program_Error; end Greet;
""",
    ),
    "fortran": (
        "main.f90",
        """
type :: Input
 character(80) :: name
end type
type :: Output
 character(80) :: message
end type
function Greet(argument,services) result(answer)
 type(Input), intent(in) :: argument
 type(Context), intent(in) :: services
 type(Output) :: answer
 error stop 'must not execute'
end function
""",
    ),
    "commonlisp": (
        "main.lisp",
        """
(defstruct input (name "" :type string))
(defstruct output (message "" :type string))
(declaim (ftype (function (input runinator:context) output) greet))
(defun greet (input context) (error "must not execute"))
""",
    ),
    "cobol": (
        "main.cob",
        """
identification division.
program-id. greet.
data division.
linkage section.
01 greeting-input.
 05 name pic x(80).
01 greeting-output.
 05 greeting pic x(80).
01 services-context usage pointer.
procedure division using greeting-input services-context returning greeting-output.
 stop run.
end program greet.
""",
    ),
}


class NativeAnnotationTests(unittest.TestCase):
    def manifest(self):
        return {"exports": [{"name": "greet", "handler": "greet"}]}

    def test_native_records_and_signatures(self):
        for family, (path, source) in FIXTURES.items():
            with self.subTest(family=family):
                result = infer({path: source}, self.manifest(), family)
                self.assertEqual(
                    result,
                    [
                        {
                            "name": "greet",
                            "handler": "greet",
                            "input": [
                                {"name": "name", "type": {"type": "string"}, "required": True}
                            ],
                            "output": [
                                {
                                    "name": "greeting" if family == "cobol" else "message",
                                    "type": {"type": "string"},
                                }
                            ],
                        }
                    ],
                )

    def test_signature_edit_updates_types_without_contract_comments(self):
        for family, (path, source) in FIXTURES.items():
            with self.subTest(family=family):
                changes = {
                    "haskell": ("name :: Text", "name :: Int"),
                    "ocaml": ("name : string", "name : int"),
                    "erlang": ('<<"name">> := binary()', '<<"name">> := integer()'),
                    "ruby": ("name: String", "name: Integer"),
                    "php": ("string $name", "int $name"),
                    "powershell": ("[string] $name", "[int] $name"),
                    "ada": ("name : NameText", "name : Integer"),
                    "fortran": ("character(80) :: name", "integer :: name"),
                    "commonlisp": ('(name "" :type string)', "(name 0 :type integer)"),
                    "cobol": ("name pic x(80)", "name pic 9(8)"),
                }
                before, after = changes[family]
                result = infer({path: source.replace(before, after)}, self.manifest(), family)
                self.assertEqual(result[0]["input"][0]["type"], {"type": "integer"})

    def test_nested_arrays_and_optional_fields(self):
        source = """
-type settings() :: #{<<"enabled">> := boolean()}.
-type input() :: #{<<"name">> := binary(), <<"tags">> => [binary()], <<"settings">> := settings()}.
-spec greet(input()) -> integer().
"""
        result = infer({"actions.erl": source}, self.manifest(), "erlang")[0]
        self.assertFalse(result["input"][1]["required"])
        self.assertEqual(result["input"][1]["type"], {"type": "array", "items": {"type": "string"}})
        self.assertEqual(result["input"][2]["type"]["type"], "struct")
        self.assertEqual(result["output"], [{"name": "result", "type": {"type": "integer"}}])

    def test_unresolved_recursive_ambiguous_and_custom_records_fail(self):
        cases = [
            ("main.hs", "greet :: Missing -> IO Text", "haskell", "unresolved"),
            (
                "main.ml",
                'type input = {child: input}\nlet greet (arg: input) : string = failwith "x"',
                "ocaml",
                "recursive",
            ),
            (
                "main.rbs",
                "type input = {name: String}\ntype input = {name: Integer}",
                "ruby",
                "ambiguous",
            ),
            (
                "main.php",
                "class Input {function jsonSerialize() {}} function greet(Input $arg): string {}",
                "php",
                "custom",
            ),
            ("main.lisp", "(defstruct input name)", "commonlisp", ":type"),
            (
                "main.php",
                "class Input { public string $name; public int $count = 1; } function greet(Input $arg): string {}",
                "php",
                "custom or untyped",
            ),
            (
                "main.hs",
                "data Input = Input {name :: Text}\ninstance FromJSON Input where\n parseJSON = undefined\ngreet :: Input -> IO Text",
                "haskell",
                "custom Haskell",
            ),
            (
                "main.f90",
                "type :: input\n procedure() :: callback\nend type",
                "fortran",
                "unsupported",
            ),
        ]
        for path, source, family, error in cases:
            with self.subTest(family=family), self.assertRaisesRegex(ValueError, error):
                infer({path: source}, self.manifest(), family)

    def test_duplicate_handlers_are_rejected(self):
        path, source = FIXTURES["php"]
        with self.assertRaisesRegex(ValueError, "ambiguous native export"):
            infer(
                {path: source + "\nfunction greet(Input $arg): Output {}"}, self.manifest(), "php"
            )

    def test_comment_text_cannot_add_exports(self):
        fixtures = {
            "haskell": "-- greet :: Text -> IO Text",
            "ocaml": "(* let greet (arg: string) : string = x *)",
            "erlang": "% -spec greet(binary()) -> binary().",
            "ruby": "# def greet: (String) -> String",
            "php": "// function greet(string $arg): string {}",
            "powershell": "# [OutputType([string])] function greet {param([string]$x)}",
            "ada": "-- function greet(arg: String) return String is",
            "fortran": "! function greet(arg) result(res)",
            "commonlisp": "; (declaim (ftype (function (string) string) greet))",
            "cobol": "*> procedure division using input returning output.",
        }
        for family, source in fixtures.items():
            with self.subTest(family=family):
                self.assertEqual(infer({FIXTURES[family][0]: source}, self.manifest(), family), [])

    def test_dependency_sources_are_ignored(self):
        path, source = FIXTURES["php"]
        self.assertEqual(infer({".runinator-sdk/php/" + path: source}, self.manifest(), "php"), [])

    def test_native_typescript_modules_and_cxx_source_handlers(self):
        result = infer(
            {
                "a.mts": "export function greet(name: string): number {throw 1;}",
                "b.mts": "export function greet(name: boolean): string {throw 1;}",
            },
            {"exports": [{"name": "greet", "handler": "b.greet"}]},
            "node",
        )
        self.assertEqual(result[0]["input"][0]["type"], {"type": "boolean"})
        result = infer(
            {"main.cxx": "std::vector<int> greet(int count) { throw 1; }"},
            {"exports": [{"name": "greet", "handler": "main.cxx"}]},
            "cpp",
        )
        self.assertEqual(
            result[0]["output"][0]["type"], {"type": "array", "items": {"type": "integer"}}
        )

    def test_nested_comments_cannot_supply_declarations(self):
        source = "(* outer (* inner *) let greet (x: Missing) : string = x *)"
        self.assertEqual(infer({"main.ml": source}, self.manifest(), "ocaml"), [])
        with self.assertRaisesRegex(ValueError, "unterminated"):
            infer({"main.ml": "(* no closing delimiter"}, self.manifest(), "ocaml")
        self.assertEqual(
            infer(
                {"main.lisp": "'(declaim (ftype (function (Missing) string) greet))"},
                self.manifest(),
                "commonlisp",
            ),
            [],
        )


if __name__ == "__main__":
    unittest.main()
