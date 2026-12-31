import { test, expect } from "@playwright/test";

test("gallery icon buttons and floating field labels are interactive", async ({
    page,
}) => {
    await page.goto("/gallery");

    const icons = page.locator('section[aria-labelledby="gallery-icons"]');
    await icons.getByRole("button", { name: "Copy", exact: true }).click();
    await expect(page.getByText("Clicks: 1")).toBeVisible();

    await icons.getByRole("button", { name: "Toggle panel" }).click();
    await expect(page.getByText("Panel: closed")).toBeVisible();

    const empty = page.getByLabel("Title");
    await expect(empty).toBeVisible();
    await empty.fill("Design review");
    await expect(page.locator("#gallery-empty")).toHaveValue("Design review");

    const notes = page.getByLabel("Notes");
    await notes.fill("Floating label stays visible");
    await expect(page.locator("#gallery-notes")).toHaveValue(
        "Floating label stays visible",
    );

    const plainSearch = page.getByRole("searchbox", { name: "Search gallery" });
    await plainSearch.fill("plain");
    await expect(plainSearch).toHaveValue("plain");
    await expect(plainSearch).toHaveAttribute("placeholder", "Search");

    const floatSearch = page.getByRole("searchbox", {
        name: "Search",
        exact: true,
    });
    await floatSearch.fill("float");
    await expect(floatSearch).toHaveValue("float");
});

test("gallery shows named themes, model picker, approvals, files, and settings", async ({
    page,
}) => {
    await page.goto("/gallery");

    const themeSwitch = page
        .getByRole("radiogroup", { name: "Dark theme" })
        .first();
    for (const label of [
        "Graphite",
        "Zinc",
        "Slate",
        "Ember",
        "Tide",
        "Forge",
        "Plum",
        "Harbor",
        "Ink",
        "OLED",
    ]) {
        await expect(
            themeSwitch.getByRole("radio", { name: label }),
        ).toBeVisible();
    }
    await themeSwitch.getByRole("radio", { name: "Forge" }).click();
    await expect(page.locator("html")).toHaveAttribute("data-theme", "forge");

    const models = page.locator('section[aria-labelledby="gallery-models"]');
    const modelPicker = models.getByRole("button", { name: "Llama 3" }).first();
    await modelPicker.scrollIntoViewIfNeeded();
    await modelPicker.click();
    await expect(
        page.getByRole("toolbar", { name: "Providers" }),
    ).toBeVisible();
    await expect(page.getByRole("option", { name: "Llama 3" })).toBeVisible();
    await expect(
        page.getByRole("option", { name: "Mistral 7B" }),
    ).toBeVisible();
    await expect(
        page.getByRole("option", { name: "Qwen 3.8 Flash" }),
    ).toBeVisible();
    const modelFilter = page.getByLabel("Filter models");
    await modelFilter.fill("mistral");
    await expect(
        page.getByRole("option", { name: "Mistral 7B ollama" }),
    ).toBeVisible();
    await modelFilter.press("Enter");
    await expect(page.getByText("Selected: ollama:mistral")).toBeVisible();

    await expect(
        page.getByRole("heading", { name: "Loading models" }),
    ).toBeVisible();
    await expect(
        page.getByRole("heading", { name: "Empty models" }),
    ).toBeVisible();
    await expect(
        page.getByRole("heading", { name: "No models", exact: true }),
    ).toBeVisible();
    await expect(
        page.getByText("Could not load the model list."),
    ).toBeVisible();

    const approval = page
        .getByRole("group", { name: "Approval required" })
        .first();
    await expect(approval.getByText("run_command")).toBeVisible();
    await expect(approval.getByText("git status --short")).toBeVisible();
    await approval.getByRole("button", { name: "Allow once" }).click();
    await expect(page.getByText("Allowed once.")).toBeVisible();

    const files = page.locator('section[aria-labelledby="gallery-files"]');
    await expect(files.getByText("Hello, ${name}").first()).toBeVisible();
    await expect(
        files.getByText('export const density = "compact";'),
    ).toBeVisible();
    await expect(files.getByText("File is empty.")).toBeVisible();
    await expect(
        files.getByRole("heading", { name: "Loading file" }),
    ).toBeVisible();
    await expect(
        page.getByRole("heading", { name: "Chat view" }),
    ).toBeVisible();
    await expect(
        page.getByRole("heading", { name: "Design review" }),
    ).toBeVisible();
    await expect(page.getByText("Design review").first()).toBeVisible();
    await expect(
        page.getByRole("heading", { name: "Loading chats" }),
    ).toBeVisible();
    await expect(
        page.getByRole("heading", { name: "Empty chats" }),
    ).toBeVisible();
    await expect(page.getByText("No chats yet")).toBeVisible();
    await expect(
        page.getByRole("heading", { name: "Chats unavailable" }),
    ).toBeVisible();
    await expect(page.getByText("Couldn’t load chats")).toBeVisible();
    await expect(
        page.getByRole("heading", { name: "Loading conversation" }),
    ).toBeVisible();
    await files.getByRole("button", { name: "Load more" }).click();
    await expect(files.getByText("export const gallery = true;")).toBeVisible();

    await expect(
        page.getByRole("heading", { name: "Settings preview" }),
    ).toBeVisible();
    await expect(page.getByRole("heading", { name: "Theme" })).toBeVisible();
    await expect(page.getByRole("heading", { name: "Density" })).toBeVisible();
    const openSettings = page.getByRole("button", { name: "Open settings" });
    await openSettings.scrollIntoViewIfNeeded();
    await openSettings.click();
    await expect(page.getByRole("dialog", { name: "Settings" })).toBeVisible();
    await page.getByRole("button", { name: "Close settings" }).click();
    await expect(page.getByRole("dialog", { name: "Settings" })).toHaveCount(0);
});

test("gallery specimens expand tools, kind cards, and terminal states", async ({
    page,
}) => {
    await page.goto("/gallery");

    const bubbles = page.locator('section[aria-labelledby="gallery-bubbles"]');
    await expect(
        bubbles.getByText("Make the thread feel like a dense IDE"),
    ).toBeVisible();
    await expect(
        bubbles.getByRole("button", { name: /Think/ }).first(),
    ).toBeVisible();
    await expect(bubbles.getByText("Thinking…").first()).toBeVisible();
    await bubbles.getByRole("button", { name: "Back to bottom" }).click();
    await expect(page.getByText("Jumped to the latest turn.")).toBeVisible();

    const tools = page.locator('section[aria-labelledby="gallery-tools"]');
    const collapsed = tools
        .getByRole("button", {
            name: "Tool: search_docs · 3 hits",
        })
        .first();
    await collapsed.scrollIntoViewIfNeeded();
    await expect(collapsed).toHaveAttribute("aria-expanded", "false");
    await collapsed.click();
    await expect(collapsed).toHaveAttribute("aria-expanded", "true");
    await expect(
        tools.getByText("design/generated/tokens.css").first(),
    ).toBeVisible();
    await expect(tools.getByText("IN", { exact: true })).toBeVisible();
    await expect(tools.getByText("query: design tokens")).toBeVisible();

    const kinds = page.locator('section[aria-labelledby="gallery-kinds"]');
    await expect(kinds.getByText("design/tokens.json").first()).toBeVisible();
    await expect(
        kinds.getByText('export const density = "compact";'),
    ).toBeVisible();

    const terminal = page.locator(
        'section[aria-labelledby="gallery-terminal"]',
    );
    await expect(
        terminal.getByRole("heading", { name: "Running empty" }),
    ).toBeVisible();
    await expect(
        terminal.locator(".dokk-terminal-block__empty", {
            hasText: "No output",
        }),
    ).toBeVisible();
    await expect(terminal.getByText("exit code 1")).toBeVisible();

    const sidebarTerminal = page.locator(
        'section[aria-labelledby="gallery-sidebar-terminal"]',
    );
    await expect(
        sidebarTerminal.getByText(
            "This terminal no longer exists. Open a new terminal.",
        ),
    ).toBeVisible();
    await expect(sidebarTerminal.getByText("Connecting…")).toBeVisible();
    await expect(
        sidebarTerminal.getByText(
            "Terminal error: The terminal host closed the session.",
        ),
    ).toBeVisible();
});
