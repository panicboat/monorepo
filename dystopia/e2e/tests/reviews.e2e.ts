import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import type { Locator } from 'e2e';
import { openReviewsTab, reviewCards, writeReview } from './support/reviews.ts';
import { SEED } from './support/seed.ts';
import type { SeedAccount } from './support/seed.ts';
import { openProfile, text } from './support/screen.ts';
import { createAccount, signIn, switchUser } from './support/session.ts';
import type { SessionFixtures } from './support/session.ts';
import { expectHiddenAfter } from './support/visibility.ts';

const HIDDEN_GUEST_NAME = '（非公開のゲスト）';
const WRITE_REVIEW_BUTTON = 'このキャストのクチコミを書く';

// The item under test is the absent one, so the seed review marks the loaded tab.
function seedReviewCard({ screen }: Pick<SessionFixtures, 'screen'>): Locator {
  return reviewCards({ screen }).filter({ hasText: SEED.accounts.shiro.displayName });
}

function writeReviewButton({ screen }: Pick<SessionFixtures, 'screen'>): Locator {
  return screen.getByRole('button', WRITE_REVIEW_BUTTON);
}

async function createLockedGuest({ app, screen }: SessionFixtures): Promise<SeedAccount> {
  const guest = await createAccount({ app, screen }, 'guest');
  const edit = screen.getByRole('button', 'プロフィールを編集');
  const lock = screen.getByRole('switch', 'プロフィールに鍵をかける');
  await openProfile({ app }, guest.username);
  await edit.click();
  await lock.click();
  await screen.getByRole('button', '保存').click();
  await expect(lock).toHaveCount(0);
  await openProfile({ app }, guest.username);
  await edit.click();
  await expect(lock).toBeChecked();
  return guest;
}

describe('reviews.md / 作成', () => {
  test('a cast cannot write a review', async ({ app, screen }) => {
    await signIn({ app, screen }, SEED.accounts.jiro.phone);
    await openReviewsTab({ app }, SEED.accounts.rin.username);
    await expect(writeReviewButton({ screen })).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.yuna.phone);
    await openReviewsTab({ app }, SEED.accounts.rin.username);
    await expectHiddenAfter(seedReviewCard({ screen }), writeReviewButton({ screen }));
  });
});

describe('reviews.md / 鍵付きのゲストの名前', () => {
  test("a locked guest's review shows the body but hides the name from non-followers", async ({ app, screen }) => {
    const author = await createLockedGuest({ app, screen });
    const note = `e2e review note ${Date.now()}`;
    await writeReview({ app, screen }, SEED.accounts.rin, note);
    const review = reviewCards({ screen }).filter({ hasText: note });

    await switchUser({ app, screen }, SEED.accounts.rin.phone);
    await openReviewsTab({ app }, SEED.accounts.rin.username);
    await expect(review.filter({ hasText: author.displayName })).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.jiro.phone);
    await openReviewsTab({ app }, SEED.accounts.rin.username);
    await expectHiddenAfter(review.filter({ hasText: HIDDEN_GUEST_NAME }), text({ screen }, author.displayName));
  });
});
