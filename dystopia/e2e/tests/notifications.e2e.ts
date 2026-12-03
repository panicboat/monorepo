import { describe, test } from '@e2e-dev/web';
import { expect } from 'e2e';
import { text } from './support/screen.ts';
import { createAccount, switchToCreated } from './support/session.ts';
import { follow } from './support/social.ts';

describe('notifications.md / 通知の種類', () => {
  test('a follow reaches the followed profile as a notification', async ({ app, screen }) => {
    const guest = await createAccount({ app, screen }, 'guest');
    await app.clearState();
    const cast = await createAccount({ app, screen }, 'cast');

    await switchToCreated({ app, screen }, guest);
    await follow({ app, screen }, cast);

    await switchToCreated({ app, screen }, cast);
    await app.open('/notifications');
    await expect(text({ screen }, guest.displayName)).toBeVisible();
  });
});
