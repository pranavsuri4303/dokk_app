#!/usr/bin/env python3
"""Dokk contract → TypeScript client types generator.

Reads every hand-curated OpenAPI slice under docs/api/domains/*.json, merges
`components.schemas` and `paths`, and writes one deterministic TypeScript module
(default web/src/lib/api/generated/contract.ts) containing:

  * one named TS type/interface per component schema (refs, allOf/oneOf/anyOf,
    enums, arrays, required/optional props, nullable, additionalProperties,
    patternProperties, formats, unknown/boolean schemas);
  * a `ContractSchemas` map from contract schema name to generated type;
  * an `ApiPaths` operation table (method, path, operationId, slice, request and
    response types, success status) plus `HttpMethod` / `ApiOperationId` unions.

Properties:
  * stdlib only (no third-party imports)
  * deterministic: sorted slices, schemas, properties and operations; 4-space indent,
    double quotes, LF, single trailing newline
  * mirrors scripts/gen-contract.py conventions (argparse, --check, fail())
  * duplicates: identical canonical shapes dedupe; divergent same-name schemas are
    merged structurally (properties union, required intersection, type union) with
    a warning and a `// MERGED from ...` marker; incompatible kinds and (with
    --strict-conflicts) any divergence fail loudly with the slice file names.

Modes:
  default          write the generated module
  --check          regenerate in memory, diff against disk, exit 1 on drift
  --out PATH       write/check PATH instead of the default output
  --stdout         print generated module to stdout (no write)
  --strict-conflicts  fail on any divergent same-name duplicate (future gate)
  --self-test      run scripts/test_gen_contract_types.py and exit
  --domains-dir    override docs/api/domains (used by tests)
"""

from __future__ import annotations

import argparse
import copy
import difflib
import importlib.util
import json
import re
import sys
import unittest
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
DOMAINS_DIR = REPO_ROOT / "docs" / "api" / "domains"
OUTPUT_PATH = REPO_ROOT / "web" / "src" / "lib" / "api" / "generated" / "contract.ts"
SELF_TEST_PATH = REPO_ROOT / "scripts" / "test_gen_contract_types.py"

PRINT_WIDTH = 80
INDENT = "    "
HTTP_METHODS = ("get", "put", "post", "delete", "options", "head", "patch", "trace")
METHOD_ORDER = {
    "GET": 0,
    "POST": 1,
    "PUT": 2,
    "PATCH": 3,
    "DELETE": 4,
    "HEAD": 5,
    "OPTIONS": 6,
    "TRACE": 7,
}

_MISSING = object()

# Schema keywords that never change the TypeScript shape (annotations, vendor
# extensions) or are validation-only constraints. Shape comparison strips them;
# normalized merges keep annotations so they can be emitted as JSDoc.
ANNOTATION_KEYS = frozenset(
    {
        "description",
        "title",
        "$comment",
        "default",
        "example",
        "examples",
        "deprecated",
        "readOnly",
        "writeOnly",
        "externalDocs",
        "xml",
        "discriminator",
        "propertyNames",
        "minLength",
        "maxLength",
        "pattern",
        "minimum",
        "maximum",
        "exclusiveMinimum",
        "exclusiveMaximum",
        "multipleOf",
        "minItems",
        "maxItems",
        "uniqueItems",
        "minProperties",
        "maxProperties",
        "contentEncoding",
        "contentMediaType",
        "$schema",
        "$id",
        "format",
    }
)

STRUCTURAL_KEYS = frozenset(
    {
        "$ref",
        "type",
        "enum",
        "const",
        "items",
        "properties",
        "required",
        "additionalProperties",
        "allOf",
        "oneOf",
        "anyOf",
        "not",
        "contains",
        "patternProperties",
        "prefixItems",
        "$defs",
        "definitions",
        "nullable",
    }
)

FORMAT_NOTES = {
    "date-time": "ISO 8601 date-time string.",
    "date": "ISO 8601 date string (YYYY-MM-DD).",
    "uuid": "UUID string.",
    "uri": "URI string.",
    "url": "URL string.",
    "binary": "Binary payload: a Blob (File is assignable) or binary string.",
    "int64": "64-bit integer; may exceed JavaScript's safe-integer range.",
    "int32": "32-bit integer.",
    "float": "Single-precision number.",
    "double": "Double-precision number.",
    "password": "Secret string; never log.",
}

IDENT_RE = re.compile(r"^[A-Za-z_$][A-Za-z0-9_$]*$")

# JS reserved words + TypeScript keywords that cannot be used as bare type
# declaration names. Property names are valid with or without quotes, but we
# quote reserved/odd property keys so the generated module is unambiguous.
RESERVED_WORDS = frozenset(
    {
        "abstract", "any", "as", "asserts", "async", "await", "bigint", "boolean",
        "break", "case", "catch", "class", "const", "constructor", "continue",
        "debugger", "declare", "default", "delete", "do", "else", "enum", "export",
        "extends", "false", "finally", "for", "from", "function", "get", "if",
        "implements", "import", "in", "infer", "instanceof", "interface", "is",
        "keyof", "let", "module", "namespace", "never", "new", "null", "number",
        "object", "of", "package", "private", "protected", "public", "readonly",
        "require", "return", "satisfies", "set", "static", "string", "super",
        "switch", "symbol", "this", "throw", "true", "try", "type", "typeof",
        "undefined", "unique", "unknown", "var", "void", "while", "with", "yield",
    }
)


class GeneratorError(Exception):
    """Input/contract problem reported as `gen-contract-types: error: ...`."""


class SchemaConflict(GeneratorError):
    """Same-named component schemas disagree in shape or cannot be merged."""

    def __init__(self, name: str, slices: list[str], detail: str, *, merge_failure: bool = False):
        self.name = name
        self.slices = slices
        joined = " and ".join(slices)
        if merge_failure:
            message = f"conflicting definitions for schema {name!r} in {joined}: cannot merge ({detail})"
        else:
            message = f"conflicting definitions for schema {name!r} in {joined}: shape differs at {detail}"
        super().__init__(message)


class _MergeConflict(Exception):
    def __init__(self, path: str, reason: str):
        self.path = path
        self.reason = reason
        super().__init__(f"{path}: {reason}")


@dataclass(frozen=True)
class Slice:
    path: Path
    name: str
    data: dict


@dataclass
class Operation:
    method: str
    path: str
    operation_id: str
    slice: str
    summary: str | None = None
    request: Any = None
    has_request: bool = False
    response: Any = None
    has_response: bool = False
    response_status: int | None = None


@dataclass
class Contract:
    schemas: dict[str, Any] = field(default_factory=dict)
    type_names: dict[str, str] = field(default_factory=dict)
    sources: dict[str, list[str]] = field(default_factory=dict)
    merged: dict[str, list[str]] = field(default_factory=dict)
    operations: list[Operation] = field(default_factory=list)
    slice_count: int = 0
    schema_definition_count: int = 0
    warnings: list[str] = field(default_factory=list)


# ---------------------------------------------------------------------------
# Loading and canonicalization
# ---------------------------------------------------------------------------


def _rel(path: Path) -> str:
    try:
        return path.resolve().relative_to(REPO_ROOT).as_posix()
    except ValueError:
        return path.as_posix()


def load_slices(domains_dir: Path = DOMAINS_DIR) -> list[Slice]:
    if not domains_dir.is_dir():
        raise GeneratorError(f"domains directory not found: {_rel(domains_dir)}")
    paths = sorted(domains_dir.glob("*.json"))
    if not paths:
        raise GeneratorError(f"no .json slice files found in {_rel(domains_dir)}")
    slices: list[Slice] = []
    for path in paths:
        try:
            data = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            raise GeneratorError(f"{_rel(path)} is not valid JSON: {exc}") from None
        if not isinstance(data, dict):
            raise GeneratorError(f"{_rel(path)} must be a JSON object")
        slices.append(Slice(path=path, name=path.name, data=data))
    return slices


def _is_annotation_key(key: str) -> bool:
    return key in ANNOTATION_KEYS or key.startswith("x-")


def normalize_schema(schema: Any) -> Any:
    """Normalize a schema for comparison and merging while keeping annotations.

    Nullable is represented as `"nullable": True` plus non-null `type` kinds;
    null-only schemas become `{"type": "null"}`. `type` is always a sorted list
    when it has more than one non-null kind, `required` is sorted/deduped, and
    single-member `oneOf`/`anyOf` wrappers (including `[T, null]`) collapse.
    """
    if isinstance(schema, bool):
        return schema
    if not isinstance(schema, dict):
        return schema

    annotations = {k: v for k, v in schema.items() if _is_annotation_key(k)}
    nullable = schema.get("nullable") is True

    raw_type = schema.get("type")
    types: list[str] = []
    if isinstance(raw_type, str):
        types = [raw_type]
    elif isinstance(raw_type, list):
        types = [t for t in raw_type if isinstance(t, str)]
    if "null" in types:
        nullable = True
        types = [t for t in types if t != "null"]

    enum = schema.get("enum")
    enum_values: list[Any] | None = None
    if isinstance(enum, list):
        enum_values = list(enum)
        if any(v is None for v in enum_values):
            nullable = True
            enum_values = [v for v in enum_values if v is not None]

    state: dict[str, Any] = {}
    if "$ref" in schema:
        state["$ref"] = schema["$ref"]
    if "const" in schema:
        state["const"] = schema["const"]
    if isinstance(schema.get("properties"), dict):
        state["properties"] = {
            k: normalize_schema(v) for k, v in sorted(schema["properties"].items())
        }
    if isinstance(schema.get("required"), list):
        required = sorted({r for r in schema["required"] if isinstance(r, str)})
        if required:
            state["required"] = required
    for key in ("items", "additionalProperties", "not", "contains"):
        if key in schema:
            state[key] = normalize_schema(schema[key])
    if isinstance(schema.get("patternProperties"), dict):
        state["patternProperties"] = {
            k: normalize_schema(v) for k, v in sorted(schema["patternProperties"].items())
        }
    for key in ("$defs", "definitions"):
        if isinstance(schema.get(key), dict):
            state[key] = {k: normalize_schema(v) for k, v in sorted(schema[key].items())}
    for key in ("allOf", "oneOf", "anyOf", "prefixItems"):
        if isinstance(schema.get(key), list):
            state[key] = [normalize_schema(v) for v in schema[key]]
    if enum_values is not None:
        state["enum"] = enum_values

    # Fold `[T, {type:null}]` (and null siblings) into the nullable marker.
    for key in ("oneOf", "anyOf"):
        if key in state and isinstance(state[key], list):
            kept = [m for m in state[key] if not _null_only(m)]
            if len(kept) != len(state[key]):
                nullable = True
                state[key] = kept

    # Collapse a single-member oneOf/anyOf wrapper that carries no other structure.
    for key in ("oneOf", "anyOf"):
        if key in state and isinstance(state[key], list) and len(state[key]) == 1:
            if set(state) == {key}:
                member = state[key][0]
                state = copy.deepcopy(member) if isinstance(member, dict) else {"allOf": [member]}
                break

    if types:
        non_null = sorted(set(types))
        if non_null:
            state["type"] = non_null[0] if len(non_null) == 1 and not nullable else non_null
        if nullable:
            state["nullable"] = True
    elif nullable:
        state["nullable"] = True

    # Outer annotations win over annotations carried by a collapsed member.
    for k, v in annotations.items():
        state[k] = v

    if state.get("nullable") is True and set(state) == {"nullable"}:
        return {"type": "null"}
    return state


def _null_only(node: Any) -> bool:
    if not isinstance(node, dict):
        return False
    raw_type = node.get("type")
    is_null_type = raw_type == "null" or raw_type == ["null"]
    if not is_null_type:
        return False
    return not any(k in node for k in STRUCTURAL_KEYS - {"type", "nullable"})


def shape(node: Any) -> Any:
    """Structural canonical form: annotations/format/validations stripped, sorted."""
    if isinstance(node, bool):
        return node
    if not isinstance(node, dict):
        return node
    out: dict[str, Any] = {}
    for key in sorted(node):
        if key not in STRUCTURAL_KEYS:
            continue
        value = node[key]
        if key == "type":
            out[key] = sorted(value) if isinstance(value, list) else [value]
        elif key == "enum":
            out[key] = sorted(value, key=_literal_sort_key) if isinstance(value, list) else value
        elif key == "required":
            out[key] = sorted(value) if isinstance(value, list) else value
        elif key in ("properties", "patternProperties", "$defs", "definitions"):
            out[key] = (
                {k: shape(v) for k, v in sorted(value.items())}
                if isinstance(value, dict)
                else value
            )
        elif key in ("allOf", "oneOf", "anyOf", "prefixItems"):
            out[key] = (
                sorted((shape(v) for v in value), key=_shape_sort_key)
                if isinstance(value, list)
                else value
            )
        else:
            out[key] = shape(value)
    return out


def _literal_sort_key(value: Any) -> str:
    return json.dumps(value, sort_keys=True, ensure_ascii=False)


def _shape_sort_key(value: Any) -> str:
    return json.dumps(value, sort_keys=True, ensure_ascii=False)


def shape_dumps(node: Any) -> str:
    return json.dumps(shape(node), sort_keys=True, ensure_ascii=False)


def _shape_diff_paths(a: Any, b: Any, path: str = "$", out: list[str] | None = None, limit: int = 6) -> list[str]:
    if out is None:
        out = []
    if len(out) >= limit:
        return out
    if type(a) is not type(b):
        out.append(path)
        return out
    if isinstance(a, dict):
        for key in sorted(set(a) | set(b)):
            if key not in a or key not in b:
                out.append(f"{path}.{key}")
            else:
                _shape_diff_paths(a[key], b[key], f"{path}.{key}", out, limit)
            if len(out) >= limit:
                break
    elif isinstance(a, list):
        if a != b:
            out.append(path)
    elif a != b:
        out.append(path)
    return out


def conflict_paths(first: Any, others: list[Any]) -> str:
    """Concise "`slice` differs at ..." summary for strict-conflict errors."""
    base = shape(first)
    parts: list[str] = []
    for slice_name, other in others:
        paths = _shape_diff_paths(base, shape(other))
        if paths:
            shown = ", ".join(paths[:4])
            more = "" if len(paths) <= 4 else f", +{len(paths) - 4} more"
            parts.append(f"{slice_name} ({shown}{more})")
    return "; ".join(parts) if parts else "structural differences"


# ---------------------------------------------------------------------------
# Duplicate-schema merge policy
# ---------------------------------------------------------------------------


def _is_empty(node: Any) -> bool:
    if isinstance(node, bool):
        return node is True
    if not isinstance(node, dict):
        return True
    return not any(k in node for k in STRUCTURAL_KEYS)


def _kinds(node: Any) -> set[str]:
    if not isinstance(node, dict):
        return set()
    raw_type = node.get("type")
    if isinstance(raw_type, str):
        return {raw_type} if raw_type != "null" else set()
    if isinstance(raw_type, list):
        return {t for t in raw_type if isinstance(t, str) and t != "null"}
    if any(k in node for k in ("properties", "additionalProperties", "patternProperties")):
        return {"object"}
    if "items" in node:
        return {"array"}
    enum = node.get("enum")
    if isinstance(enum, list):
        for value in enum:
            if value is None:
                continue
            if isinstance(value, bool):
                return {"boolean"}
            if isinstance(value, (int, float)):
                return {"number"}
            if isinstance(value, str):
                return {"string"}
            break
    return set()


def _is_objectish(node: Any) -> bool:
    if not isinstance(node, dict):
        return False
    if any(k in node for k in ("oneOf", "anyOf", "not")):
        return False
    if "object" in _kinds(node):
        return True
    if not _kinds(node) and any(
        k in node
        for k in (
            "properties",
            "required",
            "additionalProperties",
            "patternProperties",
            "allOf",
            "$ref",
        )
    ):
        return True
    return False


def _is_unionish(node: Any) -> bool:
    return isinstance(node, dict) and any(k in node for k in ("$ref", "oneOf", "anyOf", "not"))


def _with_meta(base: Any, a: Any, b: Any) -> Any:
    if not isinstance(base, dict):
        return base
    out = copy.deepcopy(base)
    for source in (a, b):
        if not isinstance(source, dict):
            continue
        for key, value in source.items():
            if not _is_annotation_key(key):
                continue
            if source is a and key in out:
                continue
            out[key] = copy.deepcopy(value)
    return out


def _mark_nullable(node: Any) -> Any:
    if isinstance(node, bool):
        return True
    if not isinstance(node, dict):
        return node
    if _null_only(node):
        return node
    out = copy.deepcopy(node)
    out["nullable"] = True
    return out


def _merge(a: Any, b: Any, path: str) -> Any:
    """Merge two normalized schemas; raises _MergeConflict when incompatible."""
    if isinstance(a, bool) or isinstance(b, bool):
        if a is True or b is True:
            return True
        if a is False:
            return copy.deepcopy(b)
        if b is False:
            return copy.deepcopy(a)
        return True
    if not isinstance(a, dict) or not isinstance(b, dict):
        raise _MergeConflict(path, "non-object schema")
    if _null_only(a) and _null_only(b):
        return _with_meta(b, a, b)
    if _null_only(a):
        return _with_meta(_mark_nullable(b), a, b)
    if _null_only(b):
        return _with_meta(_mark_nullable(a), a, b)

    a_null = a.get("nullable") is True
    b_null = b.get("nullable") is True
    a2 = {k: v for k, v in a.items() if k != "nullable"}
    b2 = {k: v for k, v in b.items() if k != "nullable"}
    core = _merge_core(a2, b2, path)
    if a_null or b_null:
        if isinstance(core, dict) and not _null_only(core):
            merged = copy.deepcopy(core)
            merged["nullable"] = True
            return merged
        return core
    return core


def _merge_core(a: dict, b: dict, path: str) -> Any:
    if shape_dumps(a) == shape_dumps(b):
        return _with_meta(b, a, b)
    if _is_empty(a):
        return _with_meta(b, a, b)
    if _is_empty(b):
        return _with_meta(a, a, b)

    a_enum = a.get("enum") if isinstance(a.get("enum"), list) else None
    b_enum = b.get("enum") if isinstance(b.get("enum"), list) else None
    if a_enum is not None and b_enum is not None:
        if sorted(a_enum, key=_literal_sort_key) == sorted(b_enum, key=_literal_sort_key):
            base = _merge_core(
                {k: v for k, v in a.items() if k != "enum"},
                {k: v for k, v in b.items() if k != "enum"},
                path,
            )
            if not isinstance(base, dict):
                raise _MergeConflict(path, "enum vs non-object schema")
            merged = copy.deepcopy(base)
            merged["enum"] = copy.deepcopy(b_enum)
            return _with_meta(merged, a, b)
        raise _MergeConflict(path, f"enum values differ ({a_enum!r} vs {b_enum!r})")
    if a_enum is not None or b_enum is not None:
        enum_side = a if a_enum is not None else b
        plain_side = b if a_enum is not None else a
        enum_kinds = _kinds(enum_side)
        plain_kinds = _kinds(plain_side)
        if not enum_kinds:
            raise _MergeConflict(path, "cannot infer enum type")
        if plain_kinds and not (enum_kinds & plain_kinds):
            raise _MergeConflict(
                path,
                f"enum type {sorted(enum_kinds)} vs {sorted(plain_kinds)}",
            )
        return _with_meta(plain_side, a, b)

    if _is_unionish(a) or _is_unionish(b):
        return _merge_union(a, b, path)
    if _is_objectish(a) and _is_objectish(b):
        return _merge_object(a, b, path)
    if _is_objectish(a) != _is_objectish(b):
        raise _MergeConflict(path, "object schema vs non-object schema")

    ka = _kinds(a)
    kb = _kinds(b)
    if ka and kb and ka <= {"integer", "number"} and kb <= {"integer", "number"}:
        return _with_meta({"type": "number"}, a, b)
    if not ka or not kb:
        raise _MergeConflict(path, "schemas have no compatible type")
    if not (ka & kb):
        raise _MergeConflict(path, f"incompatible types {sorted(ka)} vs {sorted(kb)}")

    union = sorted(ka | kb)
    merged: dict[str, Any] = {}
    if "array" in union:
        ia = a.get("items", _MISSING) if "array" in ka else _MISSING
        ib = b.get("items", _MISSING) if "array" in kb else _MISSING
        if ia is not _MISSING and ib is not _MISSING:
            merged["items"] = _merge(ia, ib, f"{path}.items")
        elif ia is not _MISSING:
            merged["items"] = copy.deepcopy(ia)
        elif ib is not _MISSING:
            merged["items"] = copy.deepcopy(ib)
    if "object" in union:
        return _merge_object(a, b, path)
    merged["type"] = union[0] if len(union) == 1 else union
    return _with_meta(merged, a, b)


def _merge_union(a: dict, b: dict, path: str) -> Any:
    members: list[Any] = []
    for side in (a, b):
        structural = {k for k in side if k in STRUCTURAL_KEYS and k != "nullable"}
        only_union = structural == {"oneOf"} or structural == {"anyOf"}
        if only_union:
            key = "oneOf" if "oneOf" in side else "anyOf"
            members.extend(copy.deepcopy(side[key]))
        else:
            members.append(copy.deepcopy(side))
    uniq: list[Any] = []
    seen: set[str] = set()
    for member in members:
        key = shape_dumps(member)
        if key in seen:
            continue
        seen.add(key)
        uniq.append(member)
    if len(uniq) == 1:
        return _with_meta(uniq[0], a, b) if isinstance(uniq[0], dict) else uniq[0]
    return _with_meta({"anyOf": uniq}, a, b)


def _is_inline_object(node: Any) -> bool:
    if not isinstance(node, dict):
        return False
    if any(k in node for k in ("$ref", "oneOf", "anyOf", "not")):
        return False
    if node.get("nullable") is True:
        return False
    if node.get("type") not in (None, "object"):
        return False
    return any(k in node for k in ("properties", "required", "additionalProperties", "patternProperties"))


def _combine_additional_properties(values: list[Any], path: str) -> Any:
    result = values[0]
    for value in values[1:]:
        if result is True or value is True:
            result = True
        elif result is False:
            result = copy.deepcopy(value)
        elif value is False:
            pass
        elif isinstance(result, dict) and isinstance(value, dict):
            result = _merge(result, value, f"{path}.additionalProperties")
        else:
            result = True
    return result


def _merge_object(a: dict, b: dict, path: str) -> dict:
    def collect(node: dict, node_path: str) -> tuple[dict, set[str], list[Any], list[Any], dict]:
        props: dict[str, Any] = {}
        required: set[str] = set()
        non_object: list[Any] = []
        addl: list[Any] = []
        patterns: dict[str, Any] = {}
        root_ref = node.get("$ref")
        if isinstance(root_ref, str):
            non_object.append({"$ref": root_ref})

        def absorb(part: dict, part_path: str) -> None:
            part_props = part.get("properties")
            if isinstance(part_props, dict):
                for pname, pschema in part_props.items():
                    if pname in props:
                        props[pname] = _merge(props[pname], pschema, f"{part_path}.properties.{pname}")
                    else:
                        props[pname] = copy.deepcopy(pschema)
            req = part.get("required")
            if isinstance(req, list):
                required.update(r for r in req if isinstance(r, str))
            if "additionalProperties" in part:
                addl.append(part["additionalProperties"])
            pats = part.get("patternProperties")
            if isinstance(pats, dict):
                for pat_key, pat_schema in pats.items():
                    if pat_key in patterns:
                        patterns[pat_key] = _merge(patterns[pat_key], pat_schema, f"{part_path}.patternProperties")
                    else:
                        patterns[pat_key] = copy.deepcopy(pat_schema)

        absorb(node, node_path)
        allof = node.get("allOf")
        if isinstance(allof, list):
            for index, member in enumerate(allof):
                member_path = f"{node_path}.allOf[{index}]"
                if _is_inline_object(member):
                    absorb(member, member_path)
                elif isinstance(member, dict):
                    non_object.append(copy.deepcopy(member))
        return props, required, non_object, addl, patterns

    props_a, req_a, nonobj_a, addl_a, pats_a = collect(a, path)
    props_b, req_b, nonobj_b, addl_b, pats_b = collect(b, path)

    merged_props: dict[str, Any] = copy.deepcopy(props_a)
    for pname, pschema in props_b.items():
        if pname in merged_props:
            merged_props[pname] = _merge(merged_props[pname], pschema, f"{path}.properties.{pname}")
        else:
            merged_props[pname] = copy.deepcopy(pschema)

    merged_nonobj: list[Any] = []
    seen: set[str] = set()
    for member in nonobj_a + nonobj_b:
        key = shape_dumps(member)
        if key not in seen:
            seen.add(key)
            merged_nonobj.append(member)

    merged_pats: dict[str, Any] = copy.deepcopy(pats_a)
    for pat_key, pat_schema in pats_b.items():
        if pat_key in merged_pats:
            merged_pats[pat_key] = _merge(merged_pats[pat_key], pat_schema, f"{path}.patternProperties")
        else:
            merged_pats[pat_key] = copy.deepcopy(pat_schema)

    merged_addl = _combine_additional_properties(addl_a + addl_b, path) if (addl_a or addl_b) else _MISSING
    union_kinds = sorted(set(_kinds(a)) | set(_kinds(b)) | {"object"})
    result: dict[str, Any] = {}
    if merged_nonobj:
        result["allOf"] = merged_nonobj
    result["type"] = union_kinds[0] if len(union_kinds) == 1 else union_kinds
    if merged_props:
        result["properties"] = merged_props
    merged_required = sorted(req_a & req_b)
    if merged_required:
        result["required"] = merged_required
    if merged_pats:
        result["patternProperties"] = merged_pats
    if merged_addl is not _MISSING:
        result["additionalProperties"] = merged_addl
    return _with_meta(result, a, b)


def merge_schema(a: Any, b: Any, schema_name: str, slices: list[str]) -> Any:
    try:
        return _merge(a, b, "$")
    except _MergeConflict as exc:
        raise SchemaConflict(schema_name, slices, f"{exc.path}: {exc.reason}", merge_failure=True) from None


# ---------------------------------------------------------------------------
# Type-name sanitization
# ---------------------------------------------------------------------------


def sanitize_type_name(name: str) -> str:
    cleaned = re.sub(r"[^A-Za-z0-9_$]", "_", name)
    if not cleaned:
        cleaned = "_"
    if cleaned[0].isdigit():
        cleaned = "_" + cleaned
    if cleaned in RESERVED_WORDS:
        cleaned += "_"
    return cleaned


def build_type_names(names: list[str]) -> dict[str, str]:
    mapping: dict[str, str] = {}
    used: set[str] = set()
    for name in sorted(names):
        base = sanitize_type_name(name)
        candidate = base
        suffix = 2
        while candidate in used:
            candidate = f"{base}_{suffix}"
            suffix += 1
        used.add(candidate)
        mapping[name] = candidate
    return mapping


def ts_literal(value: Any) -> str:
    if value is None:
        return "null"
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return repr(value)
    if isinstance(value, str):
        return json.dumps(value, ensure_ascii=False)
    return json.dumps(value, ensure_ascii=False)


def ts_property_key(key: str) -> str:
    if IDENT_RE.match(key) and key not in RESERVED_WORDS:
        return key
    return json.dumps(key, ensure_ascii=False)


# ---------------------------------------------------------------------------
# TypeScript emitter
# ---------------------------------------------------------------------------


class TsEmitter:
    def __init__(self, type_names: dict[str, str]):
        self.type_names = type_names
        self.unresolved_refs: set[str] = set()

    # -- refs ----------------------------------------------------------------

    def _resolve_ref(self, ref: str) -> str | None:
        prefix = "#/components/schemas/"
        if ref.startswith(prefix):
            raw_name = ref[len(prefix):]
            if "/" not in raw_name:
                name = raw_name.replace("~1", "/").replace("~0", "~")
                if name in self.type_names:
                    return self.type_names[name]
            return None
        for prefix in ("#/definitions/", "#/$defs/"):
            if ref.startswith(prefix):
                raw_name = ref[len(prefix):]
                if "/" not in raw_name:
                    name = raw_name.replace("~1", "/").replace("~0", "~")
                    if name in self.type_names:
                        return self.type_names[name]
        return None

    def _render_ref(self, ref: str) -> str:
        resolved = self._resolve_ref(ref)
        if resolved is None:
            self.unresolved_refs.add(ref)
            return "unknown"
        return resolved

    # -- JSDoc ---------------------------------------------------------------

    @staticmethod
    def _escape_jsdoc(text: str) -> str:
        return text.replace("*/", "* /").rstrip()

    def _format_notes(self, schema: Any) -> list[str]:
        if not isinstance(schema, dict):
            return []
        fmt = schema.get("format")
        if not isinstance(fmt, str) or not fmt:
            return []
        note = FORMAT_NOTES.get(fmt, f"Schema format: {fmt}.")
        return [note]

    def _ref_notes(self, schema: Any) -> list[str]:
        if not isinstance(schema, dict):
            return []
        ref = schema.get("$ref")
        if isinstance(ref, str) and self._resolve_ref(ref) is None:
            return [f"Unresolved $ref: {ref}."]
        return []

    def _jsdoc_lines(self, schema: Any, pad: str, extra_notes: list[str] | None = None) -> list[str]:
        notes: list[str] = []
        if isinstance(schema, dict):
            desc = schema.get("description")
            if isinstance(desc, str) and desc.strip():
                notes.append(desc.strip())
        notes.extend(extra_notes or [])
        notes.extend(self._format_notes(schema))
        notes.extend(self._ref_notes(schema))
        lines: list[str] = []
        for note in notes:
            for line in note.splitlines() or [""]:
                lines.append(self._escape_jsdoc(line))
        if not lines:
            return []
        if len(lines) == 1:
            return [f"{pad}/** {lines[0]} */"]
        return [f"{pad}/**", *[f"{pad} * {line}".rstrip() for line in lines], f"{pad} */"]

    # -- unions / intersections ---------------------------------------------

    @staticmethod
    def _dedupe(exprs: list[str]) -> list[str]:
        seen: set[str] = set()
        out: list[str] = []
        for expr in exprs:
            if expr not in seen:
                seen.add(expr)
                out.append(expr)
        return out

    def _union_schemas(self, schemas: list[Any], pad: str, head: int) -> str:
        inline = [self.render(s, pad, head) for s in schemas]
        if any(expr == "unknown" for expr in inline):
            return "unknown"
        inline = self._dedupe(inline)
        if len(inline) == 1:
            return inline[0]
        joined = " | ".join(inline)
        if all("\n" not in expr for expr in inline) and len(pad) + head + len(joined) <= PRINT_WIDTH:
            return joined
        members = self._dedupe([self.render(s, pad + INDENT, len(pad) + len(INDENT) + 2) for s in schemas])
        if any(member == "unknown" for member in members):
            return "unknown"
        return "\n" + "\n".join(f"{pad}{INDENT}| {member}" for member in members)

    def _union_exprs(self, exprs: list[str], pad: str, head: int) -> str:
        exprs = self._dedupe([expr for expr in exprs if expr is not None])
        if not exprs:
            return "never"
        if any(expr == "unknown" for expr in exprs):
            return "unknown"
        if len(exprs) == 1:
            return exprs[0]
        joined = " | ".join(exprs)
        if all("\n" not in expr for expr in exprs) and len(pad) + head + len(joined) <= PRINT_WIDTH:
            return joined
        return "\n" + "\n".join(f"{pad}{INDENT}| {expr}" for expr in exprs)

    def _intersection(self, parts: list[str], pad: str, head: int) -> str:
        parts = [part for part in self._dedupe(parts) if part and part != "unknown"]
        if not parts:
            return "unknown"
        if len(parts) == 1:
            return parts[0]
        joined = " & ".join(parts)
        if "\n" not in joined:
            if len(pad) + head + len(joined) <= PRINT_WIDTH:
                return joined
            return "\n" + "\n".join(f"{pad}{INDENT}& {part}" for part in parts)
        return joined

    # -- object / array ------------------------------------------------------

    def _property_lines(self, key: str, prop_schema: Any, required: bool, pad: str) -> list[str]:
        lines = self._jsdoc_lines(prop_schema, pad)
        key_ts = ts_property_key(key)
        optional = "" if required else "?"
        head = len(key_ts) + len(optional) + 2
        expr = self.render(prop_schema, pad, head)
        if expr.startswith("\n"):
            lines.append(f"{pad}{key_ts}{optional}:{expr};")
        else:
            lines.append(f"{pad}{key_ts}{optional}: {expr};")
        return lines

    def _object_members(self, schema: dict, pad: str) -> list[str]:
        props = schema.get("properties") if isinstance(schema.get("properties"), dict) else {}
        required_raw = schema.get("required")
        required = {r for r in required_raw if isinstance(r, str)} if isinstance(required_raw, list) else set()
        lines: list[str] = []
        for key in sorted(props, key=lambda k: (k not in required, k)):
            lines.extend(self._property_lines(key, props[key], key in required, pad))
        return lines

    def _render_object(self, schema: dict, pad: str, head: int) -> str:
        props = schema.get("properties") if isinstance(schema.get("properties"), dict) else {}
        required_raw = schema.get("required")
        required = {r for r in required_raw if isinstance(r, str)} if isinstance(required_raw, list) else set()
        patterns = schema.get("patternProperties") if isinstance(schema.get("patternProperties"), dict) else {}
        addl = schema.get("additionalProperties", _MISSING)

        index_values: list[Any] = list(patterns.values())
        if isinstance(addl, dict):
            index_values.append(addl)

        if not props:
            if index_values:
                value_schema: Any = index_values[0] if len(index_values) == 1 else {"anyOf": index_values}
                value = self.render(value_schema, pad + INDENT, len(pad) + len(INDENT) + len("Record<string, "))
                if value.startswith("\n"):
                    lines = [f"{pad}Record<string,", *value.splitlines(), f"{pad}>"]
                    return "\n".join(lines)
                return f"Record<string, {value}>"
            if addl is True:
                return "Record<string, unknown>"
            if addl is False:
                return "Record<string, never>"
            return "Record<string, unknown>"

        lines = ["{"]
        member_pad = pad + INDENT
        for key in sorted(props, key=lambda k: (k not in required, k)):
            lines.extend(self._property_lines(key, props[key], key in required, member_pad))
        if addl is True and not index_values:
            lines.append(f"{member_pad}[key: string]: unknown;")
        lines.append(f"{pad}}}")
        obj = "\n".join(lines)

        if index_values:
            value_schema = index_values[0] if len(index_values) == 1 else {"anyOf": index_values}
            value = self.render(value_schema, pad, len("Record<string, "))
            return f"{obj} & Record<string, {value}>"
        return obj

    def _render_kind(self, kind: str, schema: dict, pad: str, head: int) -> str:
        if kind == "string":
            if schema.get("format") == "binary":
                return "Blob"
            return "string"
        if kind in ("integer", "number"):
            return "number"
        if kind == "boolean":
            return "boolean"
        if kind == "null":
            return "null"
        if kind == "array":
            items = schema.get("items", _MISSING)
            if items is _MISSING or items is None or items is True:
                return "Array<unknown>"
            if isinstance(items, list):
                rendered = [self.render(item, pad, head + 1) for item in items]
                return "[" + ", ".join(rendered) + "]"
            item_expr = self.render(items, pad, head + len("Array<"))
            return f"Array<{item_expr}>"
        if kind == "object":
            return self._render_object(schema, pad, head)
        return "unknown"

    # -- base / render -------------------------------------------------------

    def _schema_types(self, schema: dict) -> list[str]:
        raw_type = schema.get("type")
        if isinstance(raw_type, str):
            return [raw_type]
        if isinstance(raw_type, list):
            return [t for t in raw_type if isinstance(t, str)]
        return []

    def _render_own(self, schema: dict, pad: str, head: int, has_combinators: bool) -> str | None:
        enum = schema.get("enum")
        if isinstance(enum, list):
            values = [value for value in enum if value is not None]
            if not values:
                return "null" if any(value is None for value in enum) else "never"
            return self._union_exprs([ts_literal(value) for value in values], pad, head)
        if "const" in schema:
            return ts_literal(schema["const"])
        types = self._schema_types(schema)
        non_null = sorted({t for t in types if t != "null"})
        if non_null:
            if (
                non_null == ["object"]
                and has_combinators
                and not any(k in schema for k in ("properties", "additionalProperties", "patternProperties"))
            ):
                return None  # `type: object` only annotates the allOf/oneOf wrapper
            kind_exprs = [self._render_kind(kind, schema, pad, head) for kind in non_null]
            if len(kind_exprs) == 1:
                return kind_exprs[0]
            return self._union_exprs(kind_exprs, pad, head)
        if not non_null and "null" in types:
            return "null"
        if any(k in schema for k in ("properties", "additionalProperties", "patternProperties")):
            return self._render_object(schema, pad, head)
        if "items" in schema:
            return self._render_kind("array", schema, pad, head)
        if "not" in schema:
            return "unknown"
        return None

    def _render_base(self, schema: Any, pad: str, head: int) -> str:
        if not isinstance(schema, dict):
            return "unknown"
        parts: list[str] = []
        ref = schema.get("$ref")
        if isinstance(ref, str):
            ref_expr = self._render_ref(ref)
            if ref_expr != "unknown":
                parts.append(ref_expr)
        allof = schema.get("allOf")
        if isinstance(allof, list):
            for member in allof:
                expr = self.render(member, pad, head)
                if expr != "unknown":
                    parts.append(expr)
        union_expr: str | None = None
        for key in ("oneOf", "anyOf"):
            members = schema.get(key)
            if isinstance(members, list):
                union_expr = self._union_schemas(members, pad, head)
                break
        if union_expr is not None and union_expr != "unknown":
            parts.append(union_expr)
        has_combinators = bool(allof) or union_expr is not None
        own = self._render_own(schema, pad, head, has_combinators)
        if own is not None and own != "unknown":
            parts.append(own)
        if not parts:
            return "unknown"
        return self._intersection(parts, pad, head)

    def render(self, schema: Any, pad: str = "", head: int = 0) -> str:
        if isinstance(schema, bool) or schema is None or not isinstance(schema, dict):
            return "unknown"
        types = self._schema_types(schema)
        nullable = schema.get("nullable") is True or "null" in types
        enum = schema.get("enum")
        if isinstance(enum, list) and any(value is None for value in enum):
            nullable = True
        base = self._render_base(schema, pad, head)
        if not nullable:
            return base
        if base in ("null", "unknown"):
            return base
        if "\n" not in base and len(pad) + head + len(base) + len(" | null") <= PRINT_WIDTH:
            return base + " | null"
        base2 = self._render_base(schema, pad + INDENT, len(pad) + len(INDENT) + 2)
        return "\n" + f"{pad}{INDENT}| {base2}" + "\n" + f"{pad}{INDENT}| null"

    # -- declarations --------------------------------------------------------

    def _can_interface(self, schema: Any) -> bool:
        if not isinstance(schema, dict):
            return False
        if schema.get("nullable") is True:
            return False
        raw_type = schema.get("type")
        if isinstance(raw_type, list):
            return False
        if raw_type not in (None, "object"):
            return False
        for key in ("$ref", "allOf", "oneOf", "anyOf", "enum", "const", "not", "patternProperties"):
            if key in schema:
                return False
        props = schema.get("properties")
        if not isinstance(props, dict) or not props:
            return False
        addl = schema.get("additionalProperties", _MISSING)
        if addl is not _MISSING and not isinstance(addl, bool):
            return False
        return True

    def render_decl(self, name: str, schema: Any, sources: list[str], merged_slices: list[str] | None = None) -> str:
        ts_name = self.type_names[name]
        lines: list[str] = []
        if merged_slices:
            lines.append(
                f"// MERGED from {' + '.join(merged_slices)} (divergent; see docs/api/codegen.md)"
            )
        lines.extend(self._jsdoc_lines(schema, ""))
        if self._can_interface(schema):
            lines.append(f"export interface {ts_name} {{")
            lines.extend(self._object_members(schema, INDENT))
            if schema.get("additionalProperties") is True:
                lines.append(f"{INDENT}[key: string]: unknown;")
            lines.append("}")
        else:
            head = len(f"export type {ts_name} = ")
            expr = self.render(schema, "", head)
            if expr.startswith("\n"):
                lines.append(f"export type {ts_name} ={expr};")
            else:
                lines.append(f"export type {ts_name} = {expr};")
        return "\n".join(lines)


# ---------------------------------------------------------------------------
# Contract collection
# ---------------------------------------------------------------------------


def collect_contract(slices: list[Slice], strict_conflicts: bool = False) -> Contract:
    ordered = sorted(slices, key=lambda s: s.name)
    grouped: dict[str, list[tuple[str, Any]]] = {}
    for sl in ordered:
        components = sl.data.get("components")
        if components is not None and not isinstance(components, dict):
            raise GeneratorError(f"{_rel(sl.path)}: components must be a JSON object")
        if isinstance(components, dict):
            schemas = components.get("schemas")
            if schemas is not None and not isinstance(schemas, dict):
                raise GeneratorError(f"{_rel(sl.path)}: components.schemas must be a JSON object")
            if isinstance(schemas, dict):
                for name, schema in sorted(schemas.items()):
                    grouped.setdefault(name, []).append((sl.name, schema))
        paths = sl.data.get("paths")
        if paths is not None and not isinstance(paths, dict):
            raise GeneratorError(f"{_rel(sl.path)}: paths must be a JSON object")

    contract = Contract(slice_count=len(ordered))
    contract.type_names = build_type_names(sorted(grouped))
    contract.schema_definition_count = sum(len(defs) for defs in grouped.values())

    for name in sorted(grouped):
        defs = grouped[name]
        slice_names = [slice_name for slice_name, _ in defs]
        contract.sources[name] = slice_names
        if len(defs) == 1:
            contract.schemas[name] = defs[0][1]
            continue
        normalized = [(slice_name, normalize_schema(schema)) for slice_name, schema in defs]
        shapes = [shape_dumps(schema) for _, schema in normalized]
        if len(set(shapes)) == 1:
            contract.schemas[name] = defs[0][1]  # first slice alphabetically is deterministic and richest
            continue
        if strict_conflicts:
            others = [(slice_name, schema) for (slice_name, schema), s in zip(normalized[1:], shapes[1:]) if s != shapes[0]]
            diff = conflict_paths(normalized[0][1], others)
            raise SchemaConflict(name, slice_names, diff)
        acc = normalized[0][1]
        acc_slices = [slice_names[0]]
        for slice_name, schema in normalized[1:]:
            acc = merge_schema(acc, schema, name, acc_slices + [slice_name])
            acc_slices.append(slice_name)
        contract.schemas[name] = acc
        contract.merged[name] = slice_names
        contract.warnings.append(
            f"schema {name!r} is defined differently in {' and '.join(slice_names)}; "
            "merged structurally (properties union, required intersection, type union); "
            "see docs/api/codegen.md"
        )
    contract.operations = collect_operations(ordered)
    return contract


def _pick_media(content: Any) -> Any:
    if not isinstance(content, dict):
        return None
    preferred = content.get("application/json")
    if isinstance(preferred, dict) and preferred.get("schema") is not None:
        return preferred["schema"]
    for key in sorted(content):
        media = content[key]
        if isinstance(media, dict) and media.get("schema") is not None:
            return media["schema"]
    return None


def _synthesize_operation_id(method: str, path: str) -> str:
    slug = re.sub(r"[^A-Za-z0-9]+", "_", path).strip("_")
    return f"{method.lower()}_{slug}" if slug else method.lower()


def _pick_response(op: dict) -> tuple[int | None, Any, bool]:
    responses = op.get("responses")
    if not isinstance(responses, dict):
        return None, None, False
    candidates: list[tuple[int, str, Any]] = []
    for code, response in responses.items():
        if isinstance(code, str) and code.isdigit() and 200 <= int(code) < 300:
            candidates.append((int(code), code, response))
    if not candidates:
        return None, None, False
    candidates.sort(key=lambda item: (item[0], item[1]))
    status, _, response = next((item for item in candidates if item[1] == "200"), candidates[0])
    if not isinstance(response, dict):
        return status, None, False
    schema = _pick_media(response.get("content"))
    if schema is None:
        return status, None, False
    return status, schema, True


def collect_operations(slices: list[Slice]) -> list[Operation]:
    operations: list[Operation] = []
    seen: dict[tuple[str, str], str] = {}
    for sl in sorted(slices, key=lambda s: s.name):
        paths = sl.data.get("paths")
        if not isinstance(paths, dict):
            continue
        for path in sorted(paths):
            item = paths[path]
            if not isinstance(item, dict):
                continue
            for method_lower in HTTP_METHODS:
                op = item.get(method_lower)
                if not isinstance(op, dict):
                    continue
                method = method_lower.upper()
                key = (method, path)
                if key in seen:
                    raise GeneratorError(
                        f"duplicate operation {method} {path} in {seen[key]} and {sl.name}"
                    )
                seen[key] = sl.name
                raw_id = op.get("operationId")
                operation_id = raw_id if isinstance(raw_id, str) and raw_id else _synthesize_operation_id(method, path)
                request_schema = None
                has_request = False
                request_body = op.get("requestBody")
                if isinstance(request_body, dict):
                    request_schema = _pick_media(request_body.get("content"))
                    has_request = request_schema is not None
                status, response_schema, has_response = _pick_response(op)
                summary = op.get("summary") if isinstance(op.get("summary"), str) else None
                operations.append(
                    Operation(
                        method=method,
                        path=path,
                        operation_id=operation_id,
                        slice=sl.name,
                        summary=summary or None,
                        request=request_schema,
                        has_request=has_request,
                        response=response_schema,
                        has_response=has_response,
                        response_status=status,
                    )
                )
    operations.sort(key=lambda o: (o.path, METHOD_ORDER.get(o.method, 99), o.method, o.operation_id, o.slice))
    return operations


# ---------------------------------------------------------------------------
# Module rendering
# ---------------------------------------------------------------------------


def _section(title: str) -> str:
    rule = "// " + "-" * 75
    return f"{rule}\n// {title}\n{rule}"


def render_module(contract: Contract) -> str:
    emitter = TsEmitter(contract.type_names)
    blocks: list[str] = []

    header = "\n".join(
        [
            "/**",
            " * AUTO-GENERATED by scripts/gen-contract-types.py — do not edit; run"
            " `python3 scripts/gen-contract-types.py`.",
            " *",
            f" * Source: docs/api/domains/*.json ({contract.slice_count} slices, "
            f"{contract.schema_definition_count} schema definitions → {len(contract.schemas)} unique"
            f" component schemas, {len(contract.operations)} HTTP operations).",
            " * Regenerate: `python3 scripts/gen-contract-types.py` (also `make contract-types`"
            " and `cd web && npm run types:contract`).",
            " * Drift check: `python3 scripts/gen-contract-types.py --check`"
            " (also `make contract-types-check`).",
            " * Policy, duplicate merging, and known limits: docs/api/codegen.md.",
            " * OWUI v0.14.3 wire shapes stay the compatibility floor; contract slices are the"
            " source of truth.",
            " */",
        ]
    )
    blocks.append(header)

    blocks.append(_section("Component schemas — docs/api/domains/*.json components.schemas"))

    schema_names = sorted(contract.schemas)
    declarations: list[str] = []
    for name in schema_names:
        decl = emitter.render_decl(
            name,
            contract.schemas[name],
            contract.sources.get(name, []),
            contract.merged.get(name),
        )
        declarations.append(decl)
    blocks.append("\n\n".join(declarations) if declarations else "// (no component schemas in slices)")

    map_lines = ["/** Lookup from contract component schema name to its generated TypeScript type. */", "export interface ContractSchemas {"]
    for name in schema_names:
        map_lines.append(f"{INDENT}{ts_property_key(name)}: {contract.type_names[name]};")
    map_lines.append("}")
    map_lines.append("")
    map_lines.append("export type ContractSchemaName = keyof ContractSchemas;")
    blocks.append("\n".join(map_lines))

    blocks.append(_section("API operations — docs/api/domains/*.json paths"))

    methods = sorted({op.method for op in contract.operations}, key=lambda m: METHOD_ORDER.get(m, 99))
    op_lines: list[str] = []
    if methods:
        op_lines.append("export type HttpMethod = " + emitter._union_exprs([ts_literal(m) for m in methods], "", len("export type HttpMethod = ")) + ";")
    else:
        op_lines.append("export type HttpMethod = never;")
    operation_ids = sorted({op.operation_id for op in contract.operations})
    if operation_ids:
        id_union = emitter._union_exprs(
            [ts_literal(operation_id) for operation_id in operation_ids],
            "",
            len("export type ApiOperationId = "),
        )
        if id_union.startswith("\n"):
            op_lines.append(f"export type ApiOperationId ={id_union};")
        else:
            op_lines.append(f"export type ApiOperationId = {id_union};")
    else:
        op_lines.append("export type ApiOperationId = never;")
    blocks.append("\n".join(op_lines))

    entry_pad = INDENT * 2
    path_lines = [
        "/** Operation table keyed by \"METHOD /path\"; request/response types are derived from the",
        " * slice's JSON schema and omitted when the contract does not specify a derivable schema. */",
        "export interface ApiPaths {",
    ]
    for op in contract.operations:
        if op.summary:
            path_lines.extend(emitter._jsdoc_lines({"description": op.summary}, INDENT))
        key = json.dumps(f"{op.method} {op.path}", ensure_ascii=False)
        path_lines.append(f"{INDENT}{key}: {{")
        path_lines.append(f"{entry_pad}method: {ts_literal(op.method)};")
        path_lines.append(f"{entry_pad}path: {ts_literal(op.path)};")
        path_lines.append(f"{entry_pad}operationId: {ts_literal(op.operation_id)};")
        path_lines.append(f"{entry_pad}slice: {ts_literal(op.slice)};")
        if op.has_request:
            expr = emitter.render(op.request, entry_pad, len("request: "))
            if expr.startswith("\n"):
                path_lines.append(f"{entry_pad}request:{expr};")
            else:
                path_lines.append(f"{entry_pad}request: {expr};")
        if op.response_status is not None:
            path_lines.append(f"{entry_pad}responseStatus: {op.response_status};")
        if op.has_response:
            expr = emitter.render(op.response, entry_pad, len("response: "))
            if expr.startswith("\n"):
                path_lines.append(f"{entry_pad}response:{expr};")
            else:
                path_lines.append(f"{entry_pad}response: {expr};")
        path_lines.append(f"{INDENT}}};")
    path_lines.append("}")
    path_lines.append("")
    path_lines.append("export type ApiPathKey = keyof ApiPaths;")
    path_lines.append("")
    path_lines.append("/** Alias for {@link ApiPaths}; the generated operation table. */")
    path_lines.append("export type GeneratedApiPaths = ApiPaths;")
    blocks.append("\n".join(path_lines))

    content = "\n\n".join(blocks) + "\n"
    if emitter.unresolved_refs:
        for ref in sorted(emitter.unresolved_refs):
            contract.warnings.append(f"unresolved $ref rendered as `unknown`: {ref}")
    return content


def generate_from_slices(slices: list[Slice], strict_conflicts: bool = False) -> tuple[str, Contract, list[str]]:
    contract = collect_contract(slices, strict_conflicts=strict_conflicts)
    content = render_module(contract)
    return content, contract, sorted(contract.warnings)


def generate(domains_dir: Path = DOMAINS_DIR, strict_conflicts: bool = False) -> tuple[str, Contract, list[str]]:
    return generate_from_slices(load_slices(domains_dir), strict_conflicts=strict_conflicts)


# ---------------------------------------------------------------------------
# CLI
# ---------------------------------------------------------------------------


def fail(message: str) -> None:
    print(f"gen-contract-types: error: {message}", file=sys.stderr)
    sys.exit(1)


def _diff_summary(path: Path, on_disk: str | None, content: str, rel: str) -> list[str]:
    generated_lines = content.splitlines()
    if on_disk is None:
        return [
            f"  - {rel} (missing on disk; would add {len(generated_lines)} lines)",
        ]
    disk_lines = on_disk.splitlines()
    diff_lines = list(
        difflib.unified_diff(disk_lines, generated_lines, fromfile=rel, tofile=rel, lineterm="", n=1)
    )
    added = sum(1 for line in diff_lines if line.startswith("+") and not line.startswith("+++"))
    removed = sum(1 for line in diff_lines if line.startswith("-") and not line.startswith("---"))
    hunks = sum(1 for line in diff_lines if line.startswith("@@"))
    out = [f"  - {rel} (+{added}/-{removed} lines, {hunks} hunk(s))"]
    shown = 0
    limit = 40
    for line in diff_lines:
        if shown >= limit:
            out.append("  ... (diff truncated)")
            break
        out.append("  " + line)
        shown += 1
    return out


def _run_self_test() -> int:
    if not SELF_TEST_PATH.is_file():
        fail(f"self-test file not found: {_rel(SELF_TEST_PATH)}")
    spec = importlib.util.spec_from_file_location("test_gen_contract_types", SELF_TEST_PATH)
    if spec is None or spec.loader is None:
        fail(f"cannot load self-test file: {_rel(SELF_TEST_PATH)}")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    suite = unittest.defaultTestLoader.loadTestsFromModule(module)
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    return 0 if result.wasSuccessful() else 1


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Generate TypeScript client types from docs/api/domains/*.json contract slices"
    )
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument(
        "--check",
        action="store_true",
        help="do not write; exit 1 if generated output on disk differs, with a diff summary",
    )
    modes.add_argument(
        "--stdout",
        action="store_true",
        help="print the generated module to stdout instead of writing it",
    )
    modes.add_argument(
        "--self-test",
        action="store_true",
        help="run the generator unit tests (scripts/test_gen_contract_types.py) and exit",
    )
    parser.add_argument("--out", metavar="PATH", help="write/check PATH instead of the default output")
    parser.add_argument(
        "--strict-conflicts",
        action="store_true",
        help="fail on any divergent same-name duplicate schema (future gate; default merges compatibly)",
    )
    parser.add_argument(
        "--domains-dir",
        metavar="DIR",
        default=str(DOMAINS_DIR),
        help="override the contract slices directory (default: docs/api/domains)",
    )
    parser.add_argument(
        "--quiet",
        action="store_true",
        help="suppress merge warnings on stderr",
    )
    args = parser.parse_args(argv)

    if args.self_test:
        return _run_self_test()

    domains_dir = Path(args.domains_dir)
    if not domains_dir.is_absolute():
        domains_dir = (Path.cwd() / domains_dir).resolve()
    out_path = Path(args.out).expanduser() if args.out else OUTPUT_PATH
    if not out_path.is_absolute():
        out_path = (Path.cwd() / out_path).resolve()

    try:
        content, contract, warnings = generate(domains_dir, strict_conflicts=args.strict_conflicts)
    except GeneratorError as exc:
        fail(str(exc))
        return 1  # unreachable; fail() exits

    if not args.quiet:
        for warning in warnings:
            print(f"gen-contract-types: warning: {warning}", file=sys.stderr)

    rel_out = _rel(out_path)
    summary = f"{len(contract.schemas)} schemas, {len(contract.operations)} operations, {contract.slice_count} slices"

    if args.stdout:
        sys.stdout.write(content)
        return 0

    if args.check:
        on_disk = out_path.read_text(encoding="utf-8") if out_path.is_file() else None
        if on_disk != content:
            print("gen-contract-types: generated output is stale:", file=sys.stderr)
            for line in _diff_summary(out_path, on_disk, content, rel_out):
                print(line, file=sys.stderr)
            print(
                "gen-contract-types: run `python3 scripts/gen-contract-types.py` and commit the result",
                file=sys.stderr,
            )
            return 1
        print(f"gen-contract-types: output is up to date ({summary})")
        return 0

    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(content, encoding="utf-8")
    print(f"gen-contract-types: wrote {rel_out} ({summary})")
    return 0


if __name__ == "__main__":
    sys.exit(main())
