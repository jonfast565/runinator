"""Passive SDK signature inspection for the portable native-type subset.

Only concrete source declarations are understood. Imports, projects, macro expansion,
compilation, and authored expressions are never executed.
"""
import json
import re


def split(text, separator=","):
    items, start, depth, quoted = [], 0, 0, None
    for index, char in enumerate(text):
        if quoted:
            if char == quoted and (index == 0 or text[index - 1] != "\\"):
                quoted = None
            continue
        if char in ('"', "'", "`"):
            quoted = char
        elif char in "([{<":
            depth += 1
        elif char in ")]}>" and depth:
            depth -= 1
        elif char == separator and depth == 0:
            items.append(text[start:index].strip())
            start = index + 1
    items.append(text[start:].strip())
    return [item for item in items if item]


def body(text, opening):
    depth, quote = 1, None
    for index in range(opening + 1, len(text)):
        char = text[index]
        if quote:
            if char == quote and text[index - 1] != "\\":
                quote = None
        elif char in ('"', "'", "`"):
            quote = char
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return text[opening + 1:index]
    raise ValueError("unclosed native record declaration")


def clean(text):
    # Preserve strings and newlines; comments cannot supply executable declarations.
    token = re.compile(r'"(?:\\.|[^"\\])*"|`[^`]*`|\'(?:\\.|[^\'\\])*\'|//[^\n]*|/\*[\s\S]*?\*/')
    return token.sub(lambda match: " " * len(match[0]) if match[0].startswith(("//", "/*")) else match[0], text)


def code_matches(pattern, text, flags=0):
    strings = [(match.start(), match.end()) for match in re.finditer(r'"(?:\\.|[^"\\])*"|`[^`]*`|\'(?:\\.|[^\'\\])*\'', text)]
    for match in re.finditer(pattern, text, flags):
        if not any(start <= match.start() < end for start, end in strings):
            yield match


class NativeTypes:
    def __init__(self, family, sources):
        self.family, self.records, self.aliases, self.cache, self.resolving = family, {}, {}, {}, set()
        extensions = {"node": (".ts", ".mts", ".cts", ".js", ".mjs", ".cjs"), "go": (".go",), "swift": (".swift",),
                      "csharp": (".cs",), "fsharp": (".fs", ".fsx"), "vbnet": (".vb",),
                      "c": (".c", ".h"), "cpp": (".cpp", ".cc", ".cxx", ".hpp", ".h")}
        self.originals = sources
        self.files = {name: clean(text) for name, text in sources.items()
                      if name.endswith(extensions.get(family, ())) and not name.startswith((".runinator-sdk/", "runinator_sdk/"))}
        for path, text in self.files.items():
            patterns = {
                "node": r"\b(?:interface|type)\s+(\w+)\s*(?:=\s*)?\{",
                "go": r"\btype\s+(\w+)\s+struct\s*\{",
                "swift": r"\bstruct\s+(\w+)(?:\s*:[^{]+)?\s*\{",
                "csharp": r"\b(?:class|struct|record(?:\s+struct)?)\s+(\w+)\s*\{",
                "c": r"\bstruct\s+(\w+)\s*\{",
                "cpp": r"\b(?:struct|class)\s+(\w+)\s*\{",
            }
            for match in code_matches(patterns.get(family, r"(?!)"), text):
                self.add(match[1], self.safe_fields(body(text, match.end()-1)), path)
            if family == "csharp":
                for match in re.finditer(r"\brecord(?:\s+struct)?\s+(\w+)\s*\(([^;{}]*)\)", text):
                    self.add(match[1], self.parameters(match[2]), path)
            if family == "fsharp":
                for match in re.finditer(r"\btype\s+(\w+)\s*=\s*\{", text):
                    self.add(match[1], self.safe_fields(body(text,match.end()-1)), path)
            if family == "vbnet":
                for match in re.finditer(r"\b(?:Class|Structure)\s+(\w+)\s*\n([\s\S]*?)End\s+(?:Class|Structure)", text,re.I):
                    self.add(match[1], self.safe_fields(match[2]),path)
            if family == "node":
                original = sources[path]
                for declaration in re.finditer(r"/\*\*([\s\S]*?)\*/", original):
                    name = re.search(r"@typedef\s+\{Object\}\s+(\w+)", declaration[1])
                    if not name: continue
                    fields = []
                    for field in re.finditer(r"@property\s+\{([^}]+)\}\s+(\[?\w+\]?)", declaration[1]):
                        wire = field[2].strip("[]")
                        fields.append(self.field(wire, field[1], optional=field[2].startswith("[")))
                    self.add(name[1], fields, path)
                for match in re.finditer(r"\btype\s+(\w+)\s*=\s*([^;\n{]+)[;\n]",text):
                    self.aliases[match[1]] = match[2].strip()
            if family == "go":
                for match in re.finditer(r"\btype\s+(\w+)\s+([^\n{]+)\n",text):
                    self.aliases[match[1]]=match[2].strip()

    def add(self, name, fields, path):
        if name in self.records:
            raise ValueError(f"{path}: ambiguous native type {name}; use an explicit contract")
        self.records[name] = fields

    def field(self, name, ty, default=None, optional=False, has_default=False):
        if not name or not ty:
            raise ValueError("native fields require concrete names and types")
        result = {"name":name, "type":ty.strip(), "optional":optional}
        if has_default:
            try:
                result["default_value"]=json.loads(default)
            except (ValueError,TypeError) as error:
                raise ValueError(f"{name}: nonliteral defaults require an explicit contract") from error
        return result

    def fields(self, text):
        result = []
        if self.family == "go":
            for line in re.split(r"[;\n]",text):
                line=line.strip()
                if not line:
                    continue
                match=re.fullmatch(r"(\w+)\s+([^`]+?)(?:\s*`([^`]*)`)?",line)
                if not match:
                    raise ValueError(f"unsupported Go field {line!r}; use an explicit contract")
                name,ty,tag=match.groups()
                if not name[0].isupper():
                    continue
                wire=re.search(r'json:"([^",]*)([^\"]*)"',tag or "")
                if wire and wire[1]=="-":
                    continue
                if wire and wire[1]:
                    name=wire[1]
                optional=ty.strip().startswith("*")
                if wire and "omitempty" in wire[2] and not optional:
                    raise ValueError(f"{name}: omitempty defaults require an explicit contract")
                result.append(self.field(name,ty,optional=optional))
        elif self.family in ("node", "fsharp"):
            for item in re.split(r"[;\n]",text):
                item=item.strip().removeprefix("readonly ")
                if not item:
                    continue
                match=re.fullmatch(r"(\w+)(\?)?\s*:\s*(.+)",item)
                if not match:
                    raise ValueError(f"unsupported native field {item!r}")
                result.append(self.field(self.wire_name(match[1]),match[3],optional=bool(match[2])))
        elif self.family == "swift":
            for match in re.finditer(r"\b(?:var|let)\s+(\w+)\s*:\s*([^\n=;{}]+)(?:\s*=\s*([^\n;{}]+))?",text):
                result.append(self.field(match[1],match[2],match[3],optional=match[2].strip().endswith("?"),has_default=match[3] is not None))
            if "CodingKeys" in text or "func " in text:
                raise ValueError("custom Swift coding requires an explicit contract")
        elif self.family == "vbnet":
            for match in re.finditer(r"\b(?:Property|Dim)\s+(\w+)\s+As\s+([^\n=]+)(?:=\s*([^\n]+))?",text,re.I):
                result.append(self.field(self.wire_name(match[1]),match[2],match[3],has_default=match[3] is not None))
        elif self.family == "csharp":
            for match in re.finditer(r'(?:\[JsonPropertyName\("([^\"]+)"\)\]\s*)?public\s+(?:required\s+)?([\w<>?,.\[\] ]+)\s+(\w+)\s*\{[^{}]*\}',text):
                result.append(self.field(match[1] or self.wire_name(match[3]),match[2],optional=match[2].strip().endswith("?")))
        else:
            for item in text.split(";"):
                if item.strip():
                    match=re.fullmatch(r"\s*([\w:<> *]+)\s+(\w+)\s*",item)
                    if not match:
                        raise ValueError("unsupported C/C++ record field; use an explicit contract")
                    result.append(self.field(match[2],match[1]))
        if not result:
            raise ValueError("empty or unsupported native record requires an explicit contract")
        return result

    def safe_fields(self,text):
        try:
            return self.fields(text)
        except ValueError as error:
            return error

    def wire_name(self,name):
        if self.family in ("csharp","fsharp","vbnet"):
            return re.sub(r"(?<!^)(?=[A-Z])","_",name).lower()
        return name

    def parameters(self,text):
        result=[]
        for item in split(text):
            item=item.strip()
            if re.search(r"\b(?:Context|RuniContext|RuninatorContext)\b",item):
                continue
            default=None
            pieces=split(item,"=")
            has_default=len(pieces)>1
            if has_default:
                item,default=pieces
            if self.family in ("node","swift","fsharp"):
                match=re.fullmatch(r"(?:_\s+)?(\w+)(\?)?\s*:\s*(.+)",item)
                if not match: raise ValueError(f"unsupported parameter {item!r}")
                result.append(self.field(match[1],match[3],default,optional=bool(match[2]),has_default=has_default))
            elif self.family=="go":
                match=re.fullmatch(r"(\w+)\s+(.+)",item)
                if not match: raise ValueError(f"unsupported Go parameter {item!r}")
                result.append(self.field(match[1],match[2]))
            elif self.family=="vbnet":
                match=re.fullmatch(r"(?:ByVal\s+)?(\w+)\s+As\s+(.+)",item,re.I)
                if not match: raise ValueError(f"unsupported VB parameter {item!r}")
                result.append(self.field(self.wire_name(match[1]),match[2],default,has_default=has_default))
            else:
                item=re.sub(r'\[property:\s*JsonPropertyName\("([^\"]+)"\)\]\s*',"",item)
                match=re.fullmatch(r"(.+?)\s+(\w+)",item)
                if not match: raise ValueError(f"unsupported parameter {item!r}")
                result.append(self.field(self.wire_name(match[2]),match[1],default,has_default=has_default))
        return result

    def ty(self,text):
        text=text.strip().removeprefix("const ").removeprefix("struct ").removesuffix("&").strip()
        text=text.replace("char *", "char*")
        if text in self.resolving: raise ValueError(f"recursive type {text} requires an explicit contract")
        if text in self.cache: return self.cache[text]
        variants=split(text,"|")
        if len(variants)>1:
            return {"type":"union","variants":[self.ty(item) for item in variants if item!="undefined"]}
        if text.endswith("?") or text.startswith("*") and self.family=="go":
            inner=text[:-1] if text.endswith("?") else text[1:]
            return {"type":"union","variants":[self.ty(inner),{"type":"null"}]}
        if text.startswith("[]") or text.endswith("[]"):
            return {"type":"array","items":self.ty(text[2:] if text.startswith("[]") else text[:-2])}
        if self.family=="swift" and text.startswith("[") and text.endswith("]"):
            inner=text[1:-1]
            pair=split(inner,":")
            if len(pair)==2:
                if pair[0]!="String": raise ValueError("map keys must be String")
                return {"type":"map","values":self.ty(pair[1])}
            return {"type":"array","items":self.ty(inner)}
        generic=re.fullmatch(r"([\w.:]+)\s*<(.+)>",text)
        if generic:
            name,args=generic[1].split(".")[-1].split("::")[-1],split(generic[2])
            if name in ("Promise","Task","ValueTask","Optional") and len(args)==1:
                return self.ty(args[0]) if name!="Optional" else {"type":"union","variants":[self.ty(args[0]),{"type":"null"}]}
            if name in ("Array","List","IReadOnlyList","IEnumerable","vector") and len(args)==1:
                return {"type":"array","items":self.ty(args[0])}
            if name in ("Record","Dictionary","IReadOnlyDictionary","map","unordered_map") and len(args)==2 and args[0] in ("string","String","std::string"):
                return {"type":"map","values":self.ty(args[1])}
            raise ValueError(f"unsupported generic type {text}")
        match=re.fullmatch(r"map\[string\](.+)",text)
        if match: return {"type":"map","values":self.ty(match[1])}
        primitives={"string":"string","String":"string","std::string":"string","char*":"string",
                    "bool":"boolean","boolean":"boolean","Bool":"boolean","Boolean":"boolean",
                    "number":"number","float":"number","float32":"number","float64":"number","double":"number","Double":"number","Float":"number","decimal":"number",
                    "null":"null","void":"null","Void":"null","unit":"null","any":"any","unknown":"any","JsonElement":"any"}
        for name in ("int","int8","int16","int32","int64","uint","uint8","uint16","uint32","uint64","long","short","Int","Int32","Int64","Integer","Long","Short","size_t"):
            primitives[name]="integer"
        if text in primitives: return {"type":primitives[text]}
        if re.fullmatch(r'"(?:\\.|[^"\\])*"|-?\d+|true|false',text): return {"type":"enum","values":[json.loads(text)]}
        self.resolving.add(text)
        try:
            if text in self.records:
                if isinstance(self.records[text], Exception):
                    raise self.records[text]
                result={"type":"struct","fields":{}}
                for field in self.records[text]:
                    ty=self.ty(field["type"])
                    result["fields"][field["name"]]={"ty":ty,"required":not field["optional"] and "default_value" not in field}
                    if "default_value" in field: result["fields"][field["name"]]["default_value"]=field["default_value"]
            elif text in self.aliases:
                result=self.ty(self.aliases[text])
            else:
                raise ValueError(f"unresolved native type {text}; use an explicit contract")
            self.cache[text]=result
            return result
        finally:
            self.resolving.remove(text)

    def infer(self,exports):
        declarations=[]
        if self.family == "node":
            for path, original in self.originals.items():
                if path not in self.files or path.endswith((".ts", ".mts", ".cts")): continue
                pattern = r"/\*\*([\s\S]*?)\*/\s*(?:export\s+)?(?:async\s+)?function\s+(\w+)\s*\(([^)]*)\)"
                for match in re.finditer(pattern, original):
                    doc, name, unused = match.groups()
                    params = re.findall(r"@param\s+\{([^}]+)\}\s+(\w+)", doc)
                    output = re.search(r"@returns?\s+\{([^}]+)\}", doc)
                    if not output: continue
                    signature = ",".join(f"{parameter}: {ty}" for ty, parameter in params)
                    self.files[path] += f"\nexport function {name}({signature}): {output[1]} {{}}"
        patterns={
            "node":r"\b(?:export\s+)?(?:async\s+)?function\s+(\w+)\s*\(([^{};]*)\)\s*:\s*([^\n{]+)\{",
            "go":r"\bfunc\s+(\w+)\s*\(([^{};]*)\)\s*(\([^{}]*\)|[\w*\[\]]+)\s*\{",
            "swift":r"\bfunc\s+(\w+)\s*\(([^{};]*)\)\s*(?:async\s*)?(?:throws\s*)?->\s*([^\n{]+)\{",
            "csharp":r"\b(?:public|internal|private)\s+(?:static\s+)?(?:async\s+)?([\w<>?,.\[\]]+)\s+(\w+)\s*\(([^{};]*)\)\s*(?:\{|=>)",
            "fsharp":r"\blet\s+(\w+)\s+((?:\([^()]+\)\s*)+)\s*:\s*([^=\n]+)=",
            "vbnet":r"\b(?:Public\s+)?(?:Shared\s+)?Function\s+(\w+)\s*\(([^\n]*)\)\s+As\s+([^\n]+)",
            "c":r"\b([\w *]+)\s+(\w+)\s*\(([^{};]*)\)\s*\{",
            "cpp":r"\b([\w:<> *]+)\s+(\w+)\s*\(([^{};]*)\)\s*\{",
        }
        for path,text in self.files.items():
            for match in code_matches(patterns.get(self.family,r"(?!)"),text,re.I if self.family=="vbnet" else 0):
                if self.family in ("csharp","c","cpp"):
                    output,name,params=match.groups()
                else:
                    name,params,output=match.groups()
                candidates=[item for item in exports if item["handler"].replace("::",".").rsplit(".",1)[-1]==name or item["handler"]==name or item["handler"] == path and item["name"] == name]
                if self.family == "node":
                    module = path.rsplit(".", 1)[0].replace("/", ".")
                    candidates = [item for item in candidates if "." not in item["handler"] or item["handler"] == path or item["handler"].replace("::", ".") == module + "." + name]
                before=self.originals[path][max(0,match.start()-256):match.start()]
                original_line="@runinator-export" in before and "}" not in before.split("@runinator-export")[-1]
                if not candidates and not original_line: continue
                if len(candidates)>1: raise ValueError(f"{path}: ambiguous export {name}")
                if self.family == "fsharp": params = ",".join(re.findall(r"\(([^()]+)\)",params))
                parameters=self.parameters(params)
                inputs=[]
                for field in parameters:
                    ty=self.ty(field["type"])
                    if len(parameters)==1 and ty["type"]=="struct":
                        inputs.extend({"name":key,"type":value["ty"],"required":value["required"],**({"default_value":value["default_value"]} if "default_value" in value else {})} for key,value in ty["fields"].items())
                    else:
                        inputs.append({"name":field["name"],"type":ty,"required":not field["optional"] and "default_value" not in field,**({"default_value":field["default_value"]} if "default_value" in field else {})})
                if self.family=="go" and output.startswith("("):
                    results=split(output[1:-1])
                    if len(results)!=2 or results[1]!="error": raise ValueError("Go action must return (Output, error)")
                    output=results[0]
                ty=self.ty(output)
                outputs=[{"name":key,"type":value["ty"]} for key,value in ty.get("fields",{}).items()] if ty["type"]=="struct" else [] if ty["type"]=="null" else [{"name":"result","type":ty}]
                previous=candidates[0] if candidates else {"name":name,"handler":name}
                declarations.append({"name":previous["name"],"handler":previous["handler"],"input":inputs,"output":outputs})
        return declarations



def infer(sources,manifest,family):
    return NativeTypes(family,sources).infer(manifest["exports"])
