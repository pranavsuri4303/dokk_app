#!/usr/bin/env python3
"""Unit tests for scripts/gen-contract-types.py (stdlib unittest only).

Run:  python3 -m unittest scripts/test_gen_contract_types.py
      python3 scripts/test_gen_contract_types.py
      python3 scripts/gen-contract-types.py --self-test
"""

from __future__ import annotations

import importlib.util
import json
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
GEN_PATH = REPO_ROOT / "scripts" / "gen-contract-types.py"


def load_generator():
    spec = importlib.util.spec_from_file_location("gen_contract_types", GEN_PATH)
    if spec is None or spec.loader is None:
        raise RuntimeError(f"cannot import {GEN_PATH}")
    module = importlib.util.module_from_spec(spec)
    sys.modules["gen_contract_types"] = module
    spec.loader.exec_module(module)
    return module


GEN = load_generator()


def slice_of(name: str, schemas: dict | None = None, paths: dict | None = None):
    data: dict = {"openapi": "3.1.0", "info": {"title": name, "version": "0"}, "paths": paths or {}}
    if schemas is not None:
        data["components"] = {"schemas": schemas}
    return GEN.Slice(path=Path("/tmp") / name, name=name, data=data)


def render_one(schemas: dict, *, strict: bool = False, paths: dict | None = None):
    return render_many([slice_of("t.json", schemas, paths)], strict=strict)


def render_many(slices: list, *, strict: bool = False):
    content, contract, warnings = GEN.generate_from_slices(slices, strict_conflicts=strict)
    return content, contract, warnings


def decl_of(content: str, name: str) -> str:
    """Return the generated declaration block for a schema type name."""
    needle = f"export interface {name} "
    if needle not in content:
        needle = f"export interface {name} {{"
    if needle not in content:
        needle = f"export type {name} ="
    start = content.index(needle)
    end = content.find("\n\n", start)
    if end == -1:
        end = len(content)
    return content[start:end]


class EmitterTests(unittest.TestCase):
    def test_local_remote_and_unresolved_refs(self):
        content, _, warnings = render_one(
            {
                "Node": {
                    "type": "object",
                    "required": ["id", "child"],
                    "properties": {
                        "id": {"type": "string"},
                        "child": {"$ref": "#/components/schemas/Node"},
                        "other": {"$ref": "#/components/schemas/Missing"},
                        "defs": {"$ref": "#/definitions/Node"},
                        "remote": {"$ref": "https://example.test/schemas.json#/Thing"},
                    },
                }
            }
        )
        node = decl_of(content, "Node")
        self.assertIn("id: string;", node)
        self.assertIn("child: Node;", node)
        self.assertIn("other?: unknown;", node)
        self.assertIn("defs?: Node;", node)
        self.assertIn("remote?: unknown;", node)
        self.assertTrue(any("Missing" in warning for warning in warnings))
        self.assertTrue(any("https://example.test/schemas.json#/Thing" in warning for warning in warnings))

    def test_unresolved_ref_has_jsdoc_note(self):
        content, _, _ = render_one(
            {"Holder": {"type": "object", "properties": {"x": {"$ref": "#/components/schemas/Nope"}}}}
        )
        self.assertIn("Unresolved $ref: #/components/schemas/Nope.", content)
        self.assertIn("x?: unknown;", content)

    def test_enums_and_nullable_enums(self):
        content, _, _ = render_one(
            {
                "Role": {"type": "string", "enum": ["user", "admin"]},
                "OptionalRole": {"type": ["string", "null"], "enum": ["a", "b", None]},
                "Flag": {"type": "boolean", "enum": [True]},
                "Empty": {"type": "string", "enum": []},
            }
        )
        self.assertIn('export type Role = "user" | "admin";', content)
        self.assertIn('export type OptionalRole = "a" | "b" | null;', content)
        self.assertIn("export type Flag = true;", content)
        self.assertIn("export type Empty = never;", content)

    def test_arrays_items_and_tuples(self):
        content, _, _ = render_one(
            {
                "Tags": {"type": "array", "items": {"type": "string"}},
                "AnyList": {"type": "array"},
                "Pair": {"type": "array", "items": [{"type": "string"}, {"type": "integer"}]},
                "NullableList": {"type": ["array", "null"], "items": {"type": "number"}},
                "Objects": {"type": "array", "items": {"type": "object", "properties": {"id": {"type": "string"}}}},
            }
        )
        self.assertIn("export type Tags = Array<string>;", content)
        self.assertIn("export type AnyList = Array<unknown>;", content)
        self.assertIn("export type Pair = [string, number];", content)
        self.assertIn("export type NullableList = Array<number> | null;", content)
        self.assertIn("export type Objects = Array<{", content)
        self.assertIn("    id?: string;", content)

    def test_required_optional_ordering_and_interfaces(self):
        content, _, _ = render_one(
            {
                "User": {
                    "type": "object",
                    "required": ["name", "id"],
                    "properties": {
                        "zeta": {"type": "string"},
                        "name": {"type": "string"},
                        "id": {"type": "string"},
                        "alpha": {"type": "number"},
                    },
                }
            }
        )
        block = decl_of(content, "User")
        self.assertIn("export interface User {", block)
        props = [line.strip() for line in block.splitlines() if line.startswith("    ") and ":" in line]
        self.assertEqual(props, ["id: string;", "name: string;", "alpha?: number;", "zeta?: string;"])

    def test_property_key_quoting_for_reserved_and_odd_names(self):
        content, _, _ = render_one(
            {
                "Weird": {
                    "type": "object",
                    "required": ["delete", "x-foo"],
                    "properties": {
                        "delete": {"type": "boolean"},
                        "x-foo": {"type": "string"},
                        "class": {"type": "string"},
                        "normal_key": {"type": "string"},
                    },
                }
            }
        )
        block = decl_of(content, "Weird")
        self.assertIn('"delete": boolean;', block)
        self.assertIn('"x-foo": string;', block)
        self.assertIn('"class"?: string;', block)
        self.assertIn("normal_key?: string;", block)

    def test_nullable_variants(self):
        content, _, _ = render_one(
            {
                "Base": {"type": "object", "properties": {"id": {"type": "string"}}},
                "A": {"type": "string", "nullable": True},
                "B": {"type": ["string", "null"]},
                "C": {"allOf": [{"$ref": "#/components/schemas/Base"}], "nullable": True},
                "D": {"oneOf": [{"$ref": "#/components/schemas/Base"}, {"type": "null"}]},
                "E": {"type": "object", "nullable": True, "properties": {"x": {"type": "string"}}},
                "F": {"type": ["null"]},
            }
        )
        self.assertIn("export type A = string | null;", content)
        self.assertIn("export type B = string | null;", content)
        self.assertIn("export type C = Base | null;", content)
        self.assertIn("export type D = Base | null;", content)
        self.assertIn("export type F = null;", content)
        e_block = decl_of(content, "E")
        self.assertIn("    | {", e_block)
        self.assertIn("| null;", e_block)

    def test_allof_oneof_anyof(self):
        content, _, _ = render_one(
            {
                "Base": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}},
                "Mixed": {
                    "allOf": [
                        {"$ref": "#/components/schemas/Base"},
                        {"type": "object", "required": ["extra"], "properties": {"extra": {"type": "string"}}},
                    ]
                },
                "Choice": {
                    "oneOf": [
                        {"$ref": "#/components/schemas/Base"},
                        {"type": "object", "properties": {"kind": {"type": "string"}}},
                    ]
                },
                "Loose": {"anyOf": [{"type": "string"}, {"type": "integer"}]},
            }
        )
        mixed = decl_of(content, "Mixed")
        self.assertIn("Base & {", mixed)
        self.assertIn("extra: string;", mixed)
        choice = decl_of(content, "Choice")
        self.assertIn("    | Base", choice)
        self.assertIn("    | {", choice)
        self.assertIn("kind?: string;", choice)
        self.assertIn("export type Loose = string | number;", content)

    def test_additional_and_pattern_properties(self):
        content, _, _ = render_one(
            {
                "A": {"type": "object", "properties": {"id": {"type": "string"}}},
                "NumberMap": {"type": "object", "additionalProperties": {"type": "number"}},
                "OpenMap": {"type": "object", "additionalProperties": True},
                "ClosedEmpty": {"type": "object", "additionalProperties": False},
                "BareObject": {"type": "object"},
                "Closed": {"type": "object", "additionalProperties": False, "properties": {"a": {"type": "string"}}},
                "Open": {"type": "object", "additionalProperties": True, "properties": {"a": {"type": "string"}}},
                "Mixed": {"type": "object", "properties": {"a": {"type": "string"}}, "additionalProperties": {"type": "number"}},
                "Pattern": {
                    "type": "object",
                    "additionalProperties": False,
                    "patternProperties": {"^x-": {"$ref": "#/components/schemas/A"}},
                },
            }
        )
        self.assertIn("export type NumberMap = Record<string, number>;", content)
        self.assertIn("export type OpenMap = Record<string, unknown>;", content)
        self.assertIn("export type ClosedEmpty = Record<string, never>;", content)
        self.assertIn("export type BareObject = Record<string, unknown>;", content)
        closed = decl_of(content, "Closed")
        self.assertIn("export interface Closed {", closed)
        self.assertNotIn("[key: string]", closed)
        open_block = decl_of(content, "Open")
        self.assertIn("export interface Open {", open_block)
        self.assertIn("[key: string]: unknown;", open_block)
        mixed = decl_of(content, "Mixed")
        self.assertIn("} & Record<string, number>;", mixed)
        self.assertIn("export type Pattern = Record<string, A>;", content)

    def test_unknown_and_boolean_schemas(self):
        content, _, _ = render_one(
            {
                "Empty": {},
                "AnySchema": True,
                "NeverSchema": False,
                "Holder": {"type": "object", "properties": {"x": {}, "y": True, "z": False}},
            }
        )
        self.assertIn("export type Empty = unknown;", content)
        self.assertIn("export type AnySchema = unknown;", content)
        self.assertIn("export type NeverSchema = unknown;", content)
        holder = decl_of(content, "Holder")
        self.assertIn("x?: unknown;", holder)
        self.assertIn("y?: unknown;", holder)
        self.assertIn("z?: unknown;", holder)

    def test_formats_emit_jsdoc_notes(self):
        content, _, _ = render_one(
            {
                "Event": {
                    "type": "object",
                    "required": ["at", "n", "blob", "id", "day"],
                    "properties": {
                        "at": {"type": "string", "format": "date-time"},
                        "n": {"type": "integer", "format": "int64"},
                        "blob": {"type": "string", "format": "binary"},
                        "id": {"type": "string", "format": "uuid"},
                        "day": {"type": "string", "format": "date"},
                    },
                }
            }
        )
        block = decl_of(content, "Event")
        self.assertIn("ISO 8601 date-time string.", block)
        self.assertIn("64-bit integer; may exceed JavaScript's safe-integer range.", block)
        self.assertIn("Binary payload:", block)
        self.assertIn("UUID string.", block)
        self.assertIn("YYYY-MM-DD", block)
        self.assertIn("at: string;", block)
        self.assertIn("n: number;", block)
        self.assertIn("blob: Blob;", block)
        self.assertIn("id: string;", block)

    def test_description_multiline_and_jsdoc_terminator_escape(self):
        content, _, _ = render_one(
            {
                "Thing": {
                    "type": "object",
                    "description": "First line\nSecond line */ broken",
                    "properties": {"a": {"type": "string", "description": "close */ here"}},
                }
            }
        )
        self.assertIn("First line", content)
        self.assertIn("Second line * / broken", content)
        self.assertIn("close * / here", content)
        self.assertNotIn("Second line */", content)

    def test_reserved_type_names_and_sanitization(self):
        content, contract, _ = render_one(
            {
                "default": {
                    "type": "object",
                    "properties": {"ref": {"$ref": "#/components/schemas/default"}},
                },
                "Foo-Bar": {"type": "string"},
                "string": {"type": "integer"},
                "123abc": {"type": "boolean"},
            }
        )
        self.assertEqual(
            contract.type_names,
            {"123abc": "_123abc", "Foo-Bar": "Foo_Bar", "default": "default_", "string": "string_"},
        )
        self.assertIn("export interface default_ {", content)
        self.assertIn("ref?: default_;", content)
        self.assertIn("export type Foo_Bar = string;", content)
        self.assertIn("export type string_ = number;", content)
        self.assertIn("export type _123abc = boolean;", content)
        self.assertIn('"Foo-Bar": Foo_Bar;', content)
        self.assertIn('"default": default_;', content)
        self.assertIn('"string": string_;', content)

    def test_type_name_collision_is_disambiguated_deterministically(self):
        names = GEN.build_type_names(["A-B", "A_B", "A_B_2"])
        self.assertEqual(names, {"A-B": "A_B", "A_B": "A_B_2", "A_B_2": "A_B_2_2"})
        # Reversed input order produces the same mapping (sorted deterministically).
        self.assertEqual(GEN.build_type_names(["A_B_2", "A_B", "A-B"]), names)


class DuplicatePolicyTests(unittest.TestCase):
    def test_annotation_only_duplicate_dedupes(self):
        a = slice_of(
            "a.json",
            {
                "Thing": {
                    "type": "object",
                    "description": "first description",
                    "properties": {
                        "id": {"type": "string"},
                        "note": {"type": "string", "nullable": True},
                        "tags": {"type": ["array", "null"], "items": {"type": "string"}, "x-dokk-note": "a"},
                    },
                }
            },
        )
        b = slice_of(
            "b.json",
            {
                "Thing": {
                    "type": "object",
                    "description": "second description",
                    "properties": {
                        "id": {"type": "string"},
                        "note": {"type": ["string", "null"]},
                        "tags": {"type": ["array", "null"], "items": {"type": "string"}, "x-dokk-note": "b"},
                    },
                }
            },
        )
        content, contract, warnings = render_many([b, a])
        self.assertEqual(warnings, [])
        self.assertNotIn("MERGED from", content)
        self.assertEqual(content.count("export interface Thing {"), 1)
        self.assertIn("first description", content)  # first slice alphabetically wins for identical shapes
        self.assertNotIn("second description", content)
        self.assertEqual(contract.sources["Thing"], ["a.json", "b.json"])
        self.assertEqual(contract.merged, {})

    def test_identical_duplicate_dedupes(self):
        schema = {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}}
        content, contract, warnings = render_many(
            [slice_of("z.json", {"Shared": schema}), slice_of("a.json", {"Shared": schema})]
        )
        self.assertEqual(warnings, [])
        self.assertEqual(content.count("export interface Shared {"), 1)
        self.assertEqual(contract.sources["Shared"], ["a.json", "z.json"])

    def test_compatible_divergence_merges_with_warning_and_marker(self):
        a = slice_of(
            "a.json",
            {
                "Thing": {
                    "type": "object",
                    "description": "from a",
                    "required": ["id", "name", "mode"],
                    "properties": {
                        "id": {"type": "string", "format": "uuid"},
                        "name": {"type": "string"},
                        "mode": {"type": "string"},
                        "onlyA": {"type": "string"},
                        "groups": {"type": ["array", "null"], "items": {}},
                    },
                }
            },
        )
        b = slice_of(
            "b.json",
            {
                "Thing": {
                    "type": "object",
                    "description": "from b",
                    "required": ["id", "name", "extra", "groups", "mode"],
                    "properties": {
                        "id": {"type": "string"},
                        "name": {"type": "string"},
                        "mode": {"type": ["integer", "string"]},
                        "extra": {"type": "boolean"},
                        "onlyB": {"type": "number"},
                        "groups": {"type": "array", "items": {"type": "object"}},
                    },
                }
            },
        )
        content, contract, warnings = render_many([b, a])
        self.assertIn("// MERGED from a.json + b.json (divergent; see docs/api/codegen.md)", content)
        self.assertEqual(len(warnings), 1)
        self.assertIn("Thing", warnings[0])
        self.assertIn("a.json", warnings[0])
        self.assertIn("b.json", warnings[0])
        self.assertEqual(contract.merged["Thing"], ["a.json", "b.json"])
        block = decl_of(content, "Thing")
        self.assertIn("export interface Thing {", block)
        self.assertIn("from b", content)  # later slice wins shared annotations
        self.assertIn("UUID string.", block)  # format filled in from the earlier slice
        # Required intersection: extra/groups are required in b only -> optional.
        props = [
            line.strip()
            for line in block.splitlines()
            if line.startswith("    ") and ":" in line and not line.strip().startswith("*")
        ]
        required = [p for p in props if "?" not in p.split(":")[0]]
        self.assertEqual([p.split(":")[0] for p in required], ["id", "mode", "name"])
        self.assertIn("extra?: boolean;", block)
        self.assertIn("onlyA?: string;", block)
        self.assertIn("onlyB?: number;", block)
        self.assertIn("groups?: Array<Record<string, unknown>> | null;", block)
        self.assertRegex(block, r"mode: number \| string;")

    def test_enum_and_plain_same_type_widens(self):
        a = slice_of("a.json", {"Mode": {"type": "string", "enum": ["x", "y"]}})
        b = slice_of("b.json", {"Mode": {"type": "string"}})
        content, _, warnings = render_many([a, b])
        self.assertEqual(len(warnings), 1)
        self.assertIn("export type Mode = string;", content)

    def test_strict_conflicts_fail_with_both_slice_names(self):
        a = slice_of(
            "a.json",
            {"Thing": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}}},
        )
        b = slice_of(
            "b.json",
            {
                "Thing": {
                    "type": "object",
                    "required": ["id", "extra"],
                    "properties": {"id": {"type": "string"}, "extra": {"type": "number"}},
                }
            },
        )
        with self.assertRaises(GEN.SchemaConflict) as ctx:
            render_many([a, b], strict=True)
        message = str(ctx.exception)
        self.assertIn("Thing", message)
        self.assertIn("a.json", message)
        self.assertIn("b.json", message)
        self.assertEqual(ctx.exception.slices, ["a.json", "b.json"])
        # Default merge mode accepts the same pair.
        content, _, warnings = render_many([a, b])
        self.assertIn("// MERGED from a.json + b.json", content)
        self.assertEqual(len(warnings), 1)

    def test_incompatible_object_vs_scalar_fails_in_merge_mode(self):
        a = slice_of(
            "a.json",
            {"Thing": {"type": "object", "properties": {"id": {"type": "string"}}}},
        )
        b = slice_of("b.json", {"Thing": {"type": "string"}})
        with self.assertRaises(GEN.SchemaConflict) as ctx:
            render_many([a, b])
        message = str(ctx.exception)
        self.assertIn("a.json", message)
        self.assertIn("b.json", message)
        self.assertIn("cannot merge", message)

    def test_enum_conflict_fails_in_merge_mode(self):
        a = slice_of("a.json", {"Mode": {"type": "string", "enum": ["x", "y"]}})
        b = slice_of("b.json", {"Mode": {"type": "string", "enum": ["x", "z"]}})
        with self.assertRaises(GEN.SchemaConflict) as ctx:
            render_many([a, b])
        self.assertIn("enum values differ", str(ctx.exception))
        self.assertIn("a.json", str(ctx.exception))
        self.assertIn("b.json", str(ctx.exception))

    def test_incompatible_array_items_fail_in_merge_mode(self):
        a = slice_of("a.json", {"List": {"type": "array", "items": {"type": "string"}}})
        b = slice_of("b.json", {"List": {"type": "array", "items": {"type": "integer"}}})
        with self.assertRaises(GEN.SchemaConflict) as ctx:
            render_many([a, b])
        self.assertIn("cannot merge", str(ctx.exception))
        self.assertIn("a.json", str(ctx.exception))

    def test_null_only_and_typed_merge_to_nullable(self):
        a = slice_of("a.json", {"Maybe": {"type": "string"}})
        b = slice_of("b.json", {"Maybe": {"type": "null"}})
        content, _, _ = render_many([a, b])
        self.assertIn("export type Maybe = string | null;", content)


class OperationTests(unittest.TestCase):
    def test_paths_operations_request_response_and_non_http_keys(self):
        paths = {
            "/api/v1/things": {
                "description": "path-level annotation is ignored",
                "x-dokk-note": "ignored",
                "get": {
                    "operationId": "listThings",
                    "summary": "List things",
                    "responses": {
                        "200": {
                            "content": {
                                "application/json": {"schema": {"type": "array", "items": {"$ref": "#/components/schemas/Thing"}}}
                            }
                        },
                        "401": {"content": {"application/json": {"schema": {"type": "object"}}}},
                    },
                },
                "post": {
                    "operationId": "createThing",
                    "requestBody": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Thing"}}}},
                    "responses": {
                        "201": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Thing"}}}},
                        "400": {"description": "bad"},
                    },
                },
            },
            "/api/v1/things/{id}": {
                "delete": {
                    "operationId": "deleteThing",
                    "responses": {"202": {"description": "accepted, no body"}},
                }
            },
            "/api/v1/stream": {
                "get": {
                    "operationId": "streamThings",
                    "responses": {
                        "200": {
                            "content": {
                                "application/json": {"schema": {"type": "string"}},
                                "text/event-stream": {"schema": {"type": "string"}},
                            }
                        }
                    },
                }
            },
            "/api/v1/binary": {
                "get": {
                    "operationId": "getBinary",
                    "responses": {
                        "200": {
                            "content": {"application/octet-stream": {"schema": {"type": "string", "format": "binary"}}}
                        }
                    },
                }
            },
            "/api/v1/upload": {
                "post": {
                    "operationId": "upload",
                    "requestBody": {
                        "content": {
                            "multipart/form-data": {
                                "schema": {
                                    "type": "object",
                                    "required": ["file"],
                                    "properties": {"file": {"type": "string", "format": "binary"}},
                                }
                            }
                        }
                    },
                    "responses": {"200": {"description": "ok"}},
                }
            },
            "/api/v1/no-id": {"get": {"responses": {"200": {"content": {"application/json": {"schema": {"type": "boolean"}}}}}}},
            "/api/v1/no-responses": {"get": {"operationId": "noResponses"}},
            "/ws/socket.io": {
                "events": {"chat": {"payload": {"type": "object"}}},
                "connect": {"payload": {"type": "object"}},
                "events:chat": {"payload": {"type": "object"}},
            },
        }
        content, contract, _ = render_one({"Thing": {"type": "object", "properties": {"id": {"type": "string"}}}}, paths=paths)
        self.assertEqual(len(contract.operations), 8)
        self.assertIn('"GET /api/v1/things": {', content)
        self.assertIn("operationId: \"listThings\";", content)
        self.assertIn("responseStatus: 200;", content)
        self.assertIn("response: Array<Thing>;", content)
        self.assertIn('"POST /api/v1/things": {', content)
        self.assertIn("request: Thing;", content)
        self.assertIn("responseStatus: 201;", content)
        delete_block = content[content.index('"DELETE /api/v1/things/{id}"'):]
        delete_block = delete_block[: delete_block.index("\n    };")]
        self.assertIn("responseStatus: 202;", delete_block)
        self.assertNotIn("response:", delete_block)
        self.assertIn("response: string;", content[content.index('"GET /api/v1/stream"'):][:500])
        self.assertIn("response: Blob;", content)
        upload_block = content[content.index('"POST /api/v1/upload"'):]
        upload_block = upload_block[: upload_block.index("\n    };")]
        self.assertIn("file: Blob;", upload_block)
        self.assertIn("responseStatus: 200;", upload_block)
        self.assertNotIn("response:", upload_block)
        self.assertIn('operationId: "get_api_v1_no_id";', content)
        self.assertIn("response: boolean;", content)
        no_resp_block = content[content.index('"GET /api/v1/no-responses"'):]
        no_resp_block = no_resp_block[: no_resp_block.index("\n    };")]
        self.assertNotIn("responseStatus", no_resp_block)
        self.assertNotIn("response:", no_resp_block)
        self.assertNotIn("/ws/socket.io", content)
        self.assertIn('export type HttpMethod = "GET" | "POST" | "DELETE";', content)
        self.assertNotIn('"DELETE /api/v1/things/{id}"', content[: content.index("export interface ApiPaths {")])
        # Operations are sorted by path then method.
        keys = [f"{op.method} {op.path}" for op in contract.operations]
        self.assertEqual(keys, sorted(keys, key=lambda k: (k.split(" ", 1)[1], GEN.METHOD_ORDER[k.split(" ", 1)[0]], k)))

    def test_duplicate_operation_across_slices_fails(self):
        op = {"operationId": "getX", "responses": {"200": {"content": {"application/json": {"schema": {"type": "string"}}}}}}
        a = slice_of("a.json", {}, {"/x": {"get": op}})
        b = slice_of("b.json", {}, {"/x": {"get": dict(op)}})
        with self.assertRaises(GEN.GeneratorError) as ctx:
            render_many([a, b])
        message = str(ctx.exception)
        self.assertIn("duplicate operation GET /x", message)
        self.assertIn("a.json", message)
        self.assertIn("b.json", message)

    def test_no_operations_renders_empty_table(self):
        content, contract, _ = render_one({"Thing": {"type": "string"}})
        self.assertEqual(contract.operations, [])
        self.assertIn("export type HttpMethod = never;", content)
        self.assertIn("export type ApiOperationId = never;", content)
        self.assertIn("export interface ApiPaths {\n}", content)


class DeterminismAndValidationTests(unittest.TestCase):
    def test_deterministic_regardless_of_input_order(self):
        a = slice_of(
            "a.json",
            {
                "Zeta": {"type": "object", "properties": {"b": {"type": "string"}, "a": {"type": "number"}}},
                "Alpha": {"type": "string"},
            },
            {"/z": {"get": {"operationId": "getZ", "responses": {"200": {"content": {"application/json": {"schema": {"$ref": "#/components/schemas/Alpha"}}}}}}}},
        )
        b = slice_of("b.json", {"Beta": {"type": "array", "items": {"type": "boolean"}}})
        first, _, _ = render_many([a, b])
        second, _, _ = render_many([b, a])
        third, _, _ = render_many([a, b])
        self.assertEqual(first, second)
        self.assertEqual(first, third)
        self.assertLess(first.index("Alpha"), first.index("Beta"))
        self.assertLess(first.index("Beta"), first.index("Zeta"))
        self.assertTrue(first.endswith("\n") and not first.endswith("\n\n"))
        self.assertEqual(first.count("export interface ContractSchemas {"), 1)

    def test_invalid_json_and_bad_shapes_raise_clear_errors(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "bad.json").write_text("{not json", encoding="utf-8")
            with self.assertRaises(GEN.GeneratorError) as ctx:
                GEN.load_slices(root)
            self.assertIn("bad.json", str(ctx.exception))
            self.assertIn("not valid JSON", str(ctx.exception))
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "list.json").write_text("[]", encoding="utf-8")
            with self.assertRaises(GEN.GeneratorError) as ctx:
                GEN.load_slices(root)
            self.assertIn("must be a JSON object", str(ctx.exception))
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / "x.json").write_text(json.dumps({"components": {"schemas": []}, "paths": {}}), encoding="utf-8")
            with self.assertRaises(GEN.GeneratorError) as ctx:
                GEN.generate(root)
            self.assertIn("components.schemas must be a JSON object", str(ctx.exception))
        with self.assertRaises(GEN.GeneratorError) as ctx:
            GEN.generate(Path("/definitely/not/a/domains/dir"))
        self.assertIn("domains directory not found", str(ctx.exception))

    def test_slice_without_schemas_or_paths_is_tolerated(self):
        sl = GEN.Slice(path=Path("/tmp/empty.json"), name="empty.json", data={"openapi": "3.1.0", "info": {}})
        content, contract, warnings = render_many([sl])
        self.assertEqual(contract.schema_definition_count, 0)
        self.assertEqual(contract.operations, [])
        self.assertEqual(warnings, [])
        self.assertIn("export interface ContractSchemas {\n}", content)


class CheckModeCliTests(unittest.TestCase):
    def run_cli(self, *args: str, cwd: Path | None = None) -> subprocess.CompletedProcess:
        return subprocess.run(
            [sys.executable, str(GEN_PATH), *args],
            cwd=str(cwd or REPO_ROOT),
            capture_output=True,
            text=True,
        )

    def test_write_check_clean_drift_and_stdout(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            domains = root / "domains"
            domains.mkdir()
            (domains / "a.json").write_text(
                json.dumps(
                    {
                        "openapi": "3.1.0",
                        "info": {"title": "a", "version": "0"},
                        "paths": {},
                        "components": {"schemas": {"Thing": {"type": "object", "properties": {"id": {"type": "string"}}}}},
                    }
                ),
                encoding="utf-8",
            )
            out = root / "contract.ts"
            write = self.run_cli("--domains-dir", str(domains), "--out", str(out), "--quiet")
            self.assertEqual(write.returncode, 0, write.stderr)
            self.assertIn("gen-contract-types: wrote", write.stdout)
            self.assertTrue(out.is_file())
            content = out.read_text(encoding="utf-8")

            clean = self.run_cli("--domains-dir", str(domains), "--out", str(out), "--check", "--quiet")
            self.assertEqual(clean.returncode, 0, clean.stderr)
            self.assertIn("output is up to date", clean.stdout)

            stdout = self.run_cli("--domains-dir", str(domains), "--stdout", "--quiet")
            self.assertEqual(stdout.returncode, 0, stdout.stderr)
            self.assertEqual(stdout.stdout, content)

            # Drift: hand-edited output file.
            out.write_text(content + "// hand edit\n", encoding="utf-8")
            drift = self.run_cli("--domains-dir", str(domains), "--out", str(out), "--check", "--quiet")
            self.assertEqual(drift.returncode, 1)
            self.assertIn("generated output is stale", drift.stderr)
            self.assertIn("+0/-1 lines", drift.stderr)
            self.assertIn("hand edit", drift.stderr)
            self.assertIn("run `python3 scripts/gen-contract-types.py`", drift.stderr)

            # Drift: slice changed, output not regenerated.
            (domains / "b.json").write_text(
                json.dumps(
                    {
                        "openapi": "3.1.0",
                        "info": {"title": "b", "version": "0"},
                        "paths": {},
                        "components": {"schemas": {"Other": {"type": "number"}}},
                    }
                ),
                encoding="utf-8",
            )
            drift2 = self.run_cli("--domains-dir", str(domains), "--out", str(out), "--check", "--quiet")
            self.assertEqual(drift2.returncode, 1)
            self.assertIn("generated output is stale", drift2.stderr)
            self.assertIn("export type Other = number;", drift2.stderr)

            # Missing output file is drift too.
            out.unlink()
            missing = self.run_cli("--domains-dir", str(domains), "--out", str(out), "--check", "--quiet")
            self.assertEqual(missing.returncode, 1)
            self.assertIn("missing on disk", missing.stderr)

    def test_strict_conflicts_cli_exits_one_with_slice_names(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            domains = root / "domains"
            domains.mkdir()
            (domains / "a.json").write_text(
                json.dumps(
                    {
                        "components": {"schemas": {"Thing": {"type": "object", "properties": {"id": {"type": "string"}}}}},
                        "paths": {},
                    }
                ),
                encoding="utf-8",
            )
            (domains / "b.json").write_text(
                json.dumps(
                    {
                        "components": {"schemas": {"Thing": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}, "extra": {"type": "number"}}}}},
                        "paths": {},
                    }
                ),
                encoding="utf-8",
            )
            out = root / "contract.ts"
            strict = self.run_cli("--domains-dir", str(domains), "--out", str(out), "--strict-conflicts")
            self.assertEqual(strict.returncode, 1)
            self.assertIn("gen-contract-types: error:", strict.stderr)
            self.assertIn("Thing", strict.stderr)
            self.assertIn("a.json", strict.stderr)
            self.assertIn("b.json", strict.stderr)
            self.assertFalse(out.exists())
            merged = self.run_cli("--domains-dir", str(domains), "--out", str(out))
            self.assertEqual(merged.returncode, 0, merged.stderr)
            self.assertIn("warning:", merged.stderr)
            self.assertIn("Thing", merged.stderr)
            self.assertIn("MERGED from a.json + b.json", out.read_text(encoding="utf-8"))


class RepositoryContractTests(unittest.TestCase):
    def test_repository_slices_generate_clean_module(self):
        slices = GEN.load_slices()
        self.assertGreaterEqual(len(slices), 20)
        content, contract, warnings = GEN.generate_from_slices(slices)
        self.assertEqual(contract.slice_count, len(slices))
        self.assertTrue(content.startswith("/**\n * AUTO-GENERATED by scripts/gen-contract-types.py — do not edit"))
        self.assertIn("export interface ContractSchemas {", content)
        self.assertIn("export interface ApiPaths {", content)
        self.assertIn("export type GeneratedApiPaths = ApiPaths;", content)
        self.assertIn("export type ContractSchemaName = keyof ContractSchemas;", content)
        self.assertIn("export type ApiPathKey = keyof ApiPaths;", content)
        self.assertIn("export type HttpMethod = ", content)
        self.assertIn("export type ApiOperationId =", content)
        self.assertTrue(content.endswith(";\n"))
        self.assertGreater(len(contract.schemas), 100)
        self.assertGreater(len(contract.operations), 100)
        # Deterministic on repeated runs and on reversed input order.
        again, _, _ = GEN.generate_from_slices(slices)
        reversed_content, _, _ = GEN.generate_from_slices(list(reversed(slices)))
        self.assertEqual(content, again)
        self.assertEqual(content, reversed_content)
        # Warnings, if any, must name at least two slices and a schema.
        for warning in warnings:
            self.assertIn("schema", warning)
            self.assertIn(".json", warning)
        # The generated module must include every schema definition's name once as a declaration.
        for name in contract.schemas:
            ts_name = contract.type_names[name]
            self.assertRegex(content, rf"export (interface|type) {re_escape(ts_name)}[ ={{]")


def re_escape(text: str) -> str:
    return re.escape(text)


if __name__ == "__main__":
    unittest.main(verbosity=2)
