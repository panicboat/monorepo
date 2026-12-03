import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import type { Locator } from 'e2e';
import { SEED } from './support/seed.ts';
import { EMPTY_POSTS_MESSAGE, openProfile, text } from './support/screen.ts';
import { signIn, switchUser } from './support/session.ts';
import type { SessionFixtures } from './support/session.ts';
import { expectHiddenAfter } from './support/visibility.ts';

function karteCards({ screen }: Pick<SessionFixtures, 'screen'>): Locator {
  return screen.getByRole('article');
}

describe('karte.md / Rules', () => {
  test('a guest sees neither the karte tab nor karte contents', async ({ app, screen }) => {
    await signIn({ app, screen }, SEED.accounts.yuna.phone);
    await app.open(`/u/${SEED.accounts.shiro.username}?tab=karte`);
    await expect(karteCards({ screen }).filter({ hasText: SEED.accounts.rin.displayName })).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.jiro.phone);
    await openProfile({ app }, SEED.accounts.shiro.username);

    await expectHiddenAfter(screen.getByRole('tab', 'クチコミ'), screen.getByRole('tab', 'カルテ'));

    // A broken gate would select the karte tab from the query, so the settled posts pane shows the gate held.
    await app.open(`/u/${SEED.accounts.shiro.username}?tab=karte`);
    await expectHiddenAfter(text({ screen }, EMPTY_POSTS_MESSAGE), karteCards({ screen }).filter({ hasText: SEED.accounts.rin.displayName }));
    await expect(screen.getByRole('button', 'このゲストのカルテを書く')).toHaveCount(0);
  });
});
