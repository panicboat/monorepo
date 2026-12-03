import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { SEED } from './support/seed.ts';
import { openProfile, text } from './support/screen.ts';
import { signIn, switchUser } from './support/session.ts';
import type { SessionFixtures } from './support/session.ts';
import { expectHiddenAfter } from './support/visibility.ts';

const LOCKED_NOTICE = 'フォローすると見られます';
const NO_SCHEDULES_MESSAGE = '予定はありません';

async function openScheduleTab({ app }: Pick<SessionFixtures, 'app'>, username: string): Promise<void> {
  await app.open(`/u/${username}?tab=schedule`);
}

async function openComposeMenu({ screen }: Pick<SessionFixtures, 'screen'>): Promise<void> {
  await screen.getByRole('button', '作成メニュー').click();
}

describe('schedules.md / 予定の見え方', () => {
  test('a non-follower sees the follow notice in place of the schedules of a locked cast', async ({ app, screen }) => {
    await signIn({ app, screen }, SEED.accounts.taro.phone);
    await openScheduleTab({ app }, SEED.accounts.mio.username);
    await expect(text({ screen }, SEED.schedules.mio)).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.jiro.phone);
    await openScheduleTab({ app }, SEED.accounts.mio.username);
    await expectHiddenAfter(text({ screen }, LOCKED_NOTICE), text({ screen }, SEED.schedules.mio));
  });

  test('a guest blocked by a cast sees none of her schedules', async ({ app, screen }) => {
    await signIn({ app, screen }, SEED.accounts.jiro.phone);
    await openScheduleTab({ app }, SEED.accounts.rin.username);
    await expect(text({ screen }, SEED.schedules.rin)).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.taro.phone);
    await openScheduleTab({ app }, SEED.accounts.rin.username);
    await expectHiddenAfter(text({ screen }, NO_SCHEDULES_MESSAGE), text({ screen }, SEED.schedules.rin));
  });
});

describe('schedules.md / 登録できるユーザー', () => {
  test('a guest has no schedule tab and no 予定 in the compose menu or the bottom menu', async ({ app, screen }) => {
    await signIn({ app, screen }, SEED.accounts.yuna.phone);
    await openProfile({ app }, SEED.accounts.yuna.username);
    await expect(screen.getByRole('tab', '予定')).toBeVisible();
    await expect(screen.getByRole('button', '予定')).toBeVisible();
    await openComposeMenu({ screen });
    await expect(screen.getByRole('menuitem', '予定')).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.taro.phone);
    await openProfile({ app }, SEED.accounts.taro.username);
    await expectHiddenAfter(screen.getByRole('tab', '投稿'), screen.getByRole('tab', '予定'));
    await expectHiddenAfter(screen.getByRole('link', 'クチコミ'), screen.getByRole('button', '予定'));
    await openComposeMenu({ screen });
    await expectHiddenAfter(screen.getByRole('menuitem', '投稿'), screen.getByRole('menuitem', '予定'));
  });
});
