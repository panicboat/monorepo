import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { BLOCKED_NOTICE, FOLLOW_REQUIRED_NOTICE, messageInput, openThread, sendFromProfile } from './support/messages.ts';
import { text } from './support/screen.ts';
import { SEED } from './support/seed.ts';
import { createAccount, signIn, switchToCreated, switchUser } from './support/session.ts';
import type { SessionFixtures } from './support/session.ts';
import { block } from './support/social.ts';
import { expectHiddenAfter } from './support/visibility.ts';

const NO_MESSAGES_MESSAGE = 'メッセージはまだありません';

// The notice and the input are alternatives, so the notice settles first and only then the input is checked to be gone.
async function expectCannotSend({ screen }: Pick<SessionFixtures, 'screen'>, notice: string, body: string): Promise<void> {
  await expect(text({ screen }, body)).toBeVisible();
  await expectHiddenAfter(text({ screen }, notice), messageInput({ screen }));
}

describe('messages.md / 送信条件', () => {
  test('a block shows the blocked notice in place of the message input', async ({ app, screen, browser }) => {
    const guest = await createAccount({ app, screen }, 'guest');
    await app.clearState();
    await createAccount({ app, screen }, 'cast');
    const body = `e2e message ${Date.now()}`;
    await sendFromProfile({ app, screen }, guest, body);

    await block({ app, screen, browser }, guest);
    await openThread({ app, screen }, guest);
    await expectCannotSend({ screen }, BLOCKED_NOTICE, body);
  });

  test('a guest without an approved follow sees the follow notice in place of the message input', async ({ app, screen }) => {
    const guest = await createAccount({ app, screen }, 'guest');
    await app.clearState();
    const cast = await createAccount({ app, screen }, 'cast');
    const body = `e2e message from cast ${Date.now()}`;
    await sendFromProfile({ app, screen }, guest, body);

    await switchToCreated({ app, screen }, guest);
    await openThread({ app, screen }, cast);
    await expectCannotSend({ screen }, FOLLOW_REQUIRED_NOTICE, body);
  });
});

describe('messages.md / スレッド', () => {
  test('a profile outside a thread cannot read its messages', async ({ app, screen, browser }) => {
    await signIn({ app, screen }, SEED.accounts.taro.phone);
    await openThread({ app, screen }, SEED.accounts.yuna);
    await expect(text({ screen }, SEED.messages.taroToYuna)).toBeVisible();
    const threadPath = new URL(await browser.url()).pathname;

    await switchUser({ app, screen }, SEED.accounts.jiro.phone);
    await app.open(threadPath);
    await expectHiddenAfter(text({ screen }, NO_MESSAGES_MESSAGE), text({ screen }, SEED.messages.taroToYuna));
  });
});
