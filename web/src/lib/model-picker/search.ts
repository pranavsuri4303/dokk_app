export type ModelPickerSearchableModel = {
    driverKind: string;
    providerDisplayName: string;
    name: string;
    slug?: string;
    shortName?: string;
    subProvider?: string;
    isFavorite?: boolean;
};

const FAVORITE_SCORE_BOOST = 24;
const EXACT_NAME_SCORE = -1000;
const BOUNDARY_MARKERS = [" ", "-", "_", "/"] as const;

export function foldSearchText(value: string): string {
    return value
        .normalize("NFKD")
        .replace(/\p{M}/gu, "")
        .toLowerCase()
        .replace(/ς/g, "σ")
        .replace(/[\u2018\u2019]/g, "'")
        .replace(/\s+/g, " ")
        .trim();
}

const collapseSearchWhitespace = (value: string) => value.replace(/\s+/gu, " ");

function normalizeOptionalField(value?: string): string {
    return value ? foldSearchText(value) : "";
}

function buildModelPickerSearchText(model: ModelPickerSearchableModel): string {
    return foldSearchText(
        [
            model.name,
            model.shortName,
            model.subProvider,
            model.driverKind,
            model.providerDisplayName,
        ]
            .filter(
                (value): value is string =>
                    typeof value === "string" && value.length > 0,
            )
            .join(" "),
    );
}

function getModelPickerSearchFields(
    model: ModelPickerSearchableModel,
    name: string,
    shortName: string,
    slug: string,
): string[] {
    return [
        name,
        shortName,
        normalizeOptionalField(model.subProvider),
        normalizeOptionalField(model.driverKind),
        normalizeOptionalField(model.providerDisplayName),
        buildModelPickerSearchText(model),
        slug,
    ];
}

function scoreSubsequenceMatch(value: string, query: string): number | null {
    if (!query) return 0;

    let queryIndex = 0;
    let searchFrom = 0;
    let firstMatchIndex = -1;
    let previousMatchIndex = -1;
    let gapPenalty = 0;

    while (queryIndex < query.length) {
        if (value.length - searchFrom < query.length - queryIndex) return null;
        const valueIndex = value.indexOf(query[queryIndex]!, searchFrom);
        if (valueIndex === -1) return null;

        if (firstMatchIndex === -1) firstMatchIndex = valueIndex;
        if (previousMatchIndex !== -1) {
            gapPenalty += valueIndex - previousMatchIndex - 1;
        }

        previousMatchIndex = valueIndex;
        searchFrom = previousMatchIndex + 1;
        queryIndex += 1;
        if (queryIndex === query.length) {
            const spanPenalty =
                previousMatchIndex - firstMatchIndex + 1 - query.length;
            return gapPenalty * 3 + spanPenalty;
        }
    }

    return null;
}

function findBoundaryMatchIndex(
    value: string,
    query: string,
    firstMatchIndex: number,
): number | null {
    for (
        let matchIndex = firstMatchIndex;
        matchIndex !== -1;
        matchIndex = value.indexOf(query, matchIndex + 1)
    ) {
        for (const marker of BOUNDARY_MARKERS) {
            const start = matchIndex - marker.length;
            if (start >= 0 && value.startsWith(marker, start))
                return matchIndex;
        }
    }
    return null;
}

function scoreNonFuzzyQueryMatch(
    field: string,
    token: string,
    fieldBase: number,
): number | null {
    if (!field || !token) return null;
    if (field === token) return fieldBase;
    if (field.startsWith(token)) return fieldBase + 2;
    const includesIndex = field.indexOf(token);
    if (includesIndex === -1) return null;
    if (findBoundaryMatchIndex(field, token, includesIndex) !== null) {
        return fieldBase + 4;
    }
    return fieldBase + 6;
}

function parseModelPickerQuery(query: string) {
    const tokens = foldSearchText(query)
        .split(/\s+/u)
        .filter((token) => token.length > 0);
    return tokens.length === 0
        ? null
        : { tokens, normalizedQuery: tokens.join(" ") };
}

function scoreParsedModelPickerSearch(
    model: ModelPickerSearchableModel,
    parsed: { tokens: string[]; normalizedQuery: string },
): number | null {
    const name = normalizeOptionalField(model.name);
    const shortName = normalizeOptionalField(model.shortName);
    const slug = normalizeOptionalField(model.slug);
    if (
        parsed.normalizedQuery === collapseSearchWhitespace(name) ||
        parsed.normalizedQuery === collapseSearchWhitespace(shortName) ||
        parsed.normalizedQuery === collapseSearchWhitespace(slug)
    ) {
        return EXACT_NAME_SCORE;
    }

    const fields = getModelPickerSearchFields(model, name, shortName, slug);
    let score = 0;

    for (const token of parsed.tokens) {
        let best = Number.POSITIVE_INFINITY;
        for (let slot = 0; slot < fields.length; slot += 1) {
            const field = fields[slot];
            if (!field) continue;
            const hit = scoreNonFuzzyQueryMatch(field, token, slot * 10);
            if (hit !== null) {
                best = hit;
                break;
            }
        }
        if (best === Number.POSITIVE_INFINITY && token.length >= 3) {
            for (
                let slot = 0;
                slot < fields.length && slot * 10 + 100 < best;
                slot += 1
            ) {
                const field = fields[slot];
                if (!field) continue;
                const fuzzy = scoreSubsequenceMatch(field, token);
                if (fuzzy !== null)
                    best = Math.min(best, slot * 10 + 100 + fuzzy);
            }
        }
        if (best === Number.POSITIVE_INFINITY) return null;
        score += best;
    }

    return model.isFavorite ? score - FAVORITE_SCORE_BOOST : score;
}

export function scoreModelPickerSearch(
    model: ModelPickerSearchableModel,
    query: string,
): number | null {
    const parsed = parseModelPickerQuery(query);
    return parsed === null ? 0 : scoreParsedModelPickerSearch(model, parsed);
}

export function rankModelPickerSearch<T>(
    items: ReadonlyArray<T>,
    query: string,
    toSearchable: (item: T) => ModelPickerSearchableModel,
): T[] {
    const parsed = parseModelPickerQuery(query);
    const ranked: Array<{
        item: T;
        score: number;
        isFavorite: boolean;
        order: number;
    }> = [];
    items.forEach((item, order) => {
        const searchable = toSearchable(item);
        const score =
            parsed === null
                ? 0
                : scoreParsedModelPickerSearch(searchable, parsed);
        if (score !== null) {
            ranked.push({
                item,
                score,
                isFavorite: searchable.isFavorite === true,
                order,
            });
        }
    });
    return ranked
        .sort(
            (a, b) =>
                a.score - b.score ||
                Number(b.isFavorite) - Number(a.isFavorite) ||
                a.order - b.order,
        )
        .map((entry) => entry.item);
}
