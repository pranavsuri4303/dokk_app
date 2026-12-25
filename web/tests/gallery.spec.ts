import { test, expect } from '@playwright/test';

test('gallery icon buttons and floating field labels are interactive', async ({
  page
}) => {
  await page.goto('/gallery');

  await page.getByRole('button', { name: 'Copy', exact: true }).click();
  await expect(page.getByText('Clicks: 1')).toBeVisible();

  await page.getByRole('button', { name: 'Toggle panel' }).click();
  await expect(page.getByText('Panel: closed')).toBeVisible();

  const empty = page.getByLabel('Title');
  await expect(empty).toBeVisible();
  await empty.fill('Design review');
  await expect(page.locator('#gallery-empty')).toHaveValue('Design review');

  const notes = page.getByLabel('Notes');
  await notes.fill('Floating label stays visible');
  await expect(page.locator('#gallery-notes')).toHaveValue(
    'Floating label stays visible'
  );

  const plainSearch = page.getByRole('searchbox', { name: 'Search gallery' });
  await plainSearch.fill('plain');
  await expect(plainSearch).toHaveValue('plain');
  await expect(plainSearch).toHaveAttribute('placeholder', 'Search');

  const floatSearch = page.getByRole('searchbox', {
    name: 'Search',
    exact: true
  });
  await floatSearch.fill('float');
  await expect(floatSearch).toHaveValue('float');
});
