# Dystopia Rust Review Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `review.v1.ReviewService` の 11 個の RPC を `dystopia/server` に Ruby と同じ挙動で作り、e2e でクチコミを Rust に向けて全部通す。

**Architecture:** 土台の設計の crate の層（domain → application → infrastructure / presentation → server）に、review と、review が頼る identity・profile・social・media の use case を足す。一覧は Ruby と同じく 1 ページ分を取ってから use case で絞る。e2e の修正を別の PR にして下に積む。

**Tech Stack:** Rust 1.100.0、tonic 0.14.9、prost 0.14.6、sqlx 0.9.1（runtime の query だけ）、Postgres、pnpm（e2e と frontend）。

**Spec:** `docs/superpowers/specs/2026-12-03-dystopia-rust-review-design.md`（土台は `docs/superpowers/specs/2026-12-01-dystopia-rust-monolith-architecture-design.md`）

## Global Constraints

- コードの識別子・コメント・commit message は英語、docs の見出しは英語・本文は日本語（1 文 1 行）。
- commit は `git commit -s`、`Co-Authored-By` は付けない。
- コードのコメントは 1 行で、Why not だけを書く。タスクや修正への言及を書かない。
- 一時的な実装は `// TODO:`、フォールバックは `// FALLBACK:`、エラーの握りつぶしは `// SILENT:` を付ける。
- 新しい外部 crate は `prost-types = "0.14.6"`（`presentation`）と `base64 = "0.23.1"`（`infrastructure`）だけ（ユーザーの承認が前提）。他は足さない。
- `domain` は `chrono`・`regex`・`thiserror`・`uuid`、`application` は加えて `async-trait` だけを使う。
- SQL は 'static な文字列だけ（`macro_rules!` と `concat!`）。`QueryBuilder` と文字列の組み立ては使わない。条件の有無は NULL を渡せる bind、ID の並びは `= ANY($n)`。
- 書き込みの SQL は自分のドメインの表だけ。別のドメインの表は `infrastructure` の読み取りでだけ読む。
- 現在時刻は `Clock` から得る。`domain` と `application` で `Utc::now()` を呼ばない。
- use case のエラーを status に変えるのは handler だけで、`_` でまとめない。
- テストは `tests/integration/`（`src` と同じ並び）。外から見えないものを使うテストだけ `tests.rs`。
- status の code と message は Ruby と同じにする（Ruby の `slices/review` のファイルから写す）。
- Rust の検証は `cargo fmt --all --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace`（`dystopia/server` で、test DB を migrate 済みで）。

## Review Focus

- Ruby が書いたクチコミのカーソルを Rust が読み、Rust のカーソルを Ruby が読めること（途中で向け先を切り替えても続きが読める）→ Task 9 の `cursor_round_trips_with_ruby_format`。
- 鍵付きのゲストの書き手を、作者アカウントの別プロフィールから見たとき名前が見えること → Task 4 の `disclosure_shows_locked_author_to_author_account`。
- 出来事の日付が日本時間の今日のとき、UTC ではまだ前日でも受け付けること → Task 3 の `occurred_on_today_in_japan_is_accepted_before_utc_midnight`。
- 補足が全角スペースだけのとき、補足なしとして扱い、補足が必須の結果では拒否すること → Task 3 の `note_of_ideographic_spaces_is_blank`。
- 閲覧判定で取り除いた結果 1 ページに足りないとき、続きを取って埋め、`has_more` が取り除いた後の件数で決まること → Task 5 の `fill_refetches_until_limit_after_filtering`。

---

## Stack

- 下の PR: branch `fix/dystopia-e2e-core-version`（Task 1）。
- 上の PR: branch `feat/dystopia-rust-review`（Task 2〜17、設計書の commit を含む）。
- worktree は `.worktrees/feat-dystopia-rust-review` の 1 つで両方を扱い、`gh stack` で積む。

### Task 1: Fix the e2e core version

**Files:**
- Modify: `dystopia/e2e/package.json`、`dystopia/e2e/pnpm-lock.yaml`

**Interfaces:**
- Produces: main で e2e が全部動く状態。

- [ ] **Step 1: branch を作る**

`git fetch origin && git checkout -b fix/dystopia-e2e-core-version origin/main`

- [ ] **Step 2: 失敗を再現する**

Run: `cd dystopia/e2e && pnpm install --frozen-lockfile && pnpm exec e2e run`
Expected: `configuration error INVALID_CONFIG` と `actions names unknown kind "scrollTo"`。出力をチャットに貼る。再現しなければ止めて報告する。

- [ ] **Step 3: 原因を確かめる**

Run: `grep -n "@e2e-dev/core@" pnpm-lock.yaml`
Expected: `0.25.0`（`e2e@0.25.0` が使う）と `0.26.0`（`@e2e-dev/web@0.17.1` が使う）の 2 つがある。

- [ ] **Step 4: 版を揃える**

`package.json` を `"e2e": "^0.26.1"`、`"@e2e-dev/web": "^0.17.2"` にして `pnpm install` する。
`grep -n "@e2e-dev/core@" pnpm-lock.yaml` の結果が 1 つの版だけになること。

- [ ] **Step 5: e2e を全部通す**

Run: `dystopia/e2e/bin/stack` でスタックを起動し（手順は `dystopia/e2e/README.md`）、`pnpm test` を実行する。
Expected: 全部 PASS。失敗したテストがあれば、版の差による API の変化か、元からの失敗かを分けて報告する。

- [ ] **Step 6: commit・push・Draft PR**

```bash
git add dystopia/e2e/package.json dystopia/e2e/pnpm-lock.yaml
git commit -s -m "fix(dystopia/e2e): align e2e and @e2e-dev/web on one core version"
git push -u origin HEAD
```

PR のテンプレートに従って `gh pr create --draft` で作る。タイトルは `fix(dystopia/e2e): align e2e and @e2e-dev/web on one core version`。

- [ ] **Step 7: review の branch を積む**

`git checkout feat/dystopia-rust-review && git rebase fix/dystopia-e2e-core-version` のあと、`gh stack init fix/dystopia-e2e-core-version feat/dystopia-rust-review` で stack にする。

### Task 2: Testing layout and source checks

**Files:**
- Move: `crates/testing/src/{fake_caller_profiles.rs → profile/fake_caller_profiles.rs, fake_media_repository.rs → media/fake_media_repository.rs, fake_media_storage.rs → media/fake_media_storage.rs, fixed_clock.rs → shared/fixed_clock.rs, postgres.rs → shared/postgres.rs}`
- Modify: `crates/testing/src/lib.rs`、`testing` を使う全テストの `use`
- Modify: `crates/server/tests/integration/architecture.rs`

（パスは `dystopia/server` から。以降も同じ。）

**Interfaces:**
- Produces: `testing::{media, profile, shared}` のモジュール。以降のタスクは偽物を `testing/src/<domain>/fake_*.rs` に置く。

- [ ] **Step 1: testing を移す**

`lib.rs` は `pub mod media; pub mod profile; pub mod shared;` にし、再公開はしない。
Run: `cargo test --workspace` → 全部 PASS。

- [ ] **Step 2: ソースの検査のテストを書く**

`architecture.rs` に次のテストを足す。`crates/*/src` の `.rs` を読み（`stub` を除く）、正規表現で調べる。

- `no_domain_uses_another_domains_ports_or_entities`: `crates/<crate>/src/<d>/` のファイルが `<other>::ports` または `<other>::entities` を `use` していないこと（`<other>` は `<d>` と `shared` 以外のドメイン名）。
- `postgres_writes_touch_only_own_schema`: `crates/infrastructure/src/postgres/<d>/` の文字列の中の `INSERT INTO`・`UPDATE`・`DELETE FROM` の直後の表が `<d>.` で始まること。
- `role_directories_are_known`: ドメインの直下のディレクトリが、crate ごとの許可された名前だけであること（`domain`: `entities`・`values`・`policies`、`application`: `use_cases`・`ports`、`presentation/src/grpc/<d>`: `handlers`・`presenters`）。
- `domain_and_application_do_not_read_the_clock`: `crates/domain/src` と `crates/application/src` に `Utc::now()` がないこと。

各テストは、違反を 1 つ含む文字列を検査関数に渡すと失敗することも確かめる（検査が 0 件で通らないように）。

- [ ] **Step 3: 実行する**

Run: `cargo test -p dystopia-server --test integration architecture`
Expected: PASS。

- [ ] **Step 4: commit**

`git commit -s -m "test(dystopia/server): group fakes by domain and check sources"`

### Task 3: Review values and aggregate

**Files:**
- Create: `crates/domain/src/identity/values/role.rs`
- Create: `crates/domain/src/review/{mod.rs, values/{mod.rs, review_id.rs, event_id.rs, stage.rs, rating.rs, event_input.rs, event_media.rs, review_rejection.rs}, entities/{mod.rs, review.rs, review_event.rs}}`
- Modify: `crates/domain/Cargo.toml`（`thiserror.workspace = true`）、`crates/domain/src/lib.rs`
- Test: `crates/domain/tests/integration/{identity/role.rs, review/...}`（`src` と同じ並び）

**Interfaces:**
- Produces:
  - `Role { Guest, Cast, Other }`、`Role::from_code(code: i32) -> Role`（1 = Guest、2 = Cast）。
  - `ReviewId`・`EventId`: `parse(&str) -> Option<Self>`、`new(Uuid)`、`as_uuid()`、`Display`（`MediaId` と同じ形）。
  - `Stage { Reservation, Service, Aftercare }`、`as_str()`、`parse(&str) -> Option<Stage>`。
  - `Rating`: `Rating::new(value: i32) -> Result<Rating, ReviewRejection>`（1..=5）、`value() -> i16`。
  - `EventMedia { id: MediaId, kind: MediaKind }`（kind は `Image` か `Video` だけ）。
  - `RawEventInput { stage: Option<Stage>, outcome: String, tags: Vec<String>, note: String, occurred_on: String, media: Vec<RawEventMedia> }`、`RawEventMedia { media_id: String, media_type: String }`。
  - `EventInput { stage, outcome: String, tags: Vec<String>, note: Option<String>, occurred_on: NaiveDate, media: Vec<EventMedia> }`、`EventInput::new(raw: RawEventInput, today: NaiveDate) -> Result<EventInput, ReviewRejection>`。
  - `ReviewRejection`（thiserror。`#[error]` の文字列が status の message になる）。
  - `ReviewEvent { id, stage, outcome, tags, note, occurred_on, media: Vec<EventMedia>, created_at, updated_at }`。
  - `Review { id, author_account: AccountId, author_profile: ProfileId, target_profile: ProfileId, rating: Option<Rating>, last_occurred_on: NaiveDate, last_activity_at, created_at, updated_at: DateTime<Utc>, events: Vec<ReviewEvent> }`。
  - `Review::create(new: NewReview, now) -> Review`、`NewReview { id, event_id, author_account, author_profile, target_profile, rating, event: EventInput }`。
  - `ensure_author(&self, account) -> Result<(), ReviewRejection>`、`set_rating(&mut self, Option<Rating>, now)`、`add_event(&mut self, id, EventInput, now)`、`update_event(&mut self, id, EventInput, now) -> Vec<MediaId>`（外れた media）、`remove_event(&mut self, id, now) -> Removal`、`media_ids(&self) -> Vec<MediaId>`、`attached_media(&self, event: EventId) -> Vec<MediaId>`。
  - `Removal { Event { detached: Vec<MediaId> }, Review { detached: Vec<MediaId> } }`（`Review` は最後の出来事を消したとき）。

`ReviewRejection` の variant と message（Ruby の `validate_event.rb`・`create_review.rb`・`load_own_review.rb`・`check_media_ownership.rb` と同じ）:

| variant | message |
|---|---|
| `UnknownStage` | `Unknown stage` |
| `UnknownOutcome` | `Unknown outcome for the stage` |
| `DuplicateTags` | `Duplicate tags` |
| `UnknownTag` | `Unknown tag for the stage` |
| `NoteTooLong` | `Note too long` |
| `NoteRequired` | `Note required for this outcome` |
| `InvalidDate` | `Occurred date must be YYYY-MM-DD` |
| `FutureDate` | `Occurred date is in the future` |
| `MediaOnlyOnService` | `Media only on the service stage` |
| `TooManyMedia` | `Too many media` |
| `InvalidMediaId` | `Invalid media id` |
| `DuplicateMedia` | `Duplicate media` |
| `UnknownMediaType` | `Unknown media type` |
| `RatingOutOfRange` | `Rating must be 1..5` |
| `NotAuthor` | `Not the author` |
| `MediaNotOwned` | `Only media the acting profile uploaded can be attached` |
| `NewMediaByOtherProfile` | `Only the writing profile can attach new media` |

結果・タグ・補足が必須の結果の一覧は `dystopia/monolith/slices/review/catalog.rb` の値をそのまま写す。補足の上限は 500 文字、添付の上限は 4 件。

- [ ] **Step 1: 失敗するテストを書く**

Ruby の `spec/slices/review/use_cases/validate_event_spec.rb` の 11 件を移し、次を足す。

```rust
#[test]
fn checks_run_in_ruby_order() {
    // Unknown outcome and a future date: the outcome is reported first.
    assert_eq!(EventInput::new(raw("service", "bogus", "2999-01-01"), today()), Err(ReviewRejection::UnknownOutcome));
}

#[test]
fn note_length_counts_characters() {
    assert!(EventInput::new(with_note("あ".repeat(500)), today()).is_ok());
    assert_eq!(EventInput::new(with_note("あ".repeat(501)), today()), Err(ReviewRejection::NoteTooLong));
}

#[test]
fn note_of_ideographic_spaces_is_blank() {
    let input = EventInput::new(with_note("\u{3000}\t\n".into()), today()).unwrap();
    assert_eq!(input.note, None);
    assert_eq!(EventInput::new(required_note_outcome("\u{3000}"), today()), Err(ReviewRejection::NoteRequired));
}

#[test]
fn occurred_on_today_in_japan_is_accepted_before_utc_midnight() {
    // today is computed by the caller in +09:00; 2026-12-04 in Japan while UTC is still 2026-12-03.
    assert!(EventInput::new(raw_on("2026-12-04"), NaiveDate::from_ymd_opt(2026, 12, 4).unwrap()).is_ok());
}

#[test]
fn rejects_impossible_and_non_padded_dates() {
    for date in ["2026-02-30", "2026-2-03", "２０２６-01-01"] {
        assert_eq!(EventInput::new(raw_on(date), today()), Err(ReviewRejection::InvalidDate));
    }
}
```

集約は次を確かめる（`review/entities/review.rs`）。

- `create_sets_last_occurred_on_and_activity_to_now`
- `add_event_moves_activity_and_follows_max_occurred_on`
- `update_event_keeps_activity_and_returns_detached_media`
- `remove_last_event_removes_review_with_all_media`
- `events_sort_by_occurred_on_then_created_at_then_id`
- `ensure_author_rejects_other_account`

- [ ] **Step 2: 実行して失敗を確かめる**

Run: `cargo test -p domain --test integration review`
Expected: コンパイルエラー（型が無い）。

- [ ] **Step 3: 実装する**

補足の長さは `chars().count()`、空白だけの判定は `chars().all(char::is_whitespace)`。日付は `^\d{4}-\d{2}-\d{2}$`（ASCII の数字）に合ってから `NaiveDate::parse_from_str(.., "%Y-%m-%d")`。

- [ ] **Step 4: 実行して通す**

Run: `cargo test -p domain --test integration`
Expected: PASS。

- [ ] **Step 5: commit**

`git commit -s -m "feat(dystopia/server): add the review aggregate and event rules"`

### Task 4: Review policies

**Files:**
- Create: `crates/domain/src/review/policies/{mod.rs, visibility.rs, disclosure.rs, attachment.rs}`
- Test: `crates/domain/tests/integration/review/policies/{visibility.rs, disclosure.rs, attachment.rs}`

**Interfaces:**
- Consumes: Task 3 の `Review`。
- Produces:
  - `VisibilityFacts { active: HashSet<ProfileId>, reachable: HashSet<ProfileId>, passable: HashSet<ProfileId>, blocked: HashSet<ProfileId> }`。
  - `visibility::on_page(viewer: ProfileId, owner: ProfileId, review: &Review, facts: &VisibilityFacts) -> bool`（Ruby の `FilterVisibleReviews#call` を 1 件ずつにしたもの）。
  - `visibility::owner_shown(viewer, owner, facts) -> bool`（一覧の手前の判定: owner に到達でき鍵を通れるか。viewer == owner は true）。
  - `visibility::in_recent(review: &Review, facts) -> bool`。
  - `visibility::readable(viewer, review, facts) -> bool`（Ruby の `readable?`）。
  - `DisclosureFacts { author_active: bool, author_private: bool, author_passable: bool, target_active: bool }`。
  - `Disclosure { author_shown: bool, author_hidden: bool, author_id_shown: bool, media_shown: bool }`、`disclosure::decide(review: &Review, viewer_account: AccountId, viewer_profile: Option<ProfileId>, facts: DisclosureFacts) -> Disclosure`（Ruby の `PresentReviews` の `masked_review_ids`・`visible_author`・`author_id_shown?`・`media_shown?`）。
  - `attachment::check(acting: ProfileId, author: ProfileId, requested: &[MediaId], attached: &[MediaId], owned: &[MediaId]) -> Result<(), ReviewRejection>`（Ruby の `CheckMediaOwnership`）。

- [ ] **Step 1: 失敗するテストを書く**

仕様書の「閲覧」の表の行ごとに 1 件以上、「鍵付きのゲストの名前」と「添付」の箇条ごとに 1 件以上。少なくとも次を含む。

- `on_page_ignores_blocks_and_lock_for_page_owner`
- `on_page_drops_review_whose_other_party_is_blocked`
- `author_page_masks_inactive_target_but_keeps_review`
- `author_page_drops_active_target_the_viewer_cannot_pass`
- `in_recent_requires_active_reachable_passable_target_and_no_block`
- `readable_when_listed_on_either_partys_page`
- `disclosure_masks_locked_author_from_unpassable_viewer`（`author_hidden == true`、`author_id_shown == false`、`media_shown == false`）
- `disclosure_shows_locked_author_to_author_account`（`viewer_profile` が作者と別のプロフィールでも `author_shown == true`）
- `disclosure_shows_locked_author_to_target_cast`
- `disclosure_prefers_inactive_over_locked`（`author_active == false` なら `author_hidden == false`）
- `media_only_to_author_account_when_target_inactive`
- `attachment_accepts_already_attached_media_from_other_profile_of_author`
- `attachment_rejects_new_media_from_other_profile`（`NewMediaByOtherProfile`）
- `attachment_rejects_media_not_owned`（`MediaNotOwned`。こちらを先に判定する）

- [ ] **Step 2: 失敗を確かめる** — Run: `cargo test -p domain --test integration policies` → コンパイルエラー。

- [ ] **Step 3: 実装する**（各関数は引数の事実だけで決め、DB を知らない）

- [ ] **Step 4: 通す** — Run: `cargo test -p domain --test integration` → PASS。

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): add review visibility and disclosure policies"`

### Task 5: Cursor and visible page

**Files:**
- Create: `crates/application/src/shared/{cursor.rs, visible_page.rs}`
- Modify: `crates/application/src/shared/mod.rs`
- Test: `crates/application/tests/integration/shared/{cursor.rs, visible_page.rs}`

**Interfaces:**
- Produces:
  - `Cursor(String)`: `Cursor::new(String)`、`as_str()`。中身は `infrastructure` だけが作って読む。
  - `Listed<T> { item: T, cursor: Cursor }`。
  - `Page<T> { items: Vec<T>, next_cursor: Option<Cursor>, has_more: bool }`。
  - `page_limit(raw: i32) -> u32`（0 以下は 20、上限 50）。
  - `visible_page::fill<T, E>(limit: u32, cursor: Option<Cursor>, fetch: impl AsyncFnMut(Option<Cursor>) -> Result<Vec<Listed<T>>, E>, keep: impl AsyncFnMut(Vec<Listed<T>>) -> Result<Vec<Listed<T>>, E>) -> Result<Page<T>, E>`。

`fill` は Ruby の `Concerns::VisiblePage.fill` と同じ。`fetch` は `limit + 1` 件を取る前提で、残した件数が `limit` を超えるか、取った件数が `limit` 以下なら止め、そうでなければ取った最後の行のカーソルから続きを取る。`next_cursor` は `has_more` のときだけ、残した最後の行のカーソル。

- [ ] **Step 1: 失敗するテストを書く**

- `page_limit_defaults_and_caps`（`0 → 20`、`-1 → 20`、`51 → 50`、`7 → 7`）
- `fill_refetches_until_limit_after_filtering`（limit 2、1 回目の 3 件から 1 件だけ残る → 2 回目を 1 回目の 3 件目のカーソルで呼ぶ → 合計 3 件残り、`items` 2 件、`has_more == true`、`next_cursor` は 2 件目のカーソル）
- `fill_stops_when_source_is_exhausted`（取った件数が limit 以下なら `has_more == false`、`next_cursor == None`）

- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: `cargo test -p application --test integration shared`

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): add opaque cursors and the visible page filler"`

### Task 6: Media lookups and detached media

**Files:**
- Modify: `crates/application/src/media/ports/media_repository.rs`（`find_many`・`owned_ids` を足す）
- Create: `crates/application/src/media/ports/media_usage.rs`、`crates/application/src/media/use_cases/{get_media_files.rs, select_owned_media_ids.rs, discard_detached_media.rs}`
- Modify: `crates/infrastructure/src/postgres/media/media_repository.rs`
- Create: `crates/infrastructure/src/postgres/media/media_usage.rs`
- Create: `crates/testing/src/media/fake_media_usage.rs`
- Test: `crates/application/tests/integration/media/...`、`crates/infrastructure/tests/integration/postgres/media/...`

**Interfaces:**
- Produces:
  - `MediaRepository::find_many(&[MediaId]) -> Result<Vec<Media>, PortError>`、`owned_ids(uploader: ProfileId, &[MediaId]) -> Result<Vec<MediaId>, PortError>`。
  - `MediaUsage::in_use(&[MediaId]) -> Result<Vec<MediaId>, PortError>`。
  - `MediaFile { id: MediaId, url: String, thumbnail_url: Option<String> }`、`GetMediaFiles::call(&[MediaId]) -> Result<HashMap<MediaId, MediaFile>, PortError>`（URL は `MediaStorage::download_url` と `Clock`）。
  - `SelectOwnedMediaIds::call(ProfileId, &[MediaId]) -> Result<Vec<MediaId>, PortError>`。
  - `DiscardDetachedMedia::call(&[MediaId]) -> Result<(), PortError>`。

`in_use` は `post.post_media.media_id`・`post.comment_media.media_id`・`profile.profiles.avatar_media_id`・`profile.profiles.cover_media_id`・`review.event_media.media_id` のどれかにある ID を返す。SQL の横に「media を参照する表を足したら Ruby の `DiscardDetachedMedia` とここの両方に足す」を 1 行で書く。
`DiscardDetachedMedia` は、使われていない media ごとに全部のキーを消し、全部消せたときだけ行を消す（Ruby の `DiscardMedia`、Rust の `DeleteMedia` と同じ）。

- [ ] **Step 1: 失敗するテストを書く**

application: `discard_keeps_media_in_use`、`discard_keeps_row_when_a_file_is_not_deleted`、`discard_skips_missing_rows`、`get_media_files_omits_missing_media`。
infrastructure: `in_use_finds_each_referencing_table`（5 つの表それぞれに 1 行入れて確かめる）、`owned_ids_filters_by_uploader`。

- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: `cargo test --workspace`

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): add media lookups and detached media cleanup"`

### Task 7: Identity and profile use cases

**Files:**
- Create: `crates/application/src/identity/{mod.rs, ports/{mod.rs, account_repository.rs}, use_cases/{mod.rs, get_account_role.rs}}`
- Create: `crates/application/src/profile/ports/profile_repository.rs`、`crates/application/src/profile/use_cases/{list_visible_profile_ids.rs, get_visible_role.rs, same_account.rs, list_locked_profile_ids.rs, summarize_profiles.rs}`
- Create: `crates/infrastructure/src/postgres/identity/{mod.rs, account_repository.rs}`、`crates/infrastructure/src/postgres/profile/{sql.rs, profile_repository.rs}`
- Modify: `crates/infrastructure/src/postgres/profile/caller_profiles.rs`（`visible_profiles!` を `sql.rs` へ）
- Create: `crates/testing/src/identity/fake_account_repository.rs`、`crates/testing/src/profile/fake_profile_repository.rs`
- Test: `crates/application/tests/integration/{identity, profile}/...`、`crates/infrastructure/tests/integration/postgres/{identity, profile}/...`

**Interfaces:**
- Consumes: Task 3 の `Role`。Task 6 の `GetMediaFiles`（`SummarizeProfiles` がアバターに使う）。
- Produces:
  - `AccountRepository::role_of(account: AccountId) -> Result<Option<Role>, PortError>`（退会中でも読む。Ruby の `find_by_id` と同じ）。
  - `GetAccountRole::call(account) -> Result<Option<Role>, PortError>`。
  - `ProfileRepository`: `visible_ids(&[ProfileId]) -> Vec<ProfileId>`、`visible_role_of(ProfileId) -> Option<Role>`、`account_of(ProfileId) -> Option<AccountId>`（有効でなくても読む）、`visible_locked_ids(&[ProfileId]) -> Vec<ProfileId>`、`visible_records(&[ProfileId]) -> Vec<ProfileRecord>`。
  - `ProfileRecord { id, username: Option<String>, display_name: Option<String>, avatar_media_id: Option<MediaId>, is_private: bool, role_code: i32, industry: Option<String> }`（port のファイルに置く）。
  - `ListVisibleProfileIds::call(&[ProfileId]) -> HashSet<ProfileId>`、`GetVisibleRole::call(ProfileId) -> Option<Role>`、`SameAccount::call(a, b) -> bool`、`ListLockedProfileIds::call(&[ProfileId]) -> HashSet<ProfileId>`。
  - `SummarizeProfiles::call(&[ProfileId]) -> HashMap<ProfileId, ProfileSummary>`、`ProfileSummary { profile_id, username: String, display_name: String, avatar_url: String, is_private: bool, role: i32, industry: String }`（use case のファイルに置く。NULL は空文字、role は無ければ 0）。

`visible_profiles!` は `disabled_at IS NULL` かつ `identity.accounts.deactivated_at IS NULL` のアカウント（今の条件のまま）。`visible_records` の industry は `profile.casts.industry`、role は `identity.accounts.role` を同じ SQL で読む。

- [ ] **Step 1: 失敗するテストを書く**

application（偽の port）: `same_account_is_false_when_either_profile_is_missing`、`summarize_profiles_fills_avatar_url_from_media_files`、`summarize_profiles_omits_invisible_profiles`。
infrastructure（Postgres）: `visible_ids_excludes_disabled_and_deactivated`、`visible_role_of_reads_account_role`、`account_of_reads_disabled_profiles`、`visible_locked_ids_returns_only_private_visible`、`visible_records_reads_industry_and_role`、`role_of_reads_deactivated_account`。

- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: `cargo test --workspace`

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): add identity and profile lookups for reviews"`

### Task 8: Social use cases

**Files:**
- Create: `crates/application/src/social/{mod.rs, ports/{mod.rs, block_repository.rs, follow_repository.rs}, use_cases/{mod.rs, list_blocked_profile_ids.rs, list_reachable_profile_ids.rs, list_lock_passable_profile_ids.rs}}`
- Create: `crates/infrastructure/src/postgres/social/{mod.rs, block_repository.rs, follow_repository.rs}`
- Create: `crates/testing/src/social/{fake_block_repository.rs, fake_follow_repository.rs}`
- Test: `crates/application/tests/integration/social/...`、`crates/infrastructure/tests/integration/postgres/social/...`

**Interfaces:**
- Consumes: Task 7 の `ListVisibleProfileIds`・`ListLockedProfileIds`。
- Produces:
  - `BlockRepository::blocked_either_way(ProfileId) -> Result<Vec<ProfileId>, PortError>`（`social.blocks` の両方向）。
  - `FollowRepository::approved_followees(follower: ProfileId, &[ProfileId]) -> Result<Vec<ProfileId>, PortError>`（`social.follows.status = 'approved'`）。
  - `ListBlockedProfileIds::call(viewer) -> HashSet<ProfileId>`。
  - `ListReachableProfileIds::call(viewer, &[ProfileId]) -> HashSet<ProfileId>`（viewer 自身、または有効でブロック関係がない ID）。
  - `ListLockPassableProfileIds::call(viewer: Option<ProfileId>, &[ProfileId]) -> HashSet<ProfileId>`（Ruby の `list_lock_passable_profile_ids.rb`）。

- [ ] **Step 1: 失敗するテストを書く**

`reachable_includes_viewer_even_when_viewer_is_disabled`、`reachable_excludes_blocked_either_way`、`passable_includes_unlocked_and_inactive`、`passable_includes_locked_viewer_and_approved_followees`、`passable_excludes_pending_follow`、`passable_without_viewer_is_only_unlocked`。

- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: `cargo test --workspace`

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): add block, reach and lock lookups"`

### Task 9: Review repository

**Files:**
- Create: `crates/application/src/review/{mod.rs, ports/{mod.rs, review_repository.rs}}`
- Create: `crates/infrastructure/src/postgres/review/{mod.rs, sql.rs, review_repository.rs, cursor.rs}`
- Modify: `crates/infrastructure/Cargo.toml`（`base64`・`serde`・`serde_json`）、workspace の `Cargo.toml`（`base64 = "0.23.1"`）
- Create: `crates/testing/src/review/fake_review_repository.rs`
- Test: `crates/infrastructure/tests/integration/postgres/review/{review_repository.rs, cursor.rs}`

**Interfaces:**
- Consumes: Task 3 の `Review`、Task 5 の `Cursor`・`Listed`。
- Produces（port のファイルに置く）:
  - `Decision { Save, Keep, Delete }`。
  - `Change<'a> = &'a mut (dyn FnMut(&mut Review) -> Result<Decision, ReviewRejection> + Send)`。
  - `ReviewKey { Review(ReviewId), Event(EventId) }`。
  - `Updated { Saved(Review), Kept(Review), Deleted(Review) }`（`Deleted` は消す前の集約）。
  - `UpdateError { NotFound, Rejected(ReviewRejection), Port(PortError) }`。
  - `ReviewScope { Target(ProfileId), AuthorProfile(ProfileId), AuthorAccount(AccountId), Recent }`。
  - `RatingSummary { average_rating: f64, rater_count: i32, review_count: i32 }`、`ReviewCounts { total: i32, unrated: i32 }`。
  - `ReviewRepository`: `create(&Review) -> Result<(), PortError>`、`find(ReviewId) -> Result<Option<Review>, PortError>`、`update(ReviewKey, Change<'_>) -> Result<Updated, UpdateError>`、`list(ReviewScope, after: Option<&Cursor>, limit: u32) -> Result<Vec<Listed<Review>>, PortError>`、`rating_summary(ProfileId) -> Result<RatingSummary, PortError>`、`counts_by_account(AccountId) -> Result<ReviewCounts, PortError>`。

挙動:

- `update` は 1 transaction。`ReviewKey::Event` は `review.events` から親を引き、`review.reviews` の行を `FOR UPDATE` してから集約を読む。closure の `Err` は rollback して `Rejected`。
- 保存は差分だけ書く。クチコミの行は値が変わったときだけ、出来事は ID で挿入・更新・削除、添付は変わった出来事だけ `DELETE` してから位置の順に `INSERT`（`id` は新しい uuid v7）。
- `list` は scope ごとに 1 つの静的な SQL。`Recent` は `last_occurred_on DESC, created_at DESC, id DESC`、他は `last_activity_at DESC, id DESC`。カーソルは NULL を渡せる bind と行の比較で書く。出来事と添付は `review_id = ANY($1)`・`event_id = ANY($1)` の 2 回で読む。
- `rating_summary` は Ruby の `review_repository.rb` と同じ平均の平均。評価済みが 0 件なら全部 0。
- カーソルの形式は Ruby と同じ: Base64（URL 安全、padding なし）の JSON。活動順は `{"last_activity_at": <ISO 8601、小数 6 桁>, "id": <uuid>}`、出来事順は `{"last_occurred_on": "YYYY-MM-DD", "created_at": <ISO 8601、小数 6 桁>, "id": <uuid>}`。読めない、キーが足りない、id が UUID の形でない、別の並びのカーソルは、先頭のページとして読む（`// FALLBACK:`）。読むときは padding の有無と、時刻のどの offset も受け付ける。

- [ ] **Step 1: 失敗するテストを書く**

- `create_then_find_round_trips_events_and_media`
- `update_by_event_key_locks_parent_and_applies_change`
- `update_returns_not_found_for_missing_event`
- `rejected_change_rolls_back`
- `rating_change_writes_no_event_rows`（出来事の `updated_at` が変わらない）
- `changed_event_replaces_only_its_media`
- `delete_decision_cascades_events_and_media`
- `update_serializes_with_ruby_style_locked_write`（同じクチコミに、`update` と、別の接続での `SELECT ... FOR UPDATE` のあと出来事を足す SQL を 50 回ずつ並べて走らせ、出来事の数が合計と一致する）
- `list_pages_by_activity_and_by_occurred_order`
- `list_reads_cursor_of_other_order_as_first_page`
- `cursor_round_trips_with_ruby_format`（Ruby の `encode_cursor` が出す文字列を固定値で読み、Rust の出す文字列を base64・JSON に戻してキーと値の形を確かめる。`Z` と `+09:00` の両方を読む）
- `rating_summary_averages_per_author_profile`（同じアカウントの 2 プロフィールは別に数える、未評価は数えない）
- `counts_by_account_counts_unrated`

- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: `cargo test -p infrastructure --test integration review`

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): add the review repository"`

### Task 10: Review presentation use cases

**Files:**
- Create: `crates/application/src/review/use_cases/{mod.rs, authorize_guest.rs, filter_visible_reviews.rs, present_reviews.rs}`
- Test: `crates/application/tests/integration/review/use_cases/{filter_visible_reviews.rs, present_reviews.rs}`

**Interfaces:**
- Consumes: Task 4 の policies、Task 6〜8 の use case、Task 9 の port。
- Produces:
  - `Viewer { account: AccountId, profile: Option<ProfileId> }`。
  - `AuthorizeGuest::call(AccountId) -> Result<bool, PortError>`（`GetAccountRole` が `Guest`）。
  - `FilterVisibleReviews`: `on_page(viewer: ProfileId, owner: ProfileId, Vec<Listed<Review>>) -> Result<Vec<Listed<Review>>, PortError>`、`recent(viewer, Vec<Listed<Review>>) -> ...`、`readable(viewer, &Review) -> Result<bool, PortError>`、`owner_shown(viewer, owner) -> Result<bool, PortError>`、`blocked(viewer, other) -> Result<bool, PortError>`。事実を use case で集め、Task 4 の関数に渡す。
  - `ReviewView { review: Review, author: Option<ProfileSummary>, author_hidden: bool, author_id_shown: bool, target: Option<ProfileSummary>, is_mine: bool, media: HashMap<EventId, Vec<EventMediaView>> }`、`EventMediaView { media_id: MediaId, kind: MediaKind, url: String, thumbnail_url: Option<String> }`。
  - `PresentReviews::call(Vec<Review>, Viewer) -> Result<Vec<ReviewView>, PortError>`。

`author` は `author_shown` のときだけ、`target` は有効なときだけ。添付は `media_shown` のクチコミだけ、ファイルの無い添付は除く。

- [ ] **Step 1: 失敗するテストを書く**

Ruby の `spec/slices/review/use_cases/locked_reviews_spec.rb`（34 件）と `review_media_spec.rb` のうち表示に関わる場合を、偽の port で移す。少なくとも `present_omits_media_whose_file_is_missing`、`present_hides_author_id_from_unrelated_viewer_of_inactive_author`。

- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: `cargo test -p application --test integration review`

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): add review visibility filtering and presentation"`

### Task 11: Review write use cases

**Files:**
- Create: `crates/application/src/review/use_cases/{create_review.rs, update_review_rating.rs, delete_review.rs, add_review_event.rs, update_review_event.rs, delete_review_event.rs}`
- Test: `crates/application/tests/integration/review/use_cases/...`

**Interfaces:**
- Consumes: Task 10 の `AuthorizeGuest`・`PresentReviews`・`Viewer`、Task 7 の `GetVisibleRole`・`SameAccount`、Task 6 の `SelectOwnedMediaIds`・`DiscardDetachedMedia`、Task 9 の port、`Clock`。
- Produces（各ファイルに use case・入力・エラー）:
  - `CreateReview::call(acting: ActingProfile, target_profile_id: &str, rating: Option<i32>, event: RawEventInput) -> Result<ReviewView, CreateReviewError>`。
  - `UpdateReviewRating::call(acting, review_id: &str, rating: Option<i32>) -> Result<ReviewView, UpdateReviewRatingError>`。
  - `DeleteReview::call(acting, review_id: &str) -> Result<(), DeleteReviewError>`。
  - `AddReviewEvent::call(acting, review_id: &str, event: RawEventInput) -> Result<ReviewView, AddReviewEventError>`。
  - `UpdateReviewEvent::call(acting, event_id: &str, event: RawEventInput) -> Result<ReviewView, UpdateReviewEventError>`。
  - `DeleteReviewEvent::call(acting, event_id: &str) -> Result<Option<ReviewView>, DeleteReviewEventError>`（最後の出来事なら `None`）。
  - 各エラーは `Forbidden(&'static str)`・`Invalid(String)`・`Port(PortError)` の 3 つ。`Forbidden` は `Guest only` と `Not the author`、`Invalid` はそれ以外の規則の違反と `Review not found`・`Event not found`・`Target must be a cast`・`Cannot review a profile of your own account`。

手順と検査の順は Ruby の同名のファイルに合わせる。日本時間の今日は `Clock` の時刻を `FixedOffset::east_opt(9 * 3600)` で変換して求める。書き込みは `update` の 1 回で行い、別のドメインへの問い合わせ（所有する media）は `update` の前に済ませる。外れた media の後片付けは、書き込みの後に `DiscardDetachedMedia` で行う。応答は `PresentReviews`（`Viewer.profile` は `None`、Ruby と同じ）。

- [ ] **Step 1: 失敗するテストを書く**

Ruby の `review_lifecycle_spec.rb`（19 件）と `review_media_spec.rb` の書き込みの場合を移す。少なくとも次を含む。

- `create_rejects_non_guest_before_validating`（`Forbidden("Guest only")`）
- `create_rejects_own_account_target`
- `create_rejects_invisible_cast`
- `add_event_validates_before_checking_author`（Ruby の `AddReviewEvent` は検査が先）
- `update_event_discards_detached_media_after_commit`
- `delete_last_event_deletes_review_and_discards_all_media`
- `author_can_edit_from_other_profile_of_same_account`

- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: `cargo test -p application --test integration review`

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): add review write use cases"`

### Task 12: Review read use cases

**Files:**
- Create: `crates/application/src/review/use_cases/{get_review.rs, list_reviews_by_target.rs, list_reviews_by_author.rs, list_my_reviews.rs, list_recent_reviews.rs}`
- Test: `crates/application/tests/integration/review/use_cases/...`

**Interfaces:**
- Consumes: Task 5 の `fill`・`page_limit`、Task 9・10。
- Produces:
  - `GetReview::call(acting, review_id: &str) -> Result<ReviewView, GetReviewError>`。
  - `ListReviewsByTarget::call(acting, target_profile_id: &str, limit: i32, cursor: Option<Cursor>) -> Result<TargetPage, ListReviewsByTargetError>`、`TargetPage { page: Page<ReviewView>, summary: RatingSummary, hidden_by_lock: bool }`。
  - `ListReviewsByAuthor::call(acting, author_profile_id: &str, limit, cursor) -> Result<AuthorPage, ..>`、`AuthorPage { page, hidden_by_lock }`。
  - `ListMyReviews::call(acting, limit, cursor) -> Result<MyPage, ..>`、`MyPage { page, counts: ReviewCounts }`（カーソルがあるときは 0）。
  - `ListRecentReviews::call(acting, limit, cursor) -> Result<Page<ReviewView>, ..>`。
  - エラーは Task 11 と同じ 3 つの形。読めない ID は `Invalid("Unknown profile")`、見られないクチコミは `Invalid("Review not found")`。

対象・書き手が有効でない、または鍵を通れないときの早い返り（空のページ、`hidden_by_lock` はブロック関係がないときだけ true）は Ruby の同名のファイルに合わせる。

- [ ] **Step 1: 失敗するテストを書く**

Ruby の `list_reviews_spec.rb`（21 件）を移す。少なくとも `list_by_target_hides_by_lock_only_without_block`、`list_my_reviews_counts_only_on_first_page`、`get_review_opens_for_target_cast_only_while_active`。

- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: `cargo test -p application --test integration review`

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): add review read use cases"`

### Task 13: Review gRPC handler

**Files:**
- Modify: `bin/codegen`（`--path ../../proto/dystopia/review --path ../../proto/dystopia/profile` を足す）
- Create: `crates/presentation/src/grpc/stub/{review.v1.rs, review.v1.tonic.rs, profile.v1.rs, profile.v1.tonic.rs}`（生成物）
- Modify: `crates/presentation/src/grpc/stub/mod.rs`、`crates/presentation/Cargo.toml`（`prost-types`）、workspace の `Cargo.toml`（`prost-types = "0.14.6"`）
- Create: `crates/presentation/src/grpc/profile/{mod.rs, presenters/{mod.rs, profile_summary_presenter.rs}}`
- Create: `crates/presentation/src/grpc/review/{mod.rs, handlers/{mod.rs, review_handler.rs}, presenters/{mod.rs, review_presenter.rs}}`
- Test: `crates/presentation/tests/integration/grpc/{profile, review}/...`

**Interfaces:**
- Consumes: Task 11・12 の use case。
- Produces: `ReviewHandler::new(..11 個の use case..)`、`ReviewServiceServer<ReviewHandler>`。`ProfileSummaryPresenter::summary(&ProfileSummary) -> pb::ProfileSummary`。

handler は `acting_profile(&request)?` で始め、message を use case の入力へ詰め替える。段階は `REVIEW_STAGE_*` → `Stage`（`UNSPECIFIED` と範囲外は `None`）、評価の 0 は `None`、空のカーソルは `None`。service の名前は `review.v1.review_service`。エラーは `Forbidden` → `PERMISSION_DENIED`、`Invalid` → `INVALID_ARGUMENT`、`Port` → `unexpected`。
presenter は Ruby の `review_handler.rb` の `review_to_proto` と同じ。`author_profile_id` は `author_id_shown` でなければ空、`rating` は未評価で 0、`note` は無ければ空、`occurred_on` は `YYYY-MM-DD`、時刻は `prost_types::Timestamp`（秒とナノ秒）、`thumbnail_url` は無ければ空（`// FALLBACK:`）。`next_cursor` は無ければ空。

- [ ] **Step 1: stub を生成する** — Run: `./bin/codegen` → `review.v1.rs` と `profile.v1.rs` ができ、`cargo build -p presentation` が通る。

- [ ] **Step 2: 失敗するテストを書く**

Ruby の `review_handler_spec.rb`（11 件）を移す。加えて `every_use_case_error_maps_to_ruby_status`（各 use case の各エラーの variant について code と message）。

- [ ] **Step 3〜4: 実装 → 通す** — Run: `cargo test -p presentation --test integration`

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): serve review.v1.ReviewService"`

### Task 14: Composition and server tests

**Files:**
- Modify: `crates/server/src/composition/{mod.rs, media.rs, profile.rs}`
- Create: `crates/server/src/composition/{identity.rs, social.rs, review.rs}`
- Create: `crates/server/tests/integration/review.rs`、`crates/testing/src/shared/postgres.rs` に review・social の行を入れる helper と後片付け
- Modify: `.github/workflows/dystopia-server-test.yaml`（paths に `proto/dystopia/review/**`・`proto/dystopia/profile/**`）

**Interfaces:**
- Produces: `composition::{identity, media, profile, social, review}` の各関数が、そのドメインの use case をまとめた構造体（例: `MediaUseCases`）を返し、別のドメインの構造体を引数で受け取る。`composition::server` が identity → media → profile → social → review の順に呼び、media と review の service を `add` する。

- [ ] **Step 1: 組み立てを書き直す**

`main.rs` は変えない。既存の `composition/media/tests.rs` が通ること。

- [ ] **Step 2: 失敗するテストを書く**

`review.rs` は、Postgres に行を入れ、組み立てたサーバーに gRPC で呼ぶ。Ruby の `review_media_spec.rb`（28 件）のうち Task 10〜12 で移していない場合と、次を含む。

- `create_then_list_by_target_over_grpc`
- `ruby_written_review_is_readable`（Ruby の migration の列だけで入れた行を読む）
- `access_log_names_review_service`

- [ ] **Step 3〜4: 実装 → 通す** — Run: Global Constraints の 3 つのコマンド。

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/server): compose domains in dependency order"`

### Task 15: Route reviews to Rust in e2e

**Files:**
- Modify: `dystopia/frontend/src/lib/grpc-endpoints.ts`（`reviewServiceUrl`）、`dystopia/frontend/src/lib/grpc.ts`（クチコミの client の `baseUrl`）
- Test: `grpc-endpoints` の既存のテスト（無ければ同じ場所に作る）
- Modify: `dystopia/e2e/bin/stack`（`REVIEW_SERVICE_URL="http://${SERVER_ADDRESS}"`）

**Interfaces:**
- Produces: `reviewServiceUrl(env)`（`REVIEW_SERVICE_URL` が無ければ `monolithUrl(env)`）。

- [ ] **Step 1: 失敗するテストを書く** — `reviewServiceUrl falls back to the monolith`、`reviewServiceUrl uses REVIEW_SERVICE_URL`。

- [ ] **Step 2〜3: 実装 → 通す** — Run: `cd dystopia/frontend && pnpm exec vitest run src/lib && pnpm exec tsc --noEmit --incremental false`（ESLint は壊れているので使わない）

- [ ] **Step 4: e2e を全部通す**

Run: `dystopia/e2e/bin/stack` を起動し、`cd dystopia/e2e && pnpm test`。
Expected: 全部 PASS。Rust の access log に `review.v1.review_service` の行が出ていること。

- [ ] **Step 5: commit** — `git commit -s -m "feat(dystopia/frontend): route the review client by REVIEW_SERVICE_URL"`

### Task 16: Docs

**Files:**
- Modify: `docs/superpowers/specs/2026-12-01-dystopia-rust-monolith-architecture-design.md`（Open Points を決まったもので書き換え、Transactions・Queries・Directories・Tests の節に反映。残る 3 つだけを Open Points に残す）
- Modify: `docs/superpowers/specs/2026-12-03-dystopia-rust-review-design.md`（組み立ての順を呼ぶのは `composition::server`、check 制約の違反は扱わない、の 2 点を実装に合わせる）
- Modify: `dystopia/server/README.md`（Layout と Request Flow にドメインの間の呼び出し）

- [ ] **Step 1: 書き換える**（1 文 1 行、箇条書きは 1 項目 1 文）

- [ ] **Step 2: Issue の転記を更新する** — `gh api -X PATCH repos/panicboat/monorepo/issues/comments/7333843601 -F body=@<architecture design>`、`.../7366835517 -F body=@<review design>`。

- [ ] **Step 3: commit・push・Draft PR**

`git commit -s -m "docs(dystopia/server): settle the open points with the review domain"`、`gh stack submit` で上の PR を Draft で作る。タイトルは `feat(dystopia/server): add the review domain in Rust`。

### Task 17: Report

- [ ] **Step 1: 数える** — 本番のコードとテストの行数（crate ごと、stub を除く）、テストの数、Ruby の対応部分の行数、CI の時間。
- [ ] **Step 2: #2092 に報告する** — media の報告（コメント 7352821323）と同じ形で、Open Points に出した答えと残したもの、書いてみて分かったことを添える。

## Not ported

- Ruby の `wrap_errors` が捕まえる check 制約の違反（`Review state changed`）。
  - 評価・段階・添付の種別の範囲は `domain` が先に検査し、Rust からは起きないため。
