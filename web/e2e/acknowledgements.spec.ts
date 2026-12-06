import { expect, test } from './support.ts';

test('the acknowledgements open from Home, show full notices and return', async ({ page }) => {
  await page.goto('/');
  const opener = page.getByTestId('acknowledgements');
  const screen = page.getByTestId('acknowledgements-screen');
  await opener.click();
  await expect(screen).toBeVisible();
  await expect(page.getByTestId('home-screen')).toHaveCount(0);
  await expect(
    screen.getByText('GNU General Public License, version 3. It comes with no warranty.'),
  ).toBeVisible();

  const entry = page.getByTestId('acknowledgement-mi-plaits-dsp');
  const copyright = entry.getByText('Copyright (c) 2022 Oliver Rockstedt');
  await expect(copyright).toBeHidden();
  await entry.locator('summary').click();
  await expect(copyright).toBeVisible();
  await expect(copyright).toContainText('Permission is hereby granted, free of charge');
  await expect(copyright).toContainText('OR OTHER DEALINGS IN THE\nSOFTWARE.', {
    useInnerText: true,
  });

  await page.getByTestId('back').click();
  await expect(page.getByTestId('home-screen')).toBeVisible();
  await expect(opener).toBeFocused();
});

test('the acknowledgements work from the keyboard', async ({ page }) => {
  await page.goto('/');
  const opener = page.getByTestId('acknowledgements');
  await opener.focus();
  await page.keyboard.press('Enter');
  const entry = page.getByTestId('acknowledgement-solid-js');
  await expect(entry).toBeVisible();
  await page.keyboard.press('Tab');
  await expect(page.getByTestId('back')).toBeFocused();
  await entry.locator('summary').focus();
  await page.keyboard.press('Enter');
  await expect(entry.getByText('By Ryan Carniato')).toBeVisible();
  await expect(entry.getByText('Licence: MIT')).toBeVisible();

  await page.keyboard.press('Escape');
  await expect(page.getByTestId('home-screen')).toBeVisible();
  await expect(opener).toBeFocused();
});
