"""Concrete COBOL linkage records and procedure signatures."""

import re


def records(types, path, text):
    # A level-01 linkage group is a JSON record; pointer-based bridge APIs have no native schema.
    linkage = re.search(r"\blinkage\s+section\.([\s\S]*?)procedure\s+division", text, re.IGNORECASE)
    if not linkage:
        return
    current, fields = None, []
    for match in re.finditer(
        r"^\s*(\d\d)\s+([\w-]+)\s*(.*?)\.\s*$", linkage[1], re.IGNORECASE | re.MULTILINE
    ):
        level, name, specification = int(match[1]), match[2].lower(), match[3].strip()
        if level == 1:
            if current:
                types.add(current, fields, path)
            current, fields = (name, []) if not specification else (None, [])
            continue
        if current is None:
            continue
        if level != 5:
            raise ValueError(f"{path}: only flat COBOL linkage records are supported")
        picture = re.fullmatch(
            r"pic(?:ture)?\s+(?:is\s+)?([XS9V()0-9]+)(?:\s+(?:usage\s+(?:is\s+)?)?(?:comp(?:-3|-5)?|binary))?",
            specification,
            re.IGNORECASE,
        )
        if not picture:
            raise ValueError(f"{path}: unsupported COBOL PICTURE {specification!r}")
        pic = picture[1].upper()
        ty = "string" if pic.startswith("X") else "number" if "V" in pic else "integer"
        fields.append(types.field(name, ty))
    if current:
        types.add(current, fields, path)


def signatures(types, path, text):
    for program in re.split(r"\bend\s+program\s+[\w-]+\s*\.", text, flags=re.IGNORECASE):
        name = re.search(r"\bprogram-id\.\s*([\w-]+)\s*\.", program, re.IGNORECASE)
        procedure = re.search(
            r"\bprocedure\s+division\s+using\s+([\s\S]*?)\s+returning\s+([\w-]+)\s*\.",
            program,
            re.IGNORECASE,
        )
        if not name or not procedure:
            continue
        parameters = []
        arguments = re.sub(
            r"\bby\s+(?:reference|content|value)\b", "", procedure[1], flags=re.IGNORECASE
        )
        for item in arguments.split():
            ty = item.lower()
            if ty.endswith("context"):
                continue
            parameters.append(types.field(ty, ty))
        yield path, name[1], parameters, procedure[2].lower()
