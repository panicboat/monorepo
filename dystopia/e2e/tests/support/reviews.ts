import { expect } from 'e2e';
import type { Locator } from 'e2e';
import type { SeedAccount } from './seed.ts';
import { text } from './screen.ts';
import type { SessionFixtures } from './session.ts';

export function reviewCards({ screen }: Pick<SessionFixtures, 'screen'>): Locator {
  return screen.getByRole('article');
}

export async function openReviewsTab({ app }: Pick<SessionFixtures, 'app'>, username: string): Promise<void> {
  await app.open(`/u/${username}?tab=reviews`);
}

export async function writeReview({ app, screen }: SessionFixtures, cast: SeedAccount, note: string): Promise<void> {
  await openReviewsTab({ app }, cast.username);
  await screen.getByRole('button', 'このキャストのクチコミを書く').click();
  await screen.getByLabel('補足（任意）').fill(note);
  const submit = screen.getByRole('button', 'クチコミを作成');
  await submit.click();
  // The sheet closes only after the save, and leaving the page earlier could cancel it.
  await expect(submit).toHaveCount(0);
  await openReviewsTab({ app }, cast.username);
  await expect(text({ screen }, note)).toBeVisible();
}
