import type { Locator } from 'e2e';
import type { SessionFixtures } from './session.ts';

// Anchoring on the display name would pass before the post list loads, so wait for the settled empty list.
export const EMPTY_POSTS_MESSAGE = 'まだ投稿はありません';
export const POST_UNAVAILABLE_MESSAGE = 'この投稿は表示できません';
export const PROFILE_NOT_FOUND_MESSAGE = 'プロフィールが見つかりませんでした。';

export function text({ screen }: Pick<SessionFixtures, 'screen'>, value: string): Locator {
  return screen.getByText(value, { exact: false, visible: true }).first();
}

export async function openProfile({ app }: Pick<SessionFixtures, 'app'>, username: string): Promise<void> {
  await app.open(`/u/${username}`);
}
