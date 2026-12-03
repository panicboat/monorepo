import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { openReviewsTab, reviewCards, writeReview } from './support/reviews.ts';
import { SEED } from './support/seed.ts';
import { PROFILE_NOT_FOUND_MESSAGE, openProfile, text } from './support/screen.ts';
import { createAccount, signIn, switchToCreated, switchUser } from './support/session.ts';
import { expectHiddenAfter } from './support/visibility.ts';

const MISSING_GUEST_NAME = '（無効なゲスト）';

describe('account.md / ログイン', () => {
  test('a seeded cast signs in and reaches the home feed', async ({ app, screen, browser }) => {
    await signIn({ app, screen }, SEED.accounts.yuna.phone);
    await expect(browser).toHaveURL('/');
    await app.open(`/u/${SEED.accounts.yuna.username}`);
    await expect(screen.getByText(SEED.posts.yunaPublic, { exact: false, visible: true }).first()).toBeVisible();
  });

  test('a wrong password is rejected with the sign-in error message', async ({ app, screen }) => {
    await app.open('/login');
    await screen.getByLabel('電話番号').fill(SEED.accounts.yuna.phone);
    await screen.getByLabel('パスワード').fill('wrong-password');
    await screen.getByRole('button', 'ログイン').click();
    await expect(screen.getByText('電話番号または認証コードが正しくありません')).toBeVisible();
  });
});

describe('account.md / 登録', () => {
  test('a new guest signs up with the confirmation code and completes onboarding', async ({ app, screen }) => {
    const account = await createAccount({ app, screen }, 'guest');
    await app.open(`/u/${account.username}`);
    await expect(screen.getByText(account.displayName, { visible: true }).first()).toBeVisible();
  });
});

describe('account.md / 退会', () => {
  test('a withdrawn guest is signed out, hidden from others with its review kept under a masked name, and restored by signing in', async ({ app, screen, browser }) => {
    const guest = await createAccount({ app, screen }, 'guest');
    const note = `e2e review note ${Date.now()}`;
    await writeReview({ app, screen }, SEED.accounts.rin, note);

    await app.open('/settings');
    await screen.getByRole('button', '退会する').click();
    await screen.getByRole('dialog').getByRole('button', '退会する').click();
    // The shell sends a signed-out /settings to /login before the push to / lands, so either path marks the sign-out.
    await expect(browser).toHaveURL(/\/(login)?$/);
    await app.open('/settings');
    await expect(browser).toHaveURL('/login');

    await signIn({ app, screen }, SEED.accounts.jiro.phone);
    await openProfile({ app }, guest.username);
    await expectHiddenAfter(text({ screen }, PROFILE_NOT_FOUND_MESSAGE), text({ screen }, guest.displayName));
    await openReviewsTab({ app }, SEED.accounts.rin.username);
    const review = reviewCards({ screen }).filter({ hasText: note });
    await expectHiddenAfter(review.filter({ hasText: MISSING_GUEST_NAME }), text({ screen }, guest.displayName));

    await switchToCreated({ app, screen }, guest);
    await switchUser({ app, screen }, SEED.accounts.jiro.phone);
    await openProfile({ app }, guest.username);
    await expect(text({ screen }, guest.displayName)).toBeVisible();
  });
});
