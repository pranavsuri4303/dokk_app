/**
 * Document renderers: Markdown (marked + DOMPurify) and a light CSV/TSV table
 * parser. `marked` and `dompurify` are dynamically imported so the browser-only
 * sanitizer never loads during SSR/prerender.
 */

export async function renderMarkdown(text: string): Promise<string> {
    const [{ marked }, { default: DOMPurify }] = await Promise.all([
        import("marked"),
        import("dompurify"),
    ]);
    const parsed = marked.parse(text);
    const html = typeof parsed === "string" ? parsed : await parsed;
    return DOMPurify.sanitize(html);
}

/** Split a delimited line, honoring double-quoted CSV fields. */
function splitDelimited(line: string, delimiter: string): string[] {
    const fields: string[] = [];
    let current = "";
    let inQuotes = false;
    for (let i = 0; i < line.length; i += 1) {
        const ch = line[i];
        if (inQuotes) {
            if (ch === '"') {
                if (line[i + 1] === '"') {
                    current += '"';
                    i += 1;
                } else {
                    inQuotes = false;
                }
            } else {
                current += ch;
            }
        } else if (ch === '"') {
            inQuotes = true;
        } else if (ch === delimiter) {
            fields.push(current);
            current = "";
        } else {
            current += ch;
        }
    }
    fields.push(current);
    return fields;
}

export function parseTable(text: string, delimiter: string): string[][] {
    if (!text) return [];
    return text.split("\n").map((line) => splitDelimited(line, delimiter));
}
