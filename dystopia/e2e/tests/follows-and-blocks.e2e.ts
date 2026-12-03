import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { SEED } from './support/seed.ts';
import { text } from './support/screen.ts';
import { signIn, switchUser } from './support/session.ts';
import { expectHiddenAfter } from './support/visibility.ts';

const NO_FOLLOWING_MESSAGE = 'フォロー中のアカウントはまだいません。';

describe('follows-and-blocks.md / 申請と承認', () => {
  test("another profile's pending follow requests are not shown", async ({ app, screen }) => {
    await signIn({ app, screen }, SEED.accounts.mio.phone);
    await app.open(`/u/${SEED.accounts.mio.username}/requests`);
    await expect(text({ screen }, SEED.accounts.saburo.displayName)).toBeVisible();

    await switchUser({ app, screen }, SEED.accounts.jiro.phone);
    await app.open(`/u/${SEED.accounts.mio.username}/requests`);
    await expectHiddenAfter(text({ screen }, NO_FOLLOWING_MESSAGE), text({ screen }, SEED.accounts.saburo.displayName));
  });
});
