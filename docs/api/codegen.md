# Contract → TypeScript codegen

`docs/api/domains/*.json` is the source of truth for the wire contract (the
Open WebUI v0.14.3 shapes are the compatibility floor). The generated TypeScript
module gives the Svelte web client typed access to that contract without a
second hand-maintained copy.

## What is generated

| Path | Owner | Notes |
| --- | --- | --- |
| [`web/src/lib/api/generated/contract.ts`](../../web/src/lib/api/generated/contract.ts) | `scripts/gen-contract-types.py` | AUTO-GENERATED; never hand-edit. |
| [`scripts/gen-contract-types.py`](../../scripts/gen-contract-types.py) | codegen lane | stdlib-only, deterministic generator; `--check` drift mode. |
| [`scripts/test_gen_contract_types.py`](../../scripts/test_gen_contract_types.py) | codegen lane | stdlib `unittest` self-tests for the generator. |
| [`web/src/lib/api/generated/contract.check.ts`](../../web/src/lib/api/generated/contract.check.ts) | hand-written | type-level assertions compiled by `svelte-check`; no runtime code. |

The generated module contains:

- one exported TS type/interface per unique `components.schemas` name
  (`export interface AuthResponse { ... }`, `export type SessionEvent = ...`);
- `ContractSchemas`, a map from raw contract schema name to generated type, and
  `ContractSchemaName = keyof ContractSchemas`;
- `HttpMethod` (methods present in slices) and `ApiOperationId` (all
  `operationId`s);
- `ApiPaths`, an operation table keyed by `"METHOD /path"`. Each entry carries
  `method`, `path`, `operationId`, `slice`, the selected `responseStatus`,
  `request` and `response` when the slice has a derivable schema (omitted
  otherwise), plus a JSDoc summary when the slice provides one;
- `ApiPathKey = keyof ApiPaths`, and `GeneratedApiPaths` as an alias of
  `ApiPaths`.

The module header records the current counts. At codegen-lane time the tree had
25 slices, 198 schema definitions (192 unique names) and 268 HTTP operations.

Generated types are **wire shapes**. App-normalized types stay in the
hand-written [`web/src/lib/api/types.ts`](../../web/src/lib/api/types.ts); this
lane does not rewrite them. `contract.check.ts` asserts that the generated
`AuthResponse` and `UserProfile` remain assignable to those hand-written
boundary types, so drift is caught by `svelte-check`.

## Commands

```sh
# Regenerate (from repo root)
python3 scripts/gen-contract-types.py

# Drift check: exit 1 with a concise diff summary when the file is stale
python3 scripts/gen-contract-types.py --check

# From web/ (same generator, wrapped in npm scripts)
cd web && npm run types:contract
cd web && npm run types:contract:check

# Generator self-tests (32 tests: refs, enums, arrays, nullable, merges, drift, ...)
python3 -m unittest scripts/test_gen_contract_types.py
python3 scripts/gen-contract-types.py --self-test
```

Other flags: `--out PATH` writes/checks a different output path, `--stdout`
prints the module without writing, `--strict-conflicts` fails on any divergent
same-name duplicate (see below), `--domains-dir DIR` is a test hook, `--quiet`
suppresses merge warnings.

## Duplicate schemas

Slices are mined per domain, so a component schema may be defined in more than
one slice. Before comparing, the generator canonicalizes shapes:

- annotations and validation keywords are ignored (`description`, `title`,
  `default`, `format`, `x-*`, `minimum`, ...);
- `type: ["T", "null"]` and `nullable: true` are the same shape;
- `required`, `enum` sets and union/intersection member order are order-insensitive;
- null-only `oneOf`/`anyOf` members fold into nullability.

Policy, in order:

1. **Identical canonical shape** → one declaration, annotations from the first
   slice alphabetically (deterministic; usually the richer definition). No
   warning, no marker.
2. **Divergent but compatible shape** (default `merge`) → one merged declaration
   with a loud stderr warning naming both slices and a marker in the module:

   ```ts
   // MERGED from groups.json + users.json (divergent; see docs/api/codegen.md)
   ```

   Merge rules: object properties are unioned, `required` is the **intersection**
   (a property is required only when every slice requires it), non-null type
   kinds are unioned, array items are merged recursively, an `enum` plus a plain
   schema of the same kind widens to the plain type, and `allOf` refs are
   unioned. Shared annotations (description, format, ...) prefer the later
   slice; earlier annotations fill gaps.
3. **Incompatible** → fail loudly, naming the schema and every slice involved:
   object vs non-object, array vs scalar, disjoint scalar types, different enum
   value sets, incompatible array items, or a duplicate `METHOD /path` across
   slices. These fail even in default merge mode.
4. **`--strict-conflicts`** → any divergent same-name duplicate fails instead of
   merging. **Enabled in the gate** (`make contract-types-check` and
   `web`'s `types:contract:check`) once the last divergence (`UserInfoResponse`)
   was reconciled on 2026-12-30.

### Known divergences and dedupes (current tree)

| Schema | Slices | Status |
| --- | --- | --- |
| `UserInfoResponse` | `groups.json`, `users.json` | Reconciled 2026-12-30 — `groups.json` now mirrors the users-owned canonical definition → deduped; strict gate green. |
| `UserStatus` | `groups.json`, `users.json` | Annotation-only difference → deduped. |
| `FileModelResponse` | `files.json`, `knowledge.json` | Nullable encoding + annotations differ; canonical shapes equal → deduped. |
| `FileMetadataResponse` | `files.json`, `knowledge.json` | Nullable encoding + annotations differ; canonical shapes equal → deduped. |
| `User`, `AccessGrant` | `knowledge.json`, `models.json` | Byte-identical → deduped. |

`UserInfoResponse` history: `groups.json` previously declared a reduced shape
(optional nullable untyped `groups`, `required: [id, name, email, role]`) while
`users.json` owns the full body (`allOf` inline object with required `groups`
array-of-objects and `is_active`). On 2026-12-30 `groups.json` was reconciled to
the users-owned canonical definition (its own description already said the users
domain owns the schema), so the duplicate is now identical and dedupes under
`--strict-conflicts`. Keep the two slices in lockstep; the strict gate fails
loudly if they diverge again. Do not hand-edit slices as part of codegen work.

## Representation choices and known limits

- **Type-only.** The module has no runtime code, no validators, no query/path
  parameter types, and no error-response types. For a successful response the
  generator picks `200` when present, else the lowest `2xx`; content prefers
  `application/json`, else the first content key (sorted) that has a schema.
  `2xx` responses with no body still record `responseStatus` but omit
  `response`; `GET /api/models` currently has no `responses` at all, so it
  carries neither. Non-HTTP path-item keys (for example the socket.io
  `connect`/`events` entries under `/ws/socket.io`) are not operations and are
  ignored.
- **Combinators.** `allOf` → TS intersection (`A & { ... }`), `oneOf`/`anyOf` →
  TS union. `discriminator` is not enforced beyond each variant's own literal
  `type`/enum fields. `nullable` → `T | null`.
- **Formats.** `date-time`, `date`, `uuid`, `uri`/`url` → `string` with a JSDoc
  note; `int64` → `number` with a JSDoc precision warning; `binary` → `Blob`
  with a JSDoc note (`File` is assignable, covering multipart uploads and binary
  responses). Other formats are `string` with a neutral note.
- **Objects.** Required properties are emitted first, then optional ones, each
  sorted alphabetically. `additionalProperties: false` → closed object (no index
  signature); `additionalProperties: true` → `[key: string]: unknown` (or
  `Record<string, unknown>` with no properties); typed `additionalProperties` /
  `patternProperties` → `Record<string, V>`, or `{ ... } & Record<string, V>`
  when named properties coexist; a closed empty object → `Record<string, never>`.
- **Unknown/unsupported.** `{}` / `true` / `false` boolean schemas and `not` →
  `unknown`; an unresolved or non-component `$ref` renders as `unknown`, adds a
  JSDoc note and a stderr warning. Nested JSON pointers inside a `$ref` are not
  resolved. `x-dokk-note` / `x-needs-human` are not emitted; only `description`,
  format notes and unresolved-ref notes appear in JSDoc.
- **Names.** Type names are sanitized (`Foo-Bar` → `Foo_Bar`, `string` →
  `string_`, leading digits get `_`, collisions get `_2`, `_3`, ...); property
  keys that are not plain identifiers or are reserved words are quoted. Refs are
  remapped through the same map.
- **Merged duplicates are widened.** Required intersection and type union make a
  merged type less strict than either input; treat it as a compatibility view,
  not as the authoritative shape of the owning domain.
- **Deferred.** Rust (`crates/dokk-domain` / client) and Apple/Swift type
  generation are out of scope for this lane; only the TS client types are
  generated. `docs/api/openapi-subset.json` remains owned by
  `scripts/gen-contract.py` and is not touched here.

## Formatting and lint

The generated module is formatted by the generator (4-space indent, double
quotes, LF, single trailing newline, no trailing whitespace). Because prettier
would otherwise reflow generated unions and comments,
[`web/.prettierignore`](../../web/.prettierignore) excludes
`src/lib/api/generated/contract.ts`; `contract.check.ts` is hand-written and
prettier-checked. `cd web && npm run lint` therefore passes without reformatting
generated output.

## Gate hook (integrator)

Add to `Makefile` (the generator and its tests are new scripts; `scripts/**` is
on the R2 frozen list, so the integrator runs frozen-files with `--integrator`):

```make
.PHONY: ... contract-types contract-types-check

contract-types: ## Regenerate TypeScript client types from contract slices
	$(PYTHON) scripts/gen-contract-types.py

contract-types-check: ## Fail if generated TS contract types drifted from the slices
	$(PYTHON) scripts/gen-contract-types.py --check
	$(PYTHON) -m unittest scripts/test_gen_contract_types.py
```

Then add `contract-types-check` to `CHECK_LINUX_GATES` in `Makefile`:

```make
CHECK_LINUX_GATES = fmt-check lint test tokens-check version-check icons-check contract-check contract-types-check secret-check ...
```

That makes `make check`, `make check-linux`, and both CI paths
(`.github/workflows/ci.yml` and `scripts/ci-linux.sh`, which call
`make check-linux`) enforce drift plus generator self-tests. No new line is
needed in `scripts/ci-linux.sh`. The hook is
`$(PYTHON) scripts/gen-contract-types.py --check --strict-conflicts` (and
`--strict-conflicts` is in `types:contract:check` in `web/package.json`) since
the `UserInfoResponse` reconciliation.

## Adding or changing a contract slice

1. Edit the slice under `docs/api/domains/`.
2. Run `python3 scripts/gen-contract-types.py`; review the generated diff (and
   any merge warning on stderr).
3. Run `python3 scripts/gen-contract-types.py --check` and the generator
   self-tests.
4. Run `cd web && npm run check && npm run lint && npm run build`.
5. Commit the slice and `web/src/lib/api/generated/contract.ts` together.
