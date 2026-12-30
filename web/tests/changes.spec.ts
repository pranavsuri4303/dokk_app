import { test, expect } from "@playwright/test";
import type { Page } from "@playwright/test";

const AUTH_RESPONSE = {
    token: "test-access-token",
    token_type: "Bearer",
    refresh_token: "test-refresh-token",
    expires_at: Math.floor(Date.now() / 1000) + 900,
    id: "u1",
    email: "user@example.com",
    name: "Test User",
    role: "user",
    profile_image_url: null,
};

const WORKSPACES = [
    {
        id: "ws1",
        title: "My Project",
        path: "/project",
        sessionIds: [],
        environment: { resources: [{ kind: "dir", path: "/project" }] },
    },
];

const CHANGES = {
    git: true,
    root: "/project",
    branch: "main",
    head: "0123456789abcdef0123456789abcdef01234567",
    files: [
        {
            path: "src/app.ts",
            status: "modified",
            staged: false,
            additions: 3,
            deletions: 1,
            binary: false,
        },
        {
            path: "docs/readme.md",
            status: "added",
            staged: true,
            additions: 10,
            deletions: 0,
            binary: false,
        },
        { path: "logo.png", status: "modified", staged: false, binary: true },
    ],
    truncated: false,
};

const DIFF = {
    path: "src/app.ts",
    diff: [
        "diff --git a/src/app.ts b/src/app.ts",
        "--- a/src/app.ts",
        "+++ b/src/app.ts",
        "@@ -1,2 +1,3 @@",
        "-old",
        "+new",
        "+extra",
    ].join("\n"),
    binary: false,
    truncated: false,
};

async function signIn(page: Page): Promise<void> {
    await page.route("**/api/v1/auths/signin", (route) =>
        route.fulfill({
            status: 200,
            contentType: "application/json",
            body: JSON.stringify(AUTH_RESPONSE),
        }),
    );
    await page.goto("/");
    await page.getByLabel("Email").fill("user@example.com");
    await page.getByLabel("Password").fill("correct-horse");
    await page.locator('form button[type="submit"]').click();
    await expect(page.getByText("Test User").first()).toBeVisible();
}

async function mockBaseApis(page: Page): Promise<void> {
    await page.route(/\/api\/v1\/chats\/?$/, (route) =>
        route.fulfill({
            status: 200,
            contentType: "application/json",
            body: "[]",
        }),
    );
    await page.route(/\/api\/v1\/models$/, (route) =>
        route.fulfill({
            status: 200,
            contentType: "application/json",
            body: '{"data":[]}',
        }),
    );
    await page.route(/\/api\/v1\/approvals\/pending/, (route) =>
        route.fulfill({
            status: 200,
            contentType: "application/json",
            body: "[]",
        }),
    );
}

function mockWorkspaces(page: Page): void {
    page.route(/\/api\/v1\/workspaces\/?$/, (route) =>
        route.fulfill({
            status: 200,
            contentType: "application/json",
            body: JSON.stringify(WORKSPACES),
        }),
    );
    page.route(/\/api\/v1\/workspaces\/[^/]+\/files\?/, (route) =>
        route.fulfill({
            status: 200,
            contentType: "application/json",
            body: JSON.stringify({
                path: "",
                entries: [],
                truncated: false,
                incomplete: false,
            }),
        }),
    );
}

function mockChanges(page: Page, changes: unknown): void {
    page.route(/\/api\/v1\/workspaces\/[^/]+\/changes(\?|$)/, (route) =>
        route.fulfill({
            status: 200,
            contentType: "application/json",
            body: JSON.stringify(changes),
        }),
    );
}

function mockDiff(page: Page, diff: unknown): void {
    page.route(/\/api\/v1\/workspaces\/[^/]+\/changes\/diff\?/, (route) =>
        route.fulfill({
            status: 200,
            contentType: "application/json",
            body: JSON.stringify(diff),
        }),
    );
}

async function openChangesTab(page: Page): Promise<void> {
    await page.getByRole("button", { name: "Toggle files panel" }).click();
    await expect(page.getByLabel("Workspace files")).toBeVisible();
    await page.getByRole("button", { name: "Changes" }).click();
}

test("changes tab lists changed files with status and counts", async ({
    page,
}) => {
    await mockBaseApis(page);
    mockWorkspaces(page);
    mockChanges(page, CHANGES);
    mockDiff(page, DIFF);
    await signIn(page);

    await openChangesTab(page);

    const row = page.locator(".dokk-changes__row", { hasText: "src/app.ts" });
    await expect(row).toBeVisible();
    await expect(row.locator(".dokk-badge")).toHaveText("modified");
    await expect(row).toContainText("+3");
    await expect(row).toContainText("-1");
    await expect(
        page.locator(".dokk-changes__row", { hasText: "logo.png" }),
    ).toBeVisible();
});

test("clicking a changed file renders its unified diff", async ({ page }) => {
    await mockBaseApis(page);
    mockWorkspaces(page);
    mockChanges(page, CHANGES);
    mockDiff(page, DIFF);
    await signIn(page);

    await openChangesTab(page);

    await page.locator(".dokk-changes__row", { hasText: "src/app.ts" }).click();
    await expect(page.locator(".dokk-code")).toContainText("+new");
    await expect(page.locator(".dokk-code")).toContainText("+extra");
    await expect(
        page.locator(".dokk-code").locator('[data-diff="add"]').first(),
    ).toBeVisible();
});

test("non-git workspace shows the not-a-git-repo message", async ({ page }) => {
    await mockBaseApis(page);
    mockWorkspaces(page);
    mockChanges(page, {
        git: false,
        root: "/project",
        files: [],
        truncated: false,
    });
    await signIn(page);

    await openChangesTab(page);

    await expect(
        page.getByText("This workspace is not a git repository."),
    ).toBeVisible();
});

test("clean workspace shows an empty state", async ({ page }) => {
    await mockBaseApis(page);
    mockWorkspaces(page);
    mockChanges(page, {
        git: true,
        root: "/project",
        branch: "main",
        head: "0123456789abcdef0123456789abcdef01234567",
        files: [],
        truncated: false,
    });
    await signIn(page);

    await openChangesTab(page);

    await expect(page.getByText("No changes.")).toBeVisible();
});

test("error state offers a retry that reloads the list", async ({ page }) => {
    await mockBaseApis(page);
    mockWorkspaces(page);
    mockDiff(page, DIFF);

    let calls = 0;
    page.route(/\/api\/v1\/workspaces\/[^/]+\/changes(\?|$)/, (route) => {
        calls += 1;
        if (calls === 1) {
            return route.fulfill({
                status: 500,
                contentType: "application/json",
                body: JSON.stringify({ error: "internal error" }),
            });
        }
        return route.fulfill({
            status: 200,
            contentType: "application/json",
            body: JSON.stringify(CHANGES),
        });
    });

    await signIn(page);
    await openChangesTab(page);

    await expect(page.getByRole("alert")).toContainText("internal error");
    await page.getByRole("button", { name: "Retry" }).click();
    await expect(
        page.locator(".dokk-changes__row", { hasText: "src/app.ts" }),
    ).toBeVisible();
});
