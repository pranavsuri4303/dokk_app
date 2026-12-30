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

const MODEL = { id: 'model-1', name: 'Demo Model' };

function sseFrames(
  assistantId: string,
  chatId: string,
  title: string,
  content: string
): string {
  return [
    `data: ${JSON.stringify({ id: assistantId, chat_id: chatId, choices: [{ index: 0, delta: { content }, finish_reason: null }] })}\n\n`,
    `data: ${JSON.stringify({ id: assistantId, chat_id: chatId, title, done: true })}\n\n`,
    'data: [DONE]\n\n'
  ].join('');
}

async function blockSocket(page: Page): Promise<void> {
  // No socket.io backend exists behind the preview server, so force a clean
  // close to make `realtime.connect()` reject fast and exercise the SSE path.
  await page.routeWebSocket(
    (url) => url.pathname.includes('/ws/socket.io'),
    (ws) => ws.close()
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

async function mockChatList(page: Page, chats: unknown[]): Promise<void> {
  await page.route(/\/api\/v1\/chats\/?$/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify(chats) })
  );
}

function chatListItem(id: string, title: string): Record<string, unknown> {
  const now = Math.floor(Date.now() / 1000);
  return { id, title, updated_at: now, created_at: now };
}

test('two sends to a brand-new chat adopt a single chat id and refresh the sidebar title', async ({
  page
}) => {
  await blockSocket(page);
  const chats: Array<Record<string, unknown>> = [];
  await mockChatList(page, chats);
  await page.route(/\/api\/v1\/models$/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ data: [MODEL] }) })
  );
  await page.route(/\/api\/v1\/approvals\/pending/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: '[]' })
  );

  const completionBodies: unknown[] = [];
  let sendCount = 0;
  await page.route('**/api/chat/completions', async (route) => {
    const body = route.request().postDataJSON();
    completionBodies.push(body);
    sendCount += 1;
    const content = sendCount === 1 ? 'First reply' : 'Second reply';
    const sse = sseFrames(String(body.id), 'chat-1', 'A meaningful first question', content);
    if (sendCount === 1) {
      chats.unshift(chatListItem('chat-1', 'A meaningful first question'));
    }
    await route.fulfill({
      status: 200,
      contentType: 'text/event-stream',
      body: sse
    });
  });

  await signIn(page);

  const composer = page.getByRole('textbox', { name: 'Message' });
  await composer.fill('A meaningful first question');
  await page.getByRole('button', { name: 'Send' }).click();

  // The SSE terminal frame carries the server-assigned chat id; the sidebar
  // must refresh with the derived title once the send finishes.
  await expect(page.locator('.dokk-sidebar__chats .dokk-sidebar-item', { hasText: 'A meaningful first question' })).toBeVisible();
  await expect(page.getByText('First reply')).toBeVisible();

  await composer.fill('A follow-up');
  await page.getByRole('button', { name: 'Send' }).click();
  await expect(page.getByText('Second reply')).toBeVisible();

  // Exactly one chat id across both sends: the first has no chat_id (new chat),
  // the second reuses the adopted id.
  expect(completionBodies).toHaveLength(2);
  expect(completionBodies[0]).not.toHaveProperty('chat_id');
  expect(completionBodies[1]).toHaveProperty('chat_id', 'chat-1');
  await expect(page.locator('.dokk-sidebar__chats .dokk-sidebar-item')).toHaveCount(1);
});

test('opening a chat renders persisted history', async ({ page }) => {
  await blockSocket(page);
  await mockChatList(page, [chatListItem('chat-1', 'Persisted chat')]);
  await page.route(/\/api\/v1\/models$/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ data: [MODEL] }) })
  );
  await page.route(/\/api\/v1\/approvals\/pending/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: '[]' })
  );
  await page.route(/\/api\/v1\/chats\/chat-1$/, (route) =>
    route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        id: 'chat-1',
        title: 'Persisted chat',
        chat: {
          history: {
            currentId: 'm2',
            messages: {
              m1: { id: 'm1', parentId: null, childrenIds: ['m2'], role: 'user', content: 'What is Dokk?', timestamp: 100, done: true },
              m2: { id: 'm2', parentId: 'm1', childrenIds: [], role: 'assistant', content: 'Dokk is a workspace.', timestamp: 101, done: true }
            }
          },
          timestamp: 100000
        },
        updated_at: 100,
        created_at: 100,
        archived: false
      })
    })
  );

  await signIn(page);

  await page.locator('.dokk-sidebar__chats .dokk-sidebar-item', { hasText: 'Persisted chat' }).click();
  await expect(page.getByText('What is Dokk?')).toBeVisible();
  await expect(page.getByText('Dokk is a workspace.')).toBeVisible();
});

test('empty model list shows a hint and disables the composer', async ({ page }) => {
  await blockSocket(page);
  await mockChatList(page, []);
  await page.route(/\/api\/v1\/models$/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ data: [] }) })
  );
  await page.route(/\/api\/v1\/approvals\/pending/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: '[]' })
  );

  await signIn(page);

  await expect(page.getByText('No models')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Send' })).toBeDisabled();
});

test('model list failure surfaces an error with a retry', async ({ page }) => {
  await blockSocket(page);
  await mockChatList(page, []);
  await page.route(/\/api\/v1\/approvals\/pending/, (route) =>
    route.fulfill({ status: 200, contentType: 'application/json', body: '[]' })
  );

  let calls = 0;
  await page.route(/\/api\/v1\/models$/, (route) => {
    calls += 1;
    if (calls === 1) {
      return route.fulfill({ status: 500, contentType: 'application/json', body: JSON.stringify({ error: 'internal error' }) });
    }
    return route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ data: [MODEL] }) });
  });

  await signIn(page);

  await expect(page.getByText('Models unavailable')).toBeVisible();
  await page.getByRole('button', { name: 'Retry' }).click();
  await expect(page.getByText('Demo Model')).toBeVisible();
});
