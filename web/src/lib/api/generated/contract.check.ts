/**
 * Type-level smoke checks for the generated contract module.
 *
 * Compiled by `svelte-check` (all TypeScript files under `src/` are included);
 * there is no runtime import and no test runner. Failures here mean the generated types no
 * longer model the operation table, or no longer cover the hand-written wire
 * boundary types in `../types.ts`; regenerate with
 * `python3 scripts/gen-contract-types.py`.
 */
import type {
    ApiOperationId,
    ApiPathKey,
    ApiPaths,
    AuthResponse as ContractAuthResponse,
    ContractSchemaName,
    ContractSchemas,
    GeneratedApiPaths,
    HttpMethod,
    UserInfoResponse,
    UserProfile as ContractUserProfile,
} from "./contract";
import type {
    AuthResponse as WireAuthResponse,
    UserProfile as WireUserProfile,
} from "../types";

/** Compile-time assertion: fails the build when `T` is not `true`. */
type Assert<T extends true> = T;

type OperationEntry = ApiPaths[keyof ApiPaths];

/** Every operation entry carries the documented fields and their admitted types. */
type MethodsAreHttp = Assert<
    OperationEntry["method"] extends HttpMethod ? true : false
>;
type OperationIdsAreKnown = Assert<
    OperationEntry["operationId"] extends ApiOperationId ? true : false
>;
type PathsAreStrings = Assert<
    OperationEntry["path"] extends string ? true : false
>;
type SlicesAreStrings = Assert<
    OperationEntry["slice"] extends string ? true : false
>;
type KeysArePathKeys = Assert<ApiPathKey extends keyof ApiPaths ? true : false>;

/** The generated table is a strict alias of `ApiPaths`. */
type AliasMatches = Assert<
    [GeneratedApiPaths] extends [ApiPaths]
        ? [ApiPaths] extends [GeneratedApiPaths]
            ? true
            : false
        : false
>;

/** The schema map resolves contract names to the generated types. */
type SchemaMapAuth = Assert<
    ContractSchemas["AuthResponse"] extends ContractAuthResponse ? true : false
>;
type SchemaMapUser = Assert<
    ContractSchemas["UserProfile"] extends ContractUserProfile ? true : false
>;
type SchemaNamesMatch = Assert<
    ContractSchemaName extends keyof ContractSchemas ? true : false
>;
type MergedUserInfoPresent = Assert<
    "UserInfoResponse" extends keyof ContractSchemas ? true : false
>;
type MergedUserInfoIsType = Assert<
    UserInfoResponse extends ContractSchemas["UserInfoResponse"] ? true : false
>;

/** A stable operation exists and is keyed by "METHOD /path". */
type HealthRoutePresent = Assert<
    "GET /health" extends keyof ApiPaths ? true : false
>;
type HealthOperationId = ApiPaths["GET /health"]["operationId"];

/** Both HTTP methods appear. */
type GetIsHttp = Assert<"GET" extends HttpMethod ? true : false>;
type PostIsHttp = Assert<"POST" extends HttpMethod ? true : false>;

/** Generated wire types remain assignable to the app hand-written boundary types. */
type AuthResponseCoversHandWritten = Assert<
    ContractAuthResponse extends WireAuthResponse ? true : false
>;
type UserProfileCoversHandWritten = Assert<
    ContractUserProfile extends WireUserProfile ? true : false
>;

/** Exported so every assertion is part of the module surface that is checked. */
export type ContractTypeChecks = [
    MethodsAreHttp,
    OperationIdsAreKnown,
    PathsAreStrings,
    SlicesAreStrings,
    KeysArePathKeys,
    AliasMatches,
    SchemaMapAuth,
    SchemaMapUser,
    SchemaNamesMatch,
    MergedUserInfoPresent,
    MergedUserInfoIsType,
    HealthRoutePresent,
    HealthOperationId,
    GetIsHttp,
    PostIsHttp,
    AuthResponseCoversHandWritten,
    UserProfileCoversHandWritten,
];
