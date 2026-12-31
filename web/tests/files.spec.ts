import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';

const AUTH_RESPONSE = {
  token: 'test-access-token',
  token_type: 'Bearer',
  refresh_token: 'test-refresh-token',
  expires_at: Math.floor(Date.now() / 1000) + 900,
  id: 'u1',
  email: 'user@example.com',
  name: 'Test User',
  role: 'user',
  profile_image_url: null
};

const WORKSPACES = [
  {
    id: 'ws1',
    title: 'My Project',
    path: '/project',
    sessionIds: [],
    environment: { resources: [{ kind: 'dir', path: '/project' }] }
  },
  {
    id: 'ws2',
    title: 'Archive',
    path: '/archive',
    sessionIds: [],
    environment: { resources: [{ kind: 'dir', path: '/archive' }] }
  }
];

const ROOT_ENTRIES = [
  { name: 'src', path: 'src', kind: 'directory', hidden: false },
  { name: 'README.md', path: 'README.md', kind: 'file', hidden: false, size: 80 },
  { name: 'app.ts', path: 'app.ts', kind: 'file', hidden: false, size: 200 },
  { name: 'logo.png', path: 'logo.png', kind: 'file', hidden: false, size: 300 },
  { name: 'broken.txt', path: 'broken.txt', kind: 'file', hidden: false, size: 10 }
];

const SRC_ENTRIES = [
  { name: 'main.ts', path: 'src/main.ts', kind: 'file', hidden: false, size: 400 }
];

const STATS: Record<string, unknown> = {
  'README.md': { path: 'README.md', absolutePath: '/project/README.md', kind: 'file', bytes: 80, version: '1-80' },
  'app.ts': { path: 'app.ts', absolutePath: '/project/app.ts', kind: 'file', bytes: 200, version: '2-200' },
  'src/main.ts': { path: 'src/main.ts', absolutePath: '/project/src/main.ts', kind: 'file', bytes: 400, version: '3-400' },
  'logo.png': { path: 'logo.png', absolutePath: '/project/logo.png', kind: 'file', bytes: 300, version: '4-300' },
  'broken.txt': { path: 'broken.txt', absolutePath: '/project/broken.txt', kind: 'file', bytes: 10, version: '5-10' },
  'web/src/lib/foo.ts': { path: 'web/src/lib/foo.ts', absolutePath: '/project/web/src/lib/foo.ts', kind: 'file', bytes: 90, version: '6-90' }
};

const TEXTS: Record<string, unknown> = {
  'README.md': {
    path: 'README.md',
    absolutePath: '/project/README.md',
    kind: 'file',
    bytes: 80,
    version: '1-80',
    offset: 1,
    lines: 3,
    text: '# Hello\n\nSome **markdown** here.\n',
    eof: true
  },
  'app.ts': {
    path: 'app.ts',
    absolutePath: '/project/app.ts',
    kind: 'file',
    bytes: 200,
    version: '2-200',
    offset: 1,
    lines: 2,
    text: 'export const answer = 42;\nfunction main() {}',
    eof: true
  },
  'src/main.ts': {
    path: 'src/main.ts',
    absolutePath: '/project/src/main.ts',
    kind: 'file',
    bytes: 400,
    version: '3-400',
    offset: 1,
    lines: 1,
    text: 'console.log("main");',
    eof: true
  },
  'web/src/lib/foo.ts': {
    path: 'web/src/lib/foo.ts',
    absolutePath: '/project/web/src/lib/foo.ts',
    kind: 'file',
    bytes: 90,
    version: '6-90',
    offset: 1,
    lines: 1,
    text: 'export const foo = true;',
    eof: true
  }
};

const RAW_BYTES = 'dokk-image-bytes';

async function signIn(page: Page): Promise<void> {
  await page.route('**/api/v1/auths/signin', (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(AUTH_RESPONSE)
    })
  );
  await page.goto('/');
  await page.getByLabel('Email').fill('user@example.com');
  await page.getByLabel('Password').fill('correct-horse');
  await page.locator('form button[type="submit"]').click();
  await expect(page.getByText('Test User').first()).toBeVisible();
}

async function mockBaseApis(page: Page, chats: unknown = []): Promise<void> {
  await page.route(/\/api\/v1\/chats\/?$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(chats)
    })
  );
  await page.route(/\/api\/v1\/models$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: '{"data":[]}'
    })
  );
  await page.route(/\/api\/v1\/approvals\/pending/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: '[]'
    })
  );
}

function mockWorkspaceApis(page: Page): void {
  page.route(/\/api\/v1\/workspaces\/?$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(WORKSPACES)
    })
  );

  page.route(/\/api\/v1\/workspaces\/[^/]+\/files\?/, (route) => {
    const url = new URL(route.request().url());
    const path = url.searchParams.get('path') ?? '';
    const listing =
      path === '' ? ROOT_ENTRIES : path === 'src' ? SRC_ENTRIES : [];
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        path,
        entries: listing,
        truncated: false,
        incomplete: false
      })
    });
  });

  page.route(/\/api\/v1\/workspaces\/[^/]+\/file\/stat\?/, (route) => {
    const url = new URL(route.request().url());
    const path = url.searchParams.get('path') ?? '';
    const stat = STATS[path];
    if (!stat) {
      return route.fulfill({
        status: 404,
        contentType: 'application/json',
        body: JSON.stringify({ error: 'not-found: missing' })
      });
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(stat)
    });
  });

  page.route(/\/api\/v1\/workspaces\/[^/]+\/file\/text\?/, (route) => {
    const url = new URL(route.request().url());
    const path = url.searchParams.get('path') ?? '';
    const text = TEXTS[path];
    if (!text) {
      return route.fulfill({
        status: 400,
        contentType: 'application/json',
        body: JSON.stringify({ error: 'not-text: binary or non-UTF-8 content' })
      });
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(text)
    });
  });

  page.route(/\/api\/v1\/workspaces\/[^/]+\/file\/raw\?/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/octet-stream',
      body: RAW_BYTES
    })
  );

  page.route(/\/api\/v1\/workspaces\/[^/]+\/files\/search/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        matches: [
          { path: 'src/main.ts', name: 'main.ts', kind: 'file' },
          { path: 'src', name: 'src', kind: 'directory' }
        ],
        truncated: false,
        incomplete: false
      })
    })
  );
}

async function openPanel(page: Page): Promise<void> {
  await page.getByRole('button', { name: 'Toggle files panel' }).click();
  await expect(page.getByLabel('Workspace files')).toBeVisible();
}

test('files panel opens and the tree expands and previews markdown', async ({
  page
}) => {
  await mockBaseApis(page);
  mockWorkspaceApis(page);
  await signIn(page);

  await openPanel(page);

  await expect(page.getByRole('treeitem', { name: 'README.md' })).toBeVisible();
  await page.getByRole('treeitem', { name: 'src' }).click();
  await expect(page.getByRole('treeitem', { name: 'main.ts' })).toBeVisible();

  await page.getByRole('treeitem', { name: 'README.md' }).click();
  await expect(page.locator('.dokk-preview__markdown')).toContainText('Hello');
  await expect(page.locator('.dokk-preview__markdown')).toContainText('markdown');
});

test('code viewer renders a source file with line numbers', async ({ page }) => {
  await mockBaseApis(page);
  mockWorkspaceApis(page);
  await signIn(page);

  await openPanel(page);
  await page.getByRole('treeitem', { name: 'app.ts' }).click();

  await expect(page.locator('.dokk-code')).toContainText('export const answer = 42;');
  await expect(page.locator('.dokk-code__num').first()).toHaveText('1');
});

test('code viewer find, wrap, and copy', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write']);
  await mockBaseApis(page);
  mockWorkspaceApis(page);
  await signIn(page);

  await openPanel(page);
  await page.getByRole('treeitem', { name: 'app.ts' }).click();

  await page.getByLabel('Find in file').fill('answer');
  await expect(page.locator('.dokk-code__mark')).toHaveText('answer');
  await expect(page.locator('.dokk-code__find-count')).toHaveText('1/1');
  await expect(page.locator('.dokk-code__line[data-find-active="true"]')).toHaveCount(1);

  await page.getByRole('button', { name: 'Toggle line wrap' }).click();
  await expect(page.locator('.dokk-code')).toHaveAttribute('data-wrap', 'true');

  await page.getByRole('button', { name: 'Copy file' }).click();
  await expect(page.getByRole('button', { name: 'Copied' })).toBeVisible();
  await expect
    .poll(async () => page.evaluate(() => navigator.clipboard.readText()))
    .toBe('export const answer = 42;\nfunction main() {}');
});

test('image preview renders from a raw blob URL', async ({ page }) => {
  await mockBaseApis(page);
  mockWorkspaceApis(page);
  await signIn(page);

  await openPanel(page);
  await page.getByRole('treeitem', { name: 'logo.png' }).click();

  await expect(page.locator('.dokk-preview__img')).toHaveAttribute(
    'src',
    /^blob:/
  );
});

test('preview error shows a retry action', async ({ page }) => {
  await mockBaseApis(page);
  mockWorkspaceApis(page);
  await signIn(page);

  await openPanel(page);
  await page.getByRole('treeitem', { name: 'broken.txt' }).click();

  await expect(page.getByRole('alert')).toContainText('not-text');
  await expect(page.getByRole('button', { name: 'Retry' })).toBeVisible();
});

test('search lists matches and opens a file from a result', async ({ page }) => {
  await mockBaseApis(page);
  mockWorkspaceApis(page);
  await signIn(page);

  await openPanel(page);
  await expect(page.getByRole('treeitem', { name: 'app.ts' })).toBeVisible();
  await page.getByLabel('Search files').fill('main');
  await expect(page.locator('.dokk-files__result').first()).toBeVisible();
  await page.locator('.dokk-files__result', { hasText: 'main.ts' }).click();

  await expect(page.locator('.dokk-code')).toContainText('console.log("main");');
});

test('assistant file references become links that jump to the file and line', async ({
  page
}) => {
  await mockBaseApis(page, [
    {
      id: 'chat-1',
      title: 'Test chat',
      updated_at: 1,
      created_at: 1,
      archived: false
    }
  ]);
  await page.route(/\/api\/v1\/chats\/chat-1$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        id: 'chat-1',
        title: 'Test chat',
        chat: {
          history: {
            currentId: 'm1',
            messages: {
              m1: {
                id: 'm1',
                parentId: null,
                childrenIds: [],
                role: 'assistant',
                content: 'See web/src/lib/foo.ts:42 for the fix.',
                timestamp: 1,
                done: true
              }
            }
          }
        },
        updated_at: 1,
        created_at: 1,
        archived: false
      })
    })
  );
  mockWorkspaceApis(page);
  await signIn(page);

  await page.getByRole('button', { name: 'Test chat' }).click();
  await expect(page.getByText('for the fix.')).toBeVisible();

  await page
    .getByRole('button', { name: 'Open web/src/lib/foo.ts:42 in Files' })
    .click();

  await expect(page.getByLabel('Workspace files')).toBeVisible();
  await expect(page.locator('.dokk-files__preview-name')).toContainText('foo.ts');
  await expect(page.locator('.dokk-files__preview-name')).toContainText(':42');
});

test('files toggle opens and closes the desktop column', async ({ page }) => {
  await mockBaseApis(page);
  mockWorkspaceApis(page);
  await signIn(page);

  const toggle = page.getByRole('button', { name: 'Toggle files panel' });
  await toggle.click();
  await expect(page.getByLabel('Workspace files')).toBeVisible();
  await toggle.click();
  await expect(page.getByLabel('Workspace files')).toHaveCount(0);
});

test.describe('mobile sheet', () => {
  test.use({ viewport: { width: 390, height: 844 } });

  test('panel is an aria-modal sheet that closes on Escape', async ({ page }) => {
    await mockBaseApis(page);
    mockWorkspaceApis(page);
    await signIn(page);

    await page.getByRole('button', { name: 'Toggle files panel' }).click();
    const panel = page.getByRole('dialog', { name: 'Workspace files' });
    await expect(panel).toBeVisible();
    await expect(panel).toHaveAttribute('aria-modal', 'true');

    await page.keyboard.press('Escape');
    await expect(page.getByLabel('Workspace files')).toHaveCount(0);
  });
});
