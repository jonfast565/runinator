"""Read concrete language type declarations without loading authored modules."""

import re

from .native_source import NativeTypes, body, code_matches, split

FAMILIES = {
    "php",
    "ruby",
    "haskell",
    "ocaml",
    "erlang",
    "commonlisp",
    "powershell",
    "ada",
    "fortran",
    "cobol",
}
EXTENSIONS = {
    "php": (".php",),
    "ruby": (".rbs",),
    "haskell": (".hs",),
    "ocaml": (".ml", ".mli"),
    "erlang": (".erl", ".hrl", ".escript"),
    "commonlisp": (".lisp", ".cl"),
    "powershell": (".ps1", ".psm1"),
    "ada": (".ads", ".adb"),
    "fortran": (".f90", ".f95", ".f03", ".f08"),
    "cobol": (".cob", ".cbl"),
}


def strip_comments(text, family):
    if family == "cobol":
        return re.sub(r"\*>[^\n]*|(?m:^......\*[^\n]*)", lambda m: " " * len(m[0]), text)
    line = {
        "haskell": "--",
        "ada": "--",
        "erlang": "%",
        "ruby": "#",
        "powershell": "#",
        "fortran": "!",
        "commonlisp": ";",
    }.get(family)
    blocks = {
        "ocaml": ("(*", "*)"),
        "haskell": ("{-", "-}"),
        "commonlisp": ("#|", "|#"),
        "powershell": ("<#", "#>"),
    }
    opening, closing = blocks.get(family, ("/*", "*/"))
    result, index, depth, quote = list(text), 0, 0, None
    lines = (line,) if line else ("//", "#") if family == "php" else ()
    quotes = ('"',) if family in ("haskell", "ocaml", "commonlisp") else ('"', "'")
    while index < len(text):
        char = text[index]
        if quote:
            if char == "\\":
                index += 2
                continue
            if char == quote:
                if text[index : index + 2] == quote * 2:
                    index += 2
                    continue
                quote = None
            index += 1
            continue
        if depth:
            if text.startswith(opening, index):
                depth += 1
                width = len(opening)
            elif text.startswith(closing, index):
                depth -= 1
                width = len(closing)
            else:
                width = 1
            for offset in range(index, index + width):
                if result[offset] != "\n":
                    result[offset] = " "
            index += width
            continue
        if text.startswith(opening, index):
            depth = 1
            result[index : index + len(opening)] = " " * len(opening)
            index += len(opening)
            continue
        if any(text.startswith(prefix, index) for prefix in lines):
            while index < len(text) and text[index] != "\n":
                result[index] = " "
                index += 1
            continue
        if char in quotes:
            quote = char
        index += 1
    if depth or quote:
        raise ValueError(f"unterminated {family} comment or string")
    return "".join(result)


def arrows(text):
    # Arrow punctuation is not a generic type delimiter.
    marker = "\x00"
    return split(text.replace("->", marker), marker)


class AnnotatedTypes(NativeTypes):
    def __init__(self, family, sources):
        super().__init__(family, {})
        self.originals = sources
        self.files = {
            path: strip_comments(text, family)
            for path, text in sources.items()
            if path.lower().endswith(EXTENSIONS[family])
            and not any(
                part in (".runinator-sdk", "runinator_sdk", "node_modules", "target", "build")
                for part in path.split("/")
            )
        }
        for path, text in self.files.items():
            self.declarations(path, text)

    def add(self, name, fields, path):
        if name in self.aliases:
            raise ValueError(f"{path}: ambiguous native type {name}")
        super().add(name, fields, path)

    def alias(self, name, ty):
        if name in self.aliases or name in self.records:
            raise ValueError(f"ambiguous native type {name}")
        self.aliases[name] = ty.strip()

    def declarations(self, path, text):
        family = self.family
        if family in ("commonlisp", "cobol"):
            from . import native_cobol, native_lisp

            (native_lisp if family == "commonlisp" else native_cobol).records(self, path, text)
            return
        if family in ("haskell", "ocaml", "ruby", "erlang"):
            patterns = {
                "haskell": r"\b(?:data|newtype)\s+(\w+)\s*=\s*\w+\s*\{",
                "ocaml": r"\btype\s+(\w+)\s*=\s*\{",
                "ruby": r"\btype\s+(\w+)\s*=\s*\{",
                "erlang": r"-type\s+(\w+)\(\)\s*::\s*#\{",
            }
            for match in code_matches(patterns[family], text):
                fields = []
                for item in split(body(text, match.end() - 1), ";" if family == "ocaml" else ","):
                    if family == "haskell":
                        field = re.fullmatch(r"\s*(\w+)\s*::\s*(.+)", item, re.DOTALL)
                    elif family == "erlang":
                        field = re.fullmatch(r'\s*<<"(\w+)">>\s*(:=|=>)\s*(.+)', item, re.DOTALL)
                        if field:
                            fields.append(self.field(field[1], field[3], optional=field[2] == "=>"))
                            continue
                    else:
                        field = re.fullmatch(
                            r"\s*(?:mutable\s+)?(\w+)(\?)?\s*:\s*(.+)", item, re.DOTALL
                        )
                    if not field:
                        raise ValueError(f"{path}: unsupported {family} record field {item!r}")
                    fields.append(
                        self.field(
                            field[1],
                            field[2] if family == "haskell" else field[3],
                            optional=family == "ruby"
                            and bool(field[2])
                            or family == "haskell"
                            and field[2].strip().startswith("Maybe "),
                        )
                    )
                self.add(match[1], fields, path)
            if family == "haskell":
                for match in code_matches(
                    r"\binstance\s+(?:ToJSON|FromJSON)\s+(\w+)\s+where\b", text
                ):
                    if match[1] in self.records:
                        self.records[match[1]] = ValueError(
                            f"{path}: custom Haskell JSON codecs require an explicit wire contract"
                        )
            aliases = {
                "haskell": r"\btype\s+(\w+)\s*=\s*([^\n{]+)",
                "ocaml": r"\btype\s+(\w+)\s*=\s*([^\s{\n][^\n{]*)",
                "ruby": r"\btype\s+(\w+)\s*=\s*([^\s{\n][^\n{]*)",
                "erlang": r"-type\s+(\w+)\(\)\s*::\s*([^#\n]+)\.",
            }
            for match in code_matches(aliases[family], text):
                self.alias(match[1], match[2])
        elif family in ("php", "powershell"):
            for match in code_matches(r"\b(?:readonly\s+)?class\s+(\w+)\s*\{", text, re.IGNORECASE):
                content = body(text, match.end() - 1)
                pattern = (
                    r"\bpublic\s+(?:readonly\s+)?([?\w\\|]+)\s+\$(\w+)\s*;"
                    if family == "php"
                    else r"\[([\w.\[\]]+)\]\s*\$(\w+)\s*(?:;|\n|$)"
                )
                fields = [self.field(m[2], m[1]) for m in re.finditer(pattern, content)]
                properties = (
                    list(re.finditer(r"\bpublic\s+(?:readonly\s+)?[?\w\\|]+\s+\$\w+", content))
                    if family == "php"
                    else list(re.finditer(r"\[[\w.\[\]]+\]\s*\$\w+", content))
                )
                if (
                    not fields
                    or len(properties) != len(fields)
                    or re.search(r"\b(?:__serialize|jsonSerialize|__get)\b", content)
                ):
                    self.add(
                        match[1], ValueError(f"{path}: custom or untyped record {match[1]}"), path
                    )
                else:
                    self.add(match[1], fields, path)
        elif family == "ada":
            for match in code_matches(
                r"\btype\s+(\w+)\s+is\s+record\b([\s\S]*?)end\s+record\s*;", text, re.IGNORECASE
            ):
                fields = []
                for item in match[2].split(";"):
                    if not item.strip():
                        continue
                    field = re.fullmatch(r"\s*(\w+)\s*:\s*([\w.]+)\s*", item)
                    if not field:
                        raise ValueError(f"{path}: unsupported Ada record field {item!r}")
                    fields.append(self.field(field[1], field[2]))
                self.add(match[1].lower(), fields, path)
            for match in code_matches(
                r"\bsubtype\s+(\w+)\s+is\s+([\w.]+)(?:\(\d+\s*\.\.\s*\d+\))?\s*;",
                text,
                re.IGNORECASE,
            ):
                self.alias(match[1].lower(), match[2])
        elif family == "fortran":
            for match in code_matches(
                r"^\s*type\s*(?:::\s*)?(\w+)\s*\n([\s\S]*?)^\s*end\s*type\b",
                text,
                re.IGNORECASE | re.MULTILINE,
            ):
                fields = []
                for line in match[2].splitlines():
                    if not line.strip():
                        continue
                    field = re.fullmatch(
                        r"\s*(integer|real|logical|character(?:\([^)]*\))?|type\(\w+\))\s*::\s*(\w+)\s*",
                        line,
                        re.IGNORECASE,
                    )
                    if not field:
                        raise ValueError(f"{path}: unsupported Fortran record field {line!r}")
                    fields.append(self.field(field[2].lower(), field[1]))
                self.add(match[1].lower(), fields, path)

    def ty(self, text):
        text = text.strip()
        family = self.family
        if family == "commonlisp":
            from .native_lisp import native_type

            result = native_type(self, text)
            if result is not None:
                return result
        if family in ("ada", "fortran"):
            text = text.lower()
        if family == "ruby":
            text = {"untyped": "any", "nil": "null", "bool": "bool", "Float": "double"}.get(
                text, text
            )
        if family == "php":
            text = text.lstrip("\\")
            if text.startswith("?"):
                return {"type": "union", "variants": [self.ty(text[1:]), {"type": "null"}]}
        if family in ("haskell", "ocaml", "erlang"):
            mappings = {
                "Text": "string",
                "Char": "string",
                "Integer": "integer",
                "()": "null",
                "binary()": "string",
                "boolean()": "bool",
                "integer()": "integer",
                "float()": "double",
                "number()": "double",
                "term()": "any",
            }
            text = mappings.get(text, text)
            if family == "haskell" and text.startswith("[") and text.endswith("]"):
                return {"type": "array", "items": self.ty(text[1:-1])}
            if family == "erlang" and text.startswith("[") and text.endswith("]"):
                return {"type": "array", "items": self.ty(text[1:-1])}
            if family == "erlang" and re.fullmatch(r"\w+\(\)", text):
                text = text[:-2]
            sequence = (
                re.fullmatch(r"(.+)\s+(list|array|option)", text)
                if family == "ocaml"
                else re.fullmatch(r"(Maybe)\s+(.+)", text)
            )
            if sequence:
                inner, kind = sequence.groups() if family == "ocaml" else (sequence[2], "option")
                if kind == "option":
                    return {"type": "union", "variants": [self.ty(inner), {"type": "null"}]}
                return {"type": "array", "items": self.ty(inner)}
        if family == "powershell":
            text = re.sub(r"^System\.", "", text, flags=re.IGNORECASE)
        if family == "fortran":
            record = re.fullmatch(r"type\((\w+)\)", text)
            text = record[1] if record else text
            if text.startswith("character"):
                text = "string"
        primitives = {
            "natural": "integer",
            "positive": "integer",
            "integer": "integer",
            "real": "number",
            "logical": "boolean",
            "boolean": "boolean",
            "character": "string",
            "double": "number",
            "int32": "integer",
            "int64": "integer",
            "int": "integer",
            "string": "string",
        }
        if text in primitives:
            return {"type": primitives[text]}
        return super().ty(text)

    def signatures(self):
        for path, text in self.files.items():
            family = self.family
            if family in ("commonlisp", "cobol"):
                from . import native_cobol, native_lisp

                yield from (native_lisp if family == "commonlisp" else native_cobol).signatures(
                    self, path, text
                )
                continue
            if family in ("haskell", "erlang"):
                pattern = (
                    r"^\s*(\w+)\s*::\s*([^\n]+)"
                    if family == "haskell"
                    else r"-spec\s+(\w+)\s*\(([^\n]*?)\)\s*->\s*([^\n]+)\."
                )
                for m in code_matches(pattern, text, re.MULTILINE):
                    if family == "haskell":
                        parts = arrows(m[2])
                        output = parts.pop()
                        output = re.sub(r"^IO\s+", "", output)
                    else:
                        parts, output = split(m[2]), m[3]
                    parameters = [
                        self.field("input" if len(parts) == 1 else f"arg{i + 1}", ty)
                        for i, ty in enumerate(parts)
                        if not re.search(r"\b(?:Context|context)\b", ty)
                    ]
                    yield path, m[1], parameters, output
            elif family == "ocaml":
                pattern = r"\blet\s+(\w+)\s+((?:\([^()]+\)\s*)+)\s*:\s*([^=\n]+)="
                for m in code_matches(pattern, text):
                    fields = []
                    for parameter in re.findall(r"\(([^()]+)\)", m[2]):
                        name, separator, ty = parameter.partition(":")
                        if not separator:
                            raise ValueError(f"{path}: parameters require OCaml type annotations")
                        if not re.search(r"\bcontext\b", ty):
                            fields.append(self.field(name.strip(), ty))
                    yield path, m[1], fields, m[3]
            elif family == "ruby":
                for m in code_matches(
                    r"\bdef\s+(?:self\.)?(\w+)\s*:\s*\(([^\n]*)\)\s*->\s*([^\n]+)", text
                ):
                    fields = []
                    for index, parameter in enumerate(split(m[2])):
                        if "Context" in parameter:
                            continue
                        named = re.fullmatch(r"(\w+):\s*(.+)", parameter)
                        parts = parameter.rsplit(" ", 1)
                        name, ty = (
                            (named[1], named[2])
                            if named
                            else (parts[1], parts[0])
                            if len(parts) == 2
                            else (f"arg{index + 1}", parameter)
                        )
                        fields.append(self.field(name, ty))
                    yield path, m[1], fields, m[3]
            elif family == "php":
                for m in code_matches(
                    r"\bfunction\s+(\w+)\s*\(([^()]*)\)\s*:\s*([?\w\\|]+)\s*\{", text
                ):
                    fields = []
                    for parameter in split(m[2]):
                        field = re.fullmatch(r"\s*([?\w\\|]+)\s+\$(\w+)\s*", parameter)
                        if not field:
                            raise ValueError(
                                f"{path}: PHP parameters require concrete native types"
                            )
                        if not field[1].endswith("Context"):
                            fields.append(self.field(field[2], field[1]))
                    yield path, m[1], fields, m[3]
            elif family == "powershell":
                pattern = (
                    r"\[OutputType\(\[([\w.]+)\]\)\]\s*function\s+([\w-]+)\s*\{\s*param\(([^)]*)\)"
                )
                for m in code_matches(pattern, text, re.IGNORECASE):
                    fields = []
                    for parameter in split(m[3]):
                        field = re.fullmatch(r"\s*\[([\w.\[\]]+)\]\s*\$(\w+)\s*", parameter)
                        if not field:
                            raise ValueError(f"{path}: PowerShell parameters require native types")
                        if not field[1].endswith("Context"):
                            fields.append(self.field(field[2], field[1]))
                    yield path, m[2], fields, m[1]
            elif family == "ada":
                pattern = r"\bfunction\s+(\w+)\s*\(([^()]*)\)\s*return\s+([\w.]+)\s+is\b"
                for m in code_matches(pattern, text, re.IGNORECASE):
                    fields = []
                    for parameter in split(m[2], ";"):
                        field = re.fullmatch(
                            r"\s*(\w+)\s*:\s*(?:in\s+)?([\w.]+)\s*", parameter, re.IGNORECASE
                        )
                        if not field:
                            raise ValueError(f"{path}: unsupported Ada parameter {parameter!r}")
                        if not field[2].lower().endswith("context"):
                            fields.append(self.field(field[1], field[2]))
                    yield path, m[1], fields, m[3]
            elif family == "fortran":
                pattern = r"\bfunction\s+(\w+)\s*\(([^)]*)\)\s*result\((\w+)\)\s*\n([\s\S]*?)end\s*function"
                for m in code_matches(pattern, text, re.IGNORECASE):
                    variables = {}
                    for v in re.finditer(
                        r"^\s*(type\(\w+\)|integer|real|logical|character\([^)]*\))(?:\s*,\s*intent\(in\))?\s*::\s*(\w+)\s*$",
                        m[4],
                        re.IGNORECASE | re.MULTILINE,
                    ):
                        variables[v[2].lower()] = v[1]
                    parameters = []
                    for name in split(m[2]):
                        ty = variables.get(name.lower())
                        if not ty:
                            raise ValueError(
                                f"{path}: Fortran argument {name} needs a concrete type"
                            )
                        if "context" not in ty.lower():
                            parameters.append(self.field(name.lower(), ty))
                    output = variables.get(m[3].lower())
                    if not output:
                        raise ValueError(f"{path}: Fortran result needs a concrete type")
                    yield path, m[1], parameters, output

    def infer(self, exports):
        declarations, seen = [], set()
        for path, name, parameters, output in self.signatures():
            equal = (
                (lambda value: value.lower())
                if self.family in ("ada", "fortran", "powershell")
                else (lambda value: value)
            )
            candidates = [
                item
                for item in exports
                if equal(item["handler"].replace("::", ".").rsplit(".", 1)[-1]) == equal(name)
                or item["handler"] == path
                and equal(item["name"]) == equal(name)
            ]
            if not candidates:
                continue
            if len(candidates) != 1 or candidates[0]["name"] in seen:
                raise ValueError(f"{path}: ambiguous native export {name}")
            previous = candidates[0]
            seen.add(previous["name"])
            inputs = []
            for field in parameters:
                ty = self.ty(field["type"])
                if len(parameters) == 1 and ty["type"] == "struct":
                    inputs.extend(
                        {"name": key, "type": value["ty"], "required": value["required"]}
                        for key, value in ty["fields"].items()
                    )
                else:
                    if re.fullmatch(r"arg\d+", field["name"]):
                        raise ValueError(
                            f"{path}: unnamed scalar parameters need a named input record or native parameter names"
                        )
                    inputs.append(
                        {"name": field["name"], "type": ty, "required": not field["optional"]}
                    )
            ty = self.ty(output)
            outputs = (
                [{"name": key, "type": value["ty"]} for key, value in ty["fields"].items()]
                if ty["type"] == "struct"
                else []
                if ty["type"] == "null"
                else [{"name": "result", "type": ty}]
            )
            declarations.append(
                {
                    "name": previous["name"],
                    "handler": previous["handler"],
                    "input": inputs,
                    "output": outputs,
                }
            )
        return declarations


def infer(sources, manifest, family):
    if family in FAMILIES:
        return AnnotatedTypes(family, sources).infer(manifest["exports"])
    return NativeTypes(family, sources).infer(manifest["exports"])
