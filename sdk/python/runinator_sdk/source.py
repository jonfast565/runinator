"""Static schemas for package publishing. Authored code is parsed, never imported or run."""

import ast
import copy
import dataclasses
import enum
import inspect
import typing

from . import Context, _merge_action_schema, _provider_contract, action


class SourceTypes:
    def __init__(self, sources):
        self.modules = {}
        for path, source in sources.items():
            if path.endswith(".py") and not path.startswith("runinator_sdk/"):
                module = path[:-3].replace("/", ".")
                module = module.removesuffix(".__init__")
                self.modules[module] = ast.parse(source, filename=path)
        self.packages = {
            path[:-12].replace("/", ".") for path in sources if path.endswith("/__init__.py")
        }
        self.cache = {}
        self.resolving = set()

    def symbol(self, module, name):
        key = (module, name)
        if key in self.cache:
            return self.cache[key]
        if key in self.resolving:
            raise ValueError(f"recursive annotation {module}.{name} requires an explicit schema")
        self.resolving.add(key)
        try:
            value = self.resolve_symbol(module, name)
            self.cache[key] = value
            return value
        finally:
            self.resolving.remove(key)

    def resolve_symbol(self, module, name):
        safe = {
            key: getattr(typing, key)
            for key in (
                "Any",
                "Optional",
                "Union",
                "Literal",
                "Annotated",
                "Required",
                "NotRequired",
                "List",
                "Dict",
                "Tuple",
                "TypedDict",
            )
        }
        safe.update(
            str=str,
            int=int,
            float=float,
            bool=bool,
            list=list,
            dict=dict,
            tuple=tuple,
            Context=Context,
            Enum=enum.Enum,
            StrEnum=enum.StrEnum,
            IntEnum=enum.IntEnum,
        )
        tree = self.modules.get(module)
        for node in tree.body if tree else []:
            if isinstance(node, ast.ImportFrom):
                for alias in node.names:
                    if (alias.asname or alias.name) != name:
                        continue
                    origin = node.module or ""
                    if node.level:
                        # An __init__.py module is itself the import package.
                        prefix = module if module in self.packages else module.rpartition(".")[0]
                        parts = prefix.split(".") if prefix else []
                        prefix = ".".join(parts[: len(parts) - node.level + 1])
                        origin = ".".join(filter(None, (prefix, origin)))
                    if (
                        origin in ("typing", "typing_extensions", "runinator_sdk", "enum")
                        and alias.name in safe
                    ):
                        return safe[alias.name]
                    return self.symbol(origin, alias.name)
            if isinstance(node, ast.ClassDef) and node.name == name:
                return self.class_type(module, node)
            if isinstance(node, (ast.Assign, ast.AnnAssign)):
                targets = node.targets if isinstance(node, ast.Assign) else [node.target]
                if any(isinstance(target, ast.Name) and target.id == name for target in targets):
                    return self.annotation(module, node.value)
            if isinstance(node, ast.TypeAlias) and node.name.id == name:
                if node.type_params:
                    raise ValueError("generic type aliases require an explicit schema")
                return self.annotation(module, node.value)
        if name in safe:
            return safe[name]
        raise ValueError(
            f"unsupported annotation {module}.{name}; use a supported type or explicit variadic schema"
        )

    def annotation(self, module, node):
        if isinstance(node, ast.Constant):
            if node.value is None:
                return type(None)
            if isinstance(node.value, str):
                return self.annotation(module, ast.parse(node.value, mode="eval").body)
            if node.value is Ellipsis:
                return Ellipsis
        if isinstance(node, ast.Name):
            return self.symbol(module, node.id)
        if isinstance(node, ast.Attribute):
            root = node.value
            if isinstance(root, ast.Name):
                tree = self.modules.get(module)
                for item in tree.body if tree else []:
                    if isinstance(item, ast.Import):
                        for alias in item.names:
                            if (alias.asname or alias.name) == root.id:
                                return self.symbol(alias.name, node.attr)
                if root.id in ("typing", "enum", "runinator_sdk"):
                    return self.symbol(root.id, node.attr)
            raise ValueError("unsupported qualified annotation")
        if isinstance(node, ast.BinOp) and isinstance(node.op, ast.BitOr):
            return self.annotation(module, node.left) | self.annotation(module, node.right)
        if isinstance(node, ast.Subscript):
            base = self.annotation(module, node.value)
            elements = node.slice.elts if isinstance(node.slice, ast.Tuple) else [node.slice]
            if base is typing.Literal:
                args = tuple(ast.literal_eval(item) for item in elements)
            elif base is typing.Annotated:
                args = (self.annotation(module, elements[0]),) + tuple(
                    ast.literal_eval(item) for item in elements[1:]
                )
            else:
                args = tuple(self.annotation(module, item) for item in elements)
            return base[args[0] if len(args) == 1 else args]
        raise ValueError("unsupported annotation expression; calls are never evaluated")

    def class_type(self, module, node):
        bases = [self.annotation(module, base) for base in node.bases]
        if any(inspect.isclass(base) and issubclass(base, enum.Enum) for base in bases):
            values = {}
            for item in node.body:
                if (
                    isinstance(item, ast.Assign)
                    and len(item.targets) == 1
                    and isinstance(item.targets[0], ast.Name)
                ):
                    values[item.targets[0].id] = ast.literal_eval(item.value)
            return enum.Enum(node.name, values)
        fields = [
            item
            for item in node.body
            if isinstance(item, ast.AnnAssign) and isinstance(item.target, ast.Name)
        ]
        hints = {item.target.id: self.annotation(module, item.annotation) for item in fields}
        if typing.TypedDict in bases or any(typing.is_typeddict(base) for base in bases):
            inherited = {}
            for base in bases:
                if typing.is_typeddict(base):
                    for key, value in typing.get_type_hints(base, include_extras=True).items():
                        inherited[key] = (
                            typing.Required[value]
                            if key in base.__required_keys__
                            else typing.NotRequired[value]
                        )
            total = next(
                (ast.literal_eval(item.value) for item in node.keywords if item.arg == "total"),
                True,
            )
            record = typing.TypedDict(node.name, {**inherited, **hints}, total=total)
            for item in node.body:
                if isinstance(item, ast.Assign) and any(
                    isinstance(target, ast.Name) and target.id == "__extra_items__"
                    for target in item.targets
                ):
                    record.__extra_items__ = self.annotation(module, item.value)
            return record
        if any(self.decorator_name(item) == "dataclass" for item in node.decorator_list):
            definitions = []
            for item in fields:
                field = (item.target.id, hints[item.target.id])
                if item.value is not None:
                    # Only literal defaults. Factories/calls are not safe to evaluate.
                    field += (dataclasses.field(default=ast.literal_eval(item.value)),)
                definitions.append(field)
            return dataclasses.make_dataclass(node.name, definitions)
        raise ValueError(f"unsupported schema class {node.name}")

    @staticmethod
    def decorator_name(node):
        node = node.func if isinstance(node, ast.Call) else node
        return (
            node.id
            if isinstance(node, ast.Name)
            else node.attr
            if isinstance(node, ast.Attribute)
            else None
        )

    def is_action(self, module, node):
        name = self.decorator_name(node)
        if name == "action":
            return True
        for item in self.modules[module].body:
            if (
                isinstance(item, ast.ImportFrom)
                and item.module == "runinator_sdk"
                and any(alias.name == "action" and alias.asname == name for alias in item.names)
            ):
                return True
        return False

    @staticmethod
    def declared_metadata(node, actions):
        if isinstance(node, ast.Subscript) and isinstance(node.value, ast.Name):
            name = ast.literal_eval(node.slice)
            if name not in actions:
                raise ValueError(f"explicit action metadata {name!r} is missing from the manifest")
            return copy.deepcopy(actions[name])
        metadata = ast.literal_eval(node)
        if not isinstance(metadata, dict) or not isinstance(metadata.get("function_name"), str):
            raise TypeError(
                "explicit metadata requires a literal action contract or a manifest action reference"
            )
        return metadata

    def function(self, module, node):
        parameters = []
        annotations = {}
        args = node.args
        positional = args.posonlyargs + args.args
        defaults = [None] * (len(positional) - len(args.defaults)) + args.defaults
        items = [
            (
                arg,
                default,
                inspect.Parameter.POSITIONAL_ONLY
                if index < len(args.posonlyargs)
                else inspect.Parameter.POSITIONAL_OR_KEYWORD,
            )
            for index, (arg, default) in enumerate(zip(positional, defaults))
        ]
        items += [
            (arg, default, inspect.Parameter.KEYWORD_ONLY)
            for arg, default in zip(args.kwonlyargs, args.kw_defaults)
        ]
        for arg, default, kind in items:
            if arg.annotation is None:
                raise ValueError(f"{module}.{node.name}.{arg.arg} requires a type annotation")
            annotation = self.annotation(module, arg.annotation)
            annotations[arg.arg] = annotation
            parameters.append(
                inspect.Parameter(
                    arg.arg,
                    kind,
                    annotation=annotation,
                    default=inspect.Parameter.empty
                    if default is None
                    else ast.literal_eval(default),
                )
            )
        if node.returns is None:
            raise ValueError(
                f"{module}.{node.name} requires a return annotation (use None for no results)"
            )
        annotations["return"] = self.annotation(module, node.returns)

        def placeholder():
            pass

        placeholder.__name__ = node.name
        placeholder.__doc__ = ast.get_docstring(node)
        placeholder.__annotations__ = annotations
        placeholder.__signature__ = inspect.Signature(
            parameters, return_annotation=annotations["return"]
        )
        return placeholder


def describe_source(sources, manifest):
    """Regenerate typed export schemas, preserving identity, limits, and action policy."""
    result = copy.deepcopy(manifest)
    types = SourceTypes(sources)
    previous = {item["handler"]: item for item in result["exports"]}
    previous_names = {item["name"]: item for item in result["exports"]}
    modules = {handler.rpartition(".")[0] for handler in previous}
    actions = {
        item["function_name"]: item for item in (result.get("provider") or {}).get("actions", [])
    }
    exports, contracts = [], []
    for module in sorted(modules):
        if module not in types.modules:
            raise ValueError(f"missing Python source for export module {module}")
        for node in types.modules[module].body:
            if not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                continue
            handler = f"{module}.{node.name}"
            decorator = next(
                (item for item in node.decorator_list if types.is_action(module, item)),
                None,
            )
            old = previous.get(handler)
            if old is None and decorator is None:
                continue
            declared = None
            if isinstance(decorator, ast.Call):
                metadata = next(
                    (keyword.value for keyword in decorator.keywords if keyword.arg == "metadata"),
                    None,
                )
                if metadata is not None:
                    declared = types.declared_metadata(metadata, actions)
                    old = old or previous_names.get(declared["function_name"])
            contract = copy.deepcopy(actions.get(old["name"], {})) if old else {}
            if declared is not None:
                contract = {**contract, **declared}
            if node.args.vararg or node.args.kwarg:
                if not old or (result.get("provider") and not contract):
                    raise ValueError(
                        f"{handler}: variadic exports require an explicit manifest action schema"
                    )
                export = {**copy.deepcopy(old), "handler": handler}
                if not contract:
                    contract = {
                        "function_name": old["name"],
                        "description": old.get("description"),
                        "parameters": old.get("input", []),
                        "results": old.get("output", []),
                        "pure": False,
                    }
            else:
                options = {}
                if isinstance(decorator, ast.Call):
                    for keyword in decorator.keywords:
                        if keyword.arg in (
                            "authentication",
                            "credential_scopes",
                            "delivery_semantics",
                            "open_results",
                        ):
                            options[keyword.arg] = ast.literal_eval(keyword.value)
                inferred = action(types.function(module, node), **options).__runinator_action__
                contract = {**_merge_action_schema(inferred, contract), **options}
                contract["function_name"] = (declared or {}).get(
                    "function_name", old["name"] if old else node.name
                )
                export = {
                    **(old or {}),
                    "name": contract["function_name"],
                    "handler": handler,
                    "description": contract.get("description"),
                    "input": contract["parameters"],
                    "output": contract["results"],
                }
            exports.append(export)
            contracts.append(contract)
    if not exports:
        raise ValueError("Python package has no exported actions")
    result["exports"] = exports
    if result.get("provider"):
        result["provider"]["actions"] = contracts
    else:
        name = ".".join(filter(None, ("packages", result.get("namespace"), result["name"])))
        result["provider"] = _provider_contract(
            contracts, name=result["name"], namespace=result.get("namespace"), provider_name=name
        )
    return result
