import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';

const AUTH_RESPONSE = {
  token: 'test-access-token',
  token_type: 'Bearer',
  refresh_token: 'test-refresh-token',
  // 15 minutes ahead so the store schedules no refresh during the test.
  expires_at: Math.floor(Date.now() / 1000) + 900,
  id: 'u1',
  email: 'user@example.com',
  name: 'Test User',
  role: 'user',
  profile_image_url: null
};

async function mockChatApis(page: Page): Promise<string[]> {
  const headers: string[] = [];
  await page.route(/\/api\/v1\/chats\/?$/, async (route) => {
    headers.push(route.request().headers().authorization ?? '');
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: '[]'
    });
  });
  await page.route(/\/api\/v1\/models$/, async (route) => {
    headers.push(route.request().headers().authorization ?? '');
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: '{"data":[]}'
    });
  });
  return headers;
}

test('sign-in validates email and password inline without calling the server', async ({
  page
}) => {
  let requests = 0;
  await page.route('**/api/v1/auths/signin', async (route) => {
    requests += 1;
    await route.fulfill({ status: 500 });
  });
  await page.goto('/');
  const submit = page.locator('form button[type="submit"]');
  await submit.click();
  await expect(page.getByText('Enter your email address.')).toBeVisible();
  await expect(page.getByText('Enter your password.')).toBeVisible();
  await page.getByLabel('Email').fill('not-an-email');
  await page.getByLabel('Password').fill('correct-horse');
  await submit.click();
  await expect(page.getByText('Enter a valid email address.')).toBeVisible();
  expect(requests).toBe(0);
});

test('sign-up mode validates name and the password minimum inline', async ({
  page
}) => {
  await page.goto('/');
  await page.getByRole('button', { name: 'Sign up' }).click();
  await expect(page.getByLabel('Name')).toBeVisible();
  await page.getByLabel('Email').fill('user@example.com');
  await page.getByLabel('Name').fill('Ada');
  await page.getByLabel('Password').fill('short');
  await page.locator('form button[type="submit"]').click();
  await expect(
    page.getByText('Password must be at least 8 characters.')
  ).toBeVisible();
});

test('sign-in posts credentials, locks the form while pending, and lands signed in', async ({
  page
}) => {
  const authHeaders = await mockChatApis(page);
  let release!: () => void;
  const gate = new Promise<void>((resolve) => {
    release = resolve;
  });
  let requestBody: unknown = null;
  await page.route('**/api/v1/auths/signin', async (route) => {
    requestBody = route.request().postDataJSON();
    await gate;
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify(AUTH_RESPONSE)
    });
  });
  await page.goto('/');
  await page.getByLabel('Email').fill('user@example.com');
  await page.getByLabel('Password').fill('correct-horse');
  const submit = page.locator('form button[type="submit"]');
  await submit.click();
  await expect(submit).toBeDisabled();
  await expect(submit).toContainText('Signing in…');
  await expect(page.getByLabel('Email')).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Sign up' })).toBeDisabled();
  release();
  await expect(page.getByLabel('Email')).toHaveCount(0);
  await expect(page.getByText('Test User').first()).toBeVisible();
  expect(requestBody).toEqual({
    email: 'user@example.com',
    password: 'correct-horse'
  });
  await expect.poll(() => authHeaders.length).toBeGreaterThan(0);
  for (const header of authHeaders) {
    expect(header).toBe('Bearer test-access-token');
  }
});

test('sign-up posts email, name, and password and lands signed in', async ({
  page
}) => {
  await mockChatApis(page);
  let requestBody: unknown = null;
  await page.route('**/api/v1/auths/signup', async (route) => {
    requestBody = route.request().postDataJSON();
    await route.fulfill({
      status: 200,
      contentType: 'application/json',
      body: JSON.stringify({
        ...AUTH_RESPONSE,
        email: 'ada@example.com',
        name: 'Ada Lovelace'
      })
    });
  });
  await page.goto('/');
  await page.getByRole('button', { name: 'Sign up' }).click();
  await page.getByLabel('Email').fill('ada@example.com');
  await page.getByLabel('Name').fill('Ada Lovelace');
  await page.getByLabel('Password').fill('correct-horse');
  await page.locator('form button[type="submit"]').click();
  await expect(page.getByText('Ada Lovelace').first()).toBeVisible();
  expect(requestBody).toEqual({
    email: 'ada@example.com',
    name: 'Ada Lovelace',
    password: 'correct-horse'
  });
});

test('failed sign-in shows the server error inline and clears it on edit', async ({
  page
}) => {
  await page.route('**/api/v1/auths/signin', (route) =>
    route.fulfill({
      status: 401,
      contentType: 'application/json',
      body: JSON.stringify({ error: 'Invalid email or password.' })
    })
  );
  await page.goto('/');
  await page.getByLabel('Email').fill('user@example.com');
  await page.getByLabel('Password').fill('wrong-password');
  await page.locator('form button[type="submit"]').click();
  await expect(page.getByRole('alert')).toContainText(
    'Invalid email or password.'
  );
  await page.getByLabel('Email').fill('other@example.com');
  await expect(page.getByRole('alert')).toHaveCount(0);
});
