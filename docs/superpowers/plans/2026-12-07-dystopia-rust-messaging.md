# Dystopia Rust Messaging Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `messaging.v1.MessagingService` の 7 個の RPC を Rust に作り、メッセージを送ったときの Web Push を Rust から送り、本番のメッセージを Rust に向ける。

**Architecture:** 土台の設計の層に messaging を足す。Web Push は notifications の `SendPush`（すでに Rust にある）を呼ぶ。層ごとの PR を stack に積み、本番の切り替えは最後の小さい PR にする。

**Tech Stack:** Rust（tonic・prost・sqlx）、Postgres、OpenTofu。新しい依存はない。

**Spec:** 全体の設計 `docs/superpowers/specs/2026-12-04-dystopia-rust-rewrite-design.md`（段 1）、規則 `docs/superpowers/specs/2026-12-01-dystopia-rust-monolith-architecture-design.md`、Web Push の形 `docs/superpowers/specs/2026-12-05-dystopia-rust-notifications-design.md`。挙動の仕様は Ruby の `dystopia/monolith/slices/messaging` と `dystopia/docs/features/messages.md`。

## Global Constraints

- コードの識別子・コメントは英語、docs の見出しは英語・本文は日本語（1 文 1 行、箇条書きは要点 1 文で補足は下の階層）。
- commit は `git commit -s` で、commit message と PR は `~/.githooks/commit-msg` と `gh-guard` の規則に従う。PR の本文は `~/.claude/hooks/gh-guard.py template pr` のテンプレートで書く。
- コードのコメントは 1 行で Why not だけを書き、タスクや修正に触れない。
- 新しい依存を足さない。
- 挙動・status の code と文言・error-reason の metadata は Ruby と同じにする（Ruby の `grpc/messaging_handler.rb` から写す）。
- 土台の設計の規則（`use_cases/` には use case だけ、port 1 回 = 1 transaction、`Clock` を使い `Utc::now()` を呼ばない、エラーの写しに `_` を使わない、テストは `tests/integration/`、テストのためだけに公開しない）に従う。
- Rust の検証は `cargo fmt --all --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace`（`dystopia/server` で、test DB を migrate 済みで）。
- PR は Draft で作る。stack は `gh stack add` と `gh stack submit --auto` で積む。

## Review Focus

- 鍵のある相手（フォローの承認が要る相手）に、承認されていないゲストが送ると `FAILED_PRECONDITION` と error-reason `follow_required` になり、キャストは承認なしで送れること → Task 1 の `send_restriction_lets_casts_through_and_requires_approval_from_guests` と Task 4 の `send_message_maps_follow_required_with_reason`。
- どちらの向きのブロックでも送れないこと → Task 1 の `send_restriction_blocks_either_direction`。
- 空白だけの本文（全角スペースや改行だけ）を送れないこと → Task 1 の `content_of_only_whitespace_is_empty`。
- 相手が見えなくなった（退会・無効化）スレッドでは、相手の名前を出さず、未読を 0 にし、送信の制限が `COUNTERPART_UNAVAILABLE` になること → Task 3 の `get_thread_hides_an_unavailable_counterpart`。
- メッセージを送ると、相手の端末に Web Push を 1 回送り、送れなくてもメッセージは保存されること → Task 3 の `send_message_pushes_once_and_keeps_the_message_when_push_fails`。

---

## Stack

- `docs/dystopia-rust-messaging`（この plan）の上に、Task 1〜5 のブランチを `gh stack` で 1 列に積む。
- worktree は `.worktrees/docs-dystopia-rust-messaging` の 1 つを使う。

### Task 1: Messaging rules

**Branch:** `feat/dystopia-rust-messaging-domain`

**Files:**
- Create: `crates/domain/src/messaging/{mod.rs, values/{mod.rs, thread_id.rs, message_id.rs, message_content.rs, thread_pair.rs}, policies/{mod.rs, send_restriction.rs}}`
- Test: `crates/domain/tests/integration/messaging/...`

**Interfaces:**
- Produces:
  - `ThreadId`・`MessageId`（既存の ID 型と同じ形）。
  - `MessageContent::parse(&str) -> Option<MessageContent>`（空白だけなら `None`。空白は Unicode の White_Space で、Ruby の `Text.blank?` と同じ。本文はそのまま保存する）。
  - `ThreadPair::new(a: ProfileId, b: ProfileId) -> ThreadPair`（`profile_a` が小さい方。Ruby の `minmax` と同じく、小文字の UUID の文字列の順）、`counterpart_of(viewer) -> Option<ProfileId>`（参加者でなければ `None`）。
  - `SendRestriction { Blocked, FollowRequired }`、`send_restriction::decide(blocked_either_way: bool, sender_is_cast: bool, sender_follows_recipient_approved: bool) -> Option<SendRestriction>`（Ruby の `SendRestriction` と `AuthorizeMessage`）。

- [ ] **Step 1: 失敗するテストを書く** — `send_restriction_spec.rb`・`authorize_message_spec.rb` の場合と、次を足す。
  - `send_restriction_blocks_either_direction`
  - `send_restriction_lets_casts_through_and_requires_approval_from_guests`
  - `content_of_only_whitespace_is_empty`（`"\u{3000}\n\t"` は `None`、`" a "` は `Some` で値は `" a "`）
  - `thread_pair_orders_like_ruby_minmax`
- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: Global Constraints の 3 つのコマンド。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): add messaging rules"`、`gh stack add`・`gh stack submit --auto`、自分の PR の本文だけを書き直す。

### Task 2: Messaging repository

**Branch:** `feat/dystopia-rust-messaging-repository`

**Files:**
- Create: `crates/application/src/messaging/{mod.rs, ports/{mod.rs, messaging_repository.rs}}`
- Create: `crates/infrastructure/src/postgres/messaging/{mod.rs, messaging_repository.rs}`
- Create: `crates/testing/src/messaging/fake_messaging_repository.rs`
- Test: `crates/infrastructure/tests/integration/postgres/messaging/...`

**Interfaces:**
- Consumes: Task 1 の型、`Cursor`・`Listed`、`postgres/cursor.rs`。
- Produces（Ruby の `messaging_repository.rb` のメソッドと 1 対 1。port のファイルに置く）:
  - `Thread { id: ThreadId, pair: ThreadPair, last_message_at: Option<DateTime<Utc>>, created_at, updated_at }`、`Message { id, thread_id, sender: ProfileId, content: String, created_at }`。
  - `MessagingRepository`: `upsert_thread(pair, now) -> Thread`、`find_thread(id) -> Option<Thread>`、`insert_message(thread, sender, content, now) -> Message`（スレッドの `last_message_at` も同じ transaction で更新するなら Ruby と同じにする）、`last_message(thread) -> Option<Message>`、`unread_count(thread, profile) -> i32`、`list_threads(profile, after: Option<&Cursor>, limit) -> Vec<Listed<Thread>>`（カーソルは Ruby と同じ `{"last_message_at", "id"}`）、`list_messages(thread, after, limit) -> Vec<Listed<Message>>`（カーソルは `{"created_at", "id"}`）、`message_in_thread(thread, message) -> bool`、`upsert_read_state(thread, profile, last_read: Option<MessageId>, now)`、`counterpart_ids(profile) -> Vec<ProfileId>`、`total_unread_count(profile, senders: &[ProfileId]) -> i32`。
  - 並びとカーソルの条件は Ruby の repository と同じにする。`list_*` は `limit` 件まで返し、use case が `limit + 1` を渡す。

- [ ] **Step 1: 失敗するテストを書く** — 各メソッドの SQL を Postgres で確かめ、Ruby のカーソルの固定値を読む `list_threads_reads_ruby_cursors` と `list_messages_reads_ruby_cursors` を含める。
- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: Global Constraints の 3 つのコマンド。書き込みは `messaging.*` の表だけ。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): add the messaging repository"`。

### Task 3: Messaging use cases

**Branch:** `feat/dystopia-rust-messaging-use-cases`

**Files:**
- Create: `crates/application/src/messaging/use_cases/{mod.rs, send_message.rs, list_threads.rs, get_or_create_thread.rs, get_thread.rs, list_messages.rs, mark_read.rs, get_total_unread_count.rs}`
- Create（足りなければ）: `crates/application/src/social/use_cases/follows_approved.rs`（`FollowRepository::approved_followees` の上の use case）
- Test: `crates/application/tests/integration/messaging/use_cases/...`

**Interfaces:**
- Consumes: Task 1・2、profile の `GetVisibleProfile`・`GetVisibleRole`・`ListVisibleProfileIds`、social の `ListBlockedProfileIds`、notifications の `SendPush`（`SendPushInput { recipient, kind: NotificationType::Message, actor, post_id: None, thread_id: Some(thread id), excerpt: Some(content) }`）。
- Produces: Ruby の同名の use case と同じ入力・結果・エラー（エラーは use case ごとの enum。`SendMessage` は `EmptyContent`・`RecipientUnresolved`・`SelfMessage`・`FollowRequired`・`Blocked`・`ThreadMembership`・`ThreadNotFound`・`Port`）。`ListThreads` は `limit` 0 で 20・上限 50、`ListMessages` は 0 で 50・上限 100（Ruby の handler と `normalize_limit`）。

- [ ] **Step 1: 失敗するテストを書く** — Ruby の `send_message_spec.rb`・`get_or_create_thread_spec.rb`・`get_thread_spec.rb`・`list_threads_spec.rb`・`get_total_unread_count_spec.rb` を移し、次を足す。
  - `get_thread_hides_an_unavailable_counterpart`（相手が見えないとき、`counterpart` は `None`、`hidden_sender_profile_id` は相手の ID、未読は 0、制限は `CounterpartUnavailable`）
  - `send_message_pushes_once_and_keeps_the_message_when_push_fails`（偽の `PushSender` が `Failed` を返しても、メッセージは保存され、成功を返す）
  - `send_message_checks_in_ruby_order`（空の本文 → 宛先の解決 → 自分宛て → 宛先が見えるか → 制限 の順）
- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: Global Constraints の 3 つのコマンド。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): add messaging use cases"`。

### Task 4: Messaging gRPC and composition

**Branch:** `feat/dystopia-rust-messaging-grpc`

**Files:**
- Modify: `bin/codegen`（`messaging` を足す）、`crates/presentation/src/grpc/stub/`（`messaging.v1` の生成物だけ）
- Create: `crates/presentation/src/grpc/messaging/{mod.rs, handlers/{mod.rs, messaging_handler.rs}, presenters/{mod.rs, messaging_presenter.rs}}`
- Create: `crates/server/src/composition/messaging.rs`、Modify: `crates/server/src/composition/mod.rs`
- Modify: `dystopia/e2e/bin/stack`（`SERVER_SERVICES` に `messaging`）、`.github/workflows/dystopia-server-test.yaml`（paths に `proto/dystopia/messaging/**`）、`dystopia/docs/README.md`・`dystopia/server/README.md`・`dystopia/e2e/README.md` の server が提供するサービスの記述
- Test: `crates/presentation/tests/integration/grpc/messaging/...`、`crates/server/tests/integration/messaging.rs`

**Interfaces:**
- Consumes: Task 3 の use case。
- Produces: `MessagingServiceServer<MessagingHandler>` を `composition::server` で `add` する。messaging は notifications の `SendPush` を受け取るので、組み立ては notifications の後に置く。

- [ ] **Step 1: stub を生成する** — Run: `./bin/codegen` → `messaging.v1` の stub だけが増え、既存の stub に差分がない。
- [ ] **Step 2: 失敗するテストを書く** — Ruby の `rpc_wiring_spec.rb`（12 件）を移し、次を足す。
  - `send_message_maps_follow_required_with_reason`（`FAILED_PRECONDITION`、error-reason `follow_required`）
  - `every_use_case_error_maps_to_ruby_status`
- [ ] **Step 3〜4: 実装 → 通す** — Run: Global Constraints の 3 つのコマンドと、`dystopia/e2e/bin/stack up` の上で `cd dystopia/e2e && pnpm test`（全部 PASS、Rust のログに `messaging.v1.messaging_service` があり、monolith のログに messaging の要求がない）。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): serve messaging.v1.MessagingService"`。

### Task 5: Serve messaging from the Rust server in production

**Branch:** `feat/dystopia-route-messaging-to-server`

**Files:**
- Modify: `dystopia/lambda/aws/modules/lambda.tf`（`SERVER_SERVICES = "media,review,notifications,messaging"`）、`dystopia/lambda/aws/modules/tests/hosting.tftest.hcl`、本番の向け先を書いた docs の文

- [ ] **Step 1: tftest の assert を変えて失敗を確かめる** — Run: `tofu test`。
- [ ] **Step 2: `lambda.tf` と docs を直して通す** — Run: `tofu test` → 全部 pass。
- [ ] **Step 3: commit・積む** — `git commit -s -m "feat(dystopia/lambda): serve messaging from the Rust server"`。PR の Affected Areas に、merge 後の確かめ方（Task 6）を書く。

### Task 6: Check in production

この作業はユーザーと一緒に行う。

- [ ] **Step 1: Task 1〜5 が merge され、デプロイが成功し、Rust の起動ログに `serving on` があることを確かめる。**
- [ ] **Step 2: ユーザーに画面で使ってもらう**（ゲストから panicboat にメッセージを送る、スレッドの一覧と中身を開く、既読にする、未読の数を見る）。panicboat の端末に Web Push が届くかも見てもらう。
- [ ] **Step 3: ログを確かめる**（読み取りだけ）: `messaging.v1.messaging_service` の RPC がすべて OK、`Unexpected error` と `Failed to deliver` が 0 件、monolith に messaging の要求が 0 件。
- [ ] **Step 4: #2092 に、messaging を移し、Rust から Web Push を送ったことを報告する。**
