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

type Connection = Record<string, unknown>;

function connectionRow(overrides: Partial<Connection> = {}): Connection {
  return {
    id: 'c1',
    user_id: 'u1',
    kind: 'openai',
    url: 'https://api.openai.com/v1',
    config: { name: 'My OpenAI', prefix: 'openai' },
    has_key: true,
    key_hint: '••••abcd',
    created_at: '2026-01-01T00:00:00Z',
    updated_at: '2026-01-01T00:00:00Z',
    ...overrides
  };
}

async function blockSocket(page: Page): Promise<void> {
  await page.routeWebSocket(
    (url) => url.pathname.includes('/ws/socket.io'),
    (ws) => ws.close()
  );
}

async function mockBaseRoutes(page: Page, models: unknown[] = []): Promise<void> {
  await page.route(/\/api\/v1\/chats\/?$/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: '[]' })
  );
  await page.route(/\/api\/v1\/models$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ data: models })
    })
  );
  await page.route(/\/api\/v1\/approvals\/pending/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: '[]' })
  );
}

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

async function openProvidersFromSidebar(page: Page): Promise<void> {
  await page
    .locator('.dokk-sidebar__footer')
    .getByRole('button', { name: 'Providers' })
    .click();
  await expect(page.getByRole('heading', { name: 'Providers' })).toBeVisible();
}

test('adds a connection from a preset and never displays the key', async ({
  page
}) => {
  await blockSocket(page);
  await mockBaseRoutes(page, []);

  const connectionsList: Connection[] = [];
  const createBodies: Record<string, unknown>[] = [];
  await page.route(/\/api\/v1\/connections$/, (route) => {
    if (route.request().method() === 'GET') {
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify(connectionsList)
      });
    }
    const body = route.request().postDataJSON() as Record<string, unknown>;
    createBodies.push(body);
    const conn = connectionRow({
      id: 'c1',
      kind: body.kind,
      url: body.url,
      config: body.config,
      has_key: Boolean(body.key),
      key_hint: body.key ? '••••abcd' : null
    });
    connectionsList.push(conn);
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(conn)
    });
  });

  await signIn(page);
  await openProvidersFromSidebar(page);

  await page.getByRole('button', { name: 'Add connection' }).click();
  await page.getByLabel('Label').fill('My OpenAI');
  await page.getByLabel('API key').fill('sk-secret-1234');
  await page.getByRole('button', { name: 'Save' }).click();

  await expect(page.getByText('My OpenAI', { exact: true })).toBeVisible();
  await expect(page.getByText('••••abcd', { exact: true })).toBeVisible();

  expect(createBodies).toHaveLength(1);
  expect(createBodies[0]).toMatchObject({
    kind: 'openai',
    url: 'https://api.openai.com/v1'
  });
  expect(createBodies[0].key).toBe('sk-secret-1234');
  expect(createBodies[0].config).toMatchObject({
    name: 'My OpenAI',
    prefix: 'openai'
  });

  // The write-only key is never re-displayed.
  await expect(page.locator('body')).not.toContainText('sk-secret-1234');
});

test('fetches models and adds selected with prefix and connection_id', async ({
  page
}) => {
  await blockSocket(page);
  await mockBaseRoutes(page, []);

  const connectionsList: Connection[] = [
    connectionRow({
      id: 'c1',
      url: 'https://api.deepseek.com/v1',
      config: { name: 'DeepSeek', prefix: 'deepseek' }
    })
  ];
  await page.route(/\/api\/v1\/connections$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(connectionsList)
    })
  );
  await page.route(/\/api\/v1\/connections\/c1\/models$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        models: [
          { id: 'deepseek-chat', name: 'DeepSeek Chat' },
          { id: 'deepseek-reasoner', name: 'DeepSeek Reasoner' }
        ],
        truncated: false
      })
    })
  );

  const createBodies: Record<string, unknown>[] = [];
  await page.route(/\/api\/v1\/models\/create$/, (route) => {
    createBodies.push(route.request().postDataJSON() as Record<string, unknown>);
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({ id: 'created' })
    });
  });

  await signIn(page);
  await openProvidersFromSidebar(page);

  await page.getByRole('button', { name: 'Fetch models' }).click();
  await expect(page.getByText('Add models')).toBeVisible();
  await expect(page.getByText('deepseek:deepseek-chat')).toBeVisible();

  await page
    .locator('.providers-models__list input[type="checkbox"]')
    .first()
    .check();
  await page.getByRole('button', { name: 'Add 1 selected model' }).click();

  // After a successful add the discovery panel closes and the list returns.
  await expect(page.getByText('DeepSeek', { exact: true })).toBeVisible();

  expect(createBodies).toHaveLength(1);
  expect(createBodies[0]).toMatchObject({
    id: 'deepseek:deepseek-chat',
    name: 'DeepSeek Chat',
    base_model_id: 'deepseek:deepseek-chat'
  });
  expect(createBodies[0].meta).toEqual({ connection_id: 'c1' });
});

test('edits, rotates, and clears an API key', async ({ page }) => {
  await blockSocket(page);
  await mockBaseRoutes(page, []);

  const connectionsList: Connection[] = [
    connectionRow({ id: 'c1', url: 'https://api.openai.com/v1', has_key: true, key_hint: '••••old1' })
  ];
  await page.route(/\/api\/v1\/connections$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(connectionsList)
    })
  );

  const updateBodies: Record<string, unknown>[] = [];
  await page.route(/\/api\/v1\/connections\/c1\/update$/, (route) => {
    const body = route.request().postDataJSON() as Record<string, unknown>;
    updateBodies.push(body);
    const existing = connectionsList[0];
    const next = { ...existing };
    if (typeof body.url === 'string') next.url = body.url;
    if (typeof body.config === 'object' && body.config !== null) {
      next.config = body.config;
    }
    if (body.key === '') {
      next.has_key = false;
      next.key_hint = null;
    } else if (typeof body.key === 'string' && body.key) {
      next.has_key = true;
      next.key_hint = '••••new1';
    }
    connectionsList[0] = next;
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(next)
    });
  });

  await signIn(page);
  await openProvidersFromSidebar(page);

  // Rotate: change label and type a new key.
  await page.getByRole('button', { name: 'Edit My OpenAI' }).click();
  await page.getByLabel('Label').fill('Renamed OpenAI');
  await page.getByLabel('API key (leave blank to keep)').fill('sk-rotated-999');
  await page.getByRole('button', { name: 'Save' }).click();
  await expect(page.getByText('Renamed OpenAI', { exact: true })).toBeVisible();

  expect(updateBodies).toHaveLength(1);
  expect(updateBodies[0].key).toBe('sk-rotated-999');
  expect(updateBodies[0].config).toMatchObject({
    name: 'Renamed OpenAI',
    prefix: 'openai'
  });
  await expect(page.locator('body')).not.toContainText('sk-rotated-999');

  // Clear the key.
  await page.getByRole('button', { name: 'Edit Renamed OpenAI' }).click();
  await page.getByRole('button', { name: 'Clear API key' }).click();
  await expect(
    page.getByRole('button', { name: 'Clear API key' })
  ).toHaveCount(0);
  await page.getByRole('button', { name: 'Cancel' }).click();
  await expect(page.getByText('No API key')).toBeVisible();

  expect(updateBodies).toHaveLength(2);
  expect(updateBodies[1].key).toBe('');
});

test('deletes a connection after confirmation', async ({ page }) => {
  await blockSocket(page);
  await mockBaseRoutes(page, []);

  const connectionsList: Connection[] = [connectionRow({ id: 'c1' })];
  await page.route(/\/api\/v1\/connections$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(connectionsList)
    })
  );
  await page.route(/\/api\/v1\/connections\/c1$/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: 'true' })
  );

  await signIn(page);
  await openProvidersFromSidebar(page);

  await page.getByRole('button', { name: 'Delete My OpenAI' }).click();
  await page.getByRole('button', { name: 'Delete', exact: true }).click();

  await expect(page.getByText('No providers yet')).toBeVisible();
});

test('shows a discovery error with retry', async ({ page }) => {
  await blockSocket(page);
  await mockBaseRoutes(page, []);

  await page.route(/\/api\/v1\/connections$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify([connectionRow({ id: 'c1' })])
    })
  );

  let calls = 0;
  await page.route(/\/api\/v1\/connections\/c1\/models$/, (route) => {
    calls += 1;
    if (calls === 1) {
      return route.fulfill({
        status: 502,
        contentType: 'application/json',
        body: JSON.stringify({ error: 'upstream unreachable' })
      });
    }
    return route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        models: [{ id: 'gpt-4o', name: 'GPT-4o' }],
        truncated: false
      })
    });
  });

  await signIn(page);
  await openProvidersFromSidebar(page);

  await page.getByRole('button', { name: 'Fetch models' }).click();
  await expect(page.getByText('upstream unreachable')).toBeVisible();

  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(page.getByText('GPT-4o', { exact: true })).toBeVisible();
});

test('reports a 409 model conflict and skips it', async ({ page }) => {
  await blockSocket(page);
  await mockBaseRoutes(page, []);

  await page.route(/\/api\/v1\/connections$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify([connectionRow({ id: 'c1' })])
    })
  );
  await page.route(/\/api\/v1\/connections\/c1\/models$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        models: [{ id: 'gpt-4o', name: 'GPT-4o' }],
        truncated: false
      })
    })
  );
  await page.route(/\/api\/v1\/models\/create$/, (route) =>
    route.fulfill({
      status: 409,
      contentType: 'application/json',
      body: JSON.stringify({ error: 'id taken' })
    })
  );

  await signIn(page);
  await openProvidersFromSidebar(page);

  await page.getByRole('button', { name: 'Fetch models' }).click();
  await page
    .locator('.providers-models__list input[type="checkbox"]')
    .first()
    .check();
  await page.getByRole('button', { name: 'Add 1 selected model' }).click();

  await expect(
    page.getByText('1 model already exist and were skipped.')
  ).toBeVisible();
});

test('empty model list points to Providers settings', async ({ page }) => {
  await blockSocket(page);
  await mockBaseRoutes(page, []);

  await page.route(/\/api\/v1\/connections$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: '[]'
    })
  );

  await signIn(page);

  await expect(page.getByText('No models')).toBeVisible();
  await page
    .locator('.dokk-chat__model')
    .getByRole('button', { name: 'Providers' })
    .click();
  await expect(page.getByRole('heading', { name: 'Providers' })).toBeVisible();
});
