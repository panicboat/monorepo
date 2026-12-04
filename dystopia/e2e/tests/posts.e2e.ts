import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { SEED } from './support/seed.ts';
import { EMPTY_POSTS_MESSAGE, POST_UNAVAILABLE_MESSAGE, openProfile, text } from './support/screen.ts';
import { createAccount, signIn, switchUser } from './support/session.ts';
import { block } from './support/social.ts';
import { expectHiddenAfter } from './support/visibility.ts';

describe('posts.md / 閲覧できる範囲', () => {
  test('a visitor who is not signed in is sent to the sign-in page instead of a profile', async ({ app, screen, browser }) => {
    await app.open(`/u/${SEED.accounts.yuna.username}`);
    await expect(browser).toHaveURL('/login');
    await expect(screen.getByLabel('電話番号')).toBeVisible();
    await expect(text({ screen }, SEED.posts.yunaPublic)).toHaveCount(0);
  });

  test('a followers-only post is hidden from a non-follower and from a pending follower', async ({ app, screen }) => {
    await signIn({ app, screen }, SEED.accounts.taro.phone);
    await openProfile({ app }, SEED.accounts.yuna.username);
    await expect(text({ screen }, SEED.posts.yunaPrivate)).toBeVisible();
    await openProfile({ app }, SEED.accounts.mio.username);
    await expect(text({ screen }, SEED.posts.mioPrivate)).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.jiro.phone);
    await openProfile({ app }, SEED.accounts.yuna.username);
    await expectHiddenAfter(text({ screen }, SEED.posts.yunaPublic), text({ screen }, SEED.posts.yunaPrivate));

    await switchUser({ app, screen }, SEED.accounts.saburo.phone);
    await openProfile({ app }, SEED.accounts.mio.username);
    await expectHiddenAfter(text({ screen }, SEED.posts.mioPublic), text({ screen }, SEED.posts.mioPrivate));
  });
});

describe('posts.md / 時間限定投稿（表示期間）', () => {
  test('a scheduled post and an expired post are hidden from others', async ({ app, screen }) => {
    await signIn({ app, screen }, SEED.accounts.yuna.phone);
    await openProfile({ app }, SEED.accounts.yuna.username);
    await expect(text({ screen }, SEED.posts.yunaScheduled)).toBeVisible();
    await expect(text({ screen }, SEED.posts.yunaExpired)).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.jiro.phone);
    await openProfile({ app }, SEED.accounts.yuna.username);
    await expectHiddenAfter(text({ screen }, SEED.posts.yunaPublic), text({ screen }, SEED.posts.yunaScheduled));
    await expect(text({ screen }, SEED.posts.yunaExpired)).toHaveCount(0);
  });
});

describe('posts.md / いいね', () => {
  test("another profile's liked posts are not shown", async ({ app, screen }) => {
    await signIn({ app, screen }, SEED.accounts.taro.phone);
    await app.open(`/u/${SEED.accounts.taro.username}?tab=likes`);
    await expect(screen.getByRole('article').first()).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.jiro.phone);
    await app.open(`/u/${SEED.accounts.taro.username}?tab=likes`);
    // taro has no posts, so any card in the settled posts pane would come from the likes list.
    await expectHiddenAfter(text({ screen }, EMPTY_POSTS_MESSAGE), screen.getByRole('article'));
    await expect(screen.getByRole('tab', 'いいね')).toHaveCount(0);
  });
});

describe('posts.md / 引用', () => {
  test('a viewer who blocks the original author sees the quote frame as unavailable', async ({ app, screen, browser }) => {
    await createAccount({ app, screen }, 'guest');
    const quote = screen.getByRole('article').filter({ hasText: SEED.posts.rinQuote });

    await openProfile({ app }, SEED.accounts.rin.username);
    await expect(quote.filter({ hasText: SEED.posts.yunaPublic })).toBeVisible();

    await block({ app, screen, browser }, SEED.accounts.yuna);
    await openProfile({ app }, SEED.accounts.rin.username);
    await expectHiddenAfter(quote.filter({ hasText: POST_UNAVAILABLE_MESSAGE }), text({ screen }, SEED.posts.yunaPublic));
  });
});
