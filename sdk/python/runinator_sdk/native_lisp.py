"""Passive Common Lisp defstruct and ftype declarations."""

import json
import re


def forms(text):
    tokens = iter(re.findall(r'"(?:\\.|[^"\\])*"|#\'|[()\'`]|[^\s()\'`]+', text))

    def read(token):
        if token in ("'", "`", "#'"):
            following = next(tokens, None)
            if following is None:
                raise ValueError("incomplete Common Lisp quotation")
            return ["quote", read(following)]
        if token == "(":
            item = []
            for child in tokens:
                if child == ")":
                    return item
                item.append(read(child))
            raise ValueError("unbalanced Common Lisp declaration")
        if token == ")":
            raise ValueError("unbalanced Common Lisp declaration")
        return token if token.startswith('"') else token.lower()

    return [read(token) for token in tokens]


def type_text(item):
    return (
        "(" + " ".join(type_text(value) for value in item) + ")" if isinstance(item, list) else item
    )


def records(types, path, text):
    for form in forms(text):
        if not isinstance(form, list) or not form or form[0] != "defstruct":
            continue
        if len(form) < 2 or not isinstance(form[1], str):
            raise ValueError(f"{path}: custom Common Lisp defstruct options are unsupported")
        fields = []
        for field in form[2:]:
            if not isinstance(field, list) or ":type" not in field:
                raise ValueError(f"{path}: defstruct slots require native :type declarations")
            index = field.index(":type") + 1
            if index >= len(field):
                raise ValueError(f"{path}: missing defstruct slot type")
            fields.append(types.field(field[0], type_text(field[index])))
        types.add(form[1], fields, path)


def signatures(types, path, text):
    for form in forms(text):
        if not isinstance(form, list) or not form or form[0] not in ("declaim", "proclaim"):
            continue
        for declaration in form[1:]:
            if (
                isinstance(declaration, list)
                and len(declaration) == 2
                and declaration[0] == "quote"
            ):
                declaration = declaration[1]
            if not isinstance(declaration, list) or not declaration or declaration[0] != "ftype":
                continue
            if len(declaration) != 3:
                raise ValueError(f"{path}: ftype must name one concrete export")
            signature, name = declaration[1:]
            if not isinstance(signature, list) or len(signature) != 3 or signature[0] != "function":
                raise ValueError(f"{path}: unsupported ftype declaration")
            inputs = [
                item
                for item in signature[1]
                if not isinstance(item, str) or not item.endswith(":context")
            ]
            if any(isinstance(item, str) and item.startswith("&") for item in inputs):
                raise ValueError(f"{path}: variadic ftype inputs are unsupported")
            yield (
                path,
                name,
                [
                    types.field(f"arg{index + 1}", type_text(item))
                    for index, item in enumerate(inputs)
                ],
                type_text(signature[2]),
            )


def native_type(types, text):
    primitives = {
        "t": "any",
        "null": "null",
        "boolean": "boolean",
        "string": "string",
        "integer": "integer",
        "fixnum": "integer",
        "float": "number",
        "double-float": "number",
    }
    if text in primitives:
        return {"type": primitives[text]}
    if not text.startswith("("):
        return None
    parsed = forms(text)
    if len(parsed) != 1 or not parsed[0]:
        raise ValueError("unsupported Common Lisp type")
    constructor, *arguments = parsed[0]
    if constructor == "or" and arguments:
        return {"type": "union", "variants": [types.ty(type_text(item)) for item in arguments]}
    if constructor == "vector" and len(arguments) == 1:
        return {"type": "array", "items": types.ty(type_text(arguments[0]))}
    if constructor == "member" and arguments:
        try:
            return {"type": "enum", "values": [json.loads(item) for item in arguments]}
        except (ValueError, TypeError) as error:
            raise ValueError("member types require literal JSON values") from error
    raise ValueError(f"unsupported Common Lisp type {text}")
