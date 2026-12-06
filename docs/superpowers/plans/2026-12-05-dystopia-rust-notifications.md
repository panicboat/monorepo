# Dystopia Rust Notifications Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `notifications.v1.NotificationService` の 11 個の RPC と Web Push を送る use case を Rust に作り、本番の通知を Rust に向ける。

**Architecture:** 土台の設計の層（domain → application → infrastructure / presentation → server）に notifications を足す。Web Push は `infrastructure/src/web_push` に、`aws-lc-rs` の暗号と `hyper` 1.x の送信で書く。層ごとの PR を stack に積み、本番の切り替えは最後の小さい PR にする。

**Tech Stack:** Rust（tonic・prost・sqlx・aws-lc-rs・hyper・hyper-util・hyper-rustls）、Postgres、OpenTofu、Next.js（変更なし）。

**Spec:** `docs/superpowers/specs/2026-12-05-dystopia-rust-notifications-design.md`（全体は `docs/superpowers/specs/2026-12-04-dystopia-rust-rewrite-design.md`、規則は `docs/superpowers/specs/2026-12-01-dystopia-rust-monolith-architecture-design.md`）

## Global Constraints

- コードの識別子・コメント・commit message は英語、docs の見出しは英語・本文は日本語（1 文 1 行、箇条書きは要点 1 文で補足は下の階層）。
- commit は `git commit -s`、`Co-Authored-By` は付けない。
- コードのコメントは 1 行で Why not だけを書き、タスクや修正に触れない。
- 一時的な実装は `// TODO:`、フォールバックは `// FALLBACK:`、エラーの握りつぶしは `// SILENT:` を付ける。
- 新しい依存は、`aws-lc-rs`・`hyper`（1.x）・`hyper-util`・`hyper-rustls`・`http-body-util`・`webpki-roots`・`bytes`（どれも lockfile にある版）だけを、`infrastructure` に足してよい（ユーザーが承認した）。`domain` と `application` には足さない。
- 挙動・status の code と文言は Ruby（`dystopia/monolith/slices/notifications`）と同じにする。仕様は `dystopia/docs/features/notifications.md`。
- 土台の設計の規則（`use_cases/` には use case だけ、port 1 回 = 1 transaction、`Clock` を使い `Utc::now()` を呼ばない、エラーの写しに `_` を使わない、テストは `tests/integration/`）に従う。
- Rust の検証は `cargo fmt --all --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace`（`dystopia/server` で、test DB を migrate 済みで）。
- PR は Draft で作り、`panicboat/.github` のテンプレートに従う。stack は `gh stack add` と `gh stack submit --auto` で積む。

## Review Focus

- 暗号化が RFC 8291 と 1 バイトでも違うと、どの端末にも届かない → Task 2 の `encrypts_the_rfc8291_appendix_a_example`。
- VAPID の PEM が本番と同じ形（`EC PRIVATE KEY`、OpenTofu の `tls_private_key` が出す形）で読めないと、起動できない → Task 2 の `reads_an_ec_private_key_pem_from_opentofu`。
- 送信先が時間内に答えないとき、3 秒で諦めて「失敗」にし、元の操作を止めない → Task 2 の `times_out_after_three_seconds`。
- 同じ endpoint に別のアカウントの購読があるときに、登録で消すこと（端末の引き継ぎ）→ Task 3 の `upsert_removes_other_accounts_on_the_same_endpoint`。
- プロフィールのない呼び出し元が `GetPushConfig` を呼べること → Task 5 の `push_config_needs_only_an_account`。

---

## Stack

- `docs/dystopia-rust-notifications`（設計書と plan）の上に、Task 1〜6 のブランチを `gh stack` で 1 列に積む。
- worktree は `.worktrees/docs-dystopia-rust-notifications` の 1 つを使う。
- 各 Task の最後に `gh stack add <branch>` で積み、`gh stack submit --auto` で Draft の PR を作り、自分の PR の本文だけをテンプレートで書き直す。

### Task 1: Notification rules

**Branch:** `feat/dystopia-rust-notifications-domain`

**Files:**
- Create: `crates/domain/src/notifications/{mod.rs, values/{mod.rs, notification_id.rs, notification_type.rs, preferences.rs, push_endpoint.rs, push_key.rs}, policies/{mod.rs, push_message.rs}}`
- Modify: `crates/domain/src/lib.rs`
- Test: `crates/domain/tests/integration/notifications/...`

**Interfaces:**
- Produces:
  - `NotificationId`（`parse(&str) -> Option<Self>`、`new(Uuid)`、`as_uuid()`、`Display`。既存の ID 型と同じ形）。
  - `NotificationType { Like, Comment, Reply, FollowRequest, Follow, Mention, Quote, Message }`、`parse(&str)`・`as_str()`（`"like"`・`"comment"`・`"reply"`・`"follow_request"`・`"follow"`・`"mention"`・`"quote"`・`"message"`）。
  - `Preferences { comment, like, reply, follow, mention, quote, message, footprint_unread_badge, footprints_record_my_visits: bool }`、`Preferences::default()` はすべて `true`、`allows(kind: NotificationType) -> bool`（Ruby の `PREFERENCE_FIELD_BY_KIND`。`FollowRequest` と `Follow` は `follow`）。
  - `PushEndpoint::parse(&str) -> Option<PushEndpoint>`（Ruby の `allowed_endpoint?`。https・ポート 443・userinfo なし・2048 文字以内・許可するホスト `fcm.googleapis.com`・`web.push.apple.com`・`updates.push.services.mozilla.com` と、末尾 `.push.apple.com`・`.push.services.mozilla.com`・`.notify.windows.com`。ホストは小文字にして比べる）。
  - `PushKey::parse(&str) -> Option<PushKey>`（`^[A-Za-z0-9_-]{1,256}={0,2}$`）。
  - `push_message::build(input: PushMessageInput) -> PushMessage`、`PushMessage { title, body, url: String }`（Ruby の `BuildPushMessage` と同じ。定型文・100 文字の抜粋と `…`・遷移先のパスと `/notifications` への FALLBACK・`ERB::Util.url_encode` と同じ符号化）。
    - `PushMessageInput { kind, actor: PushProfile, recipient: PushProfile, shared_device: bool, post_id: Option<String>, thread_id: Option<String>, excerpt: Option<String> }`、`PushProfile { id: ProfileId, username: Option<String>, display_name: String }`。

- [ ] **Step 1: 失敗するテストを書く** — Ruby の `build_push_message_spec.rb`（8 件）と `register_push_subscription_spec.rb` の検査の場合を移し、次を足す。
  - `endpoint_rejects_other_ports_userinfo_and_hosts`（`https://fcm.googleapis.com:8443/x`、`https://u:p@fcm.googleapis.com/x`、`https://evil.example.com/x`、`http://fcm.googleapis.com/x` は `None`、`https://FCM.googleapis.com/x` は `Some`）
  - `excerpt_counts_characters_and_collapses_spaces`（全角 101 文字は 100 文字＋`…`、改行と連続空白は 1 つの空白）
  - `url_encodes_like_erb_url_encode`（`username` に空白・`/`・日本語を含む場合の `to` と `profile` の値）
- [ ] **Step 2: 失敗を確かめる** — Run: `cargo test -p domain --test integration notifications` → コンパイルエラー。
- [ ] **Step 3: 実装する**
  - パスの部品（投稿の ID・ユーザー名・スレッドの ID）は、Ruby の `ERB::Util.url_encode` と同じく、英数字と `-._~` 以外を大文字の `%XX` にする。
  - クエリ（`profile` と `to`）は、Ruby の `URI.encode_www_form` と同じく、英数字と `*-._` 以外を `%XX` にし、空白は `+` にする。
    - `to` はすでに符号化したパスなので、`%` も `%25` になる（Ruby と同じ）。
- [ ] **Step 4: 通す** — Run: Global Constraints の 3 つのコマンド。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): add notification rules"`。

### Task 2: Web Push sender

**Branch:** `feat/dystopia-rust-web-push`

**Files:**
- Create: `crates/application/src/notifications/{mod.rs, ports/{mod.rs, push_sender.rs}}`
- Create: `crates/infrastructure/src/web_push/{mod.rs, encryption.rs, vapid.rs, web_push_sender.rs}`
- Modify: workspace の `Cargo.toml` と `crates/infrastructure/Cargo.toml`（Global Constraints の crate）
- Create: `crates/testing/src/notifications/fake_push_sender.rs`
- Test: `crates/infrastructure/tests/integration/web_push/...`

**Interfaces:**
- Produces（port のファイルに置く）:
  - `PushTarget { endpoint: String, p256dh: String, auth: String }`、`Urgency { Normal, High }`、`DeliveryOutcome { Delivered, Gone, Failed }`。
  - `PushDelivery { target: PushTarget, payload: String }`。
  - `PushSender: Send + Sync`（`#[async_trait]`）: `deliver_all(&self, deliveries: Vec<PushDelivery>, urgency: Urgency) -> Vec<DeliveryOutcome>`（並べて送り、すべての結果を入力と同じ順で返す）、`public_key(&self) -> String`（base64url、padding なし）。
    - 並べて送る処理を `infrastructure` に置くため（`application` は `tokio` を使えない）。
- Produces（infrastructure）:
  - `WebPushSender::new(private_key_pem: &str, subject: String) -> Result<WebPushSender, VapidKeyError>`。
  - `WebPushSender::with_connector(...)`（テストで HTTP の接続先を差し替える口。本番は `hyper-rustls` と `webpki-roots`）。

挙動:

- 暗号化は RFC 8291 の `aes128gcm`（レコードの大きさ 4096、鍵の導出は RFC 8291 の 3.4）。
- 署名は RFC 8292 の ES256 の JWT（`aud` は endpoint の scheme と host、`exp` は今から 12 時間、`sub` は subject）を `Authorization: vapid t=<jwt>, k=<公開鍵>` で送る。
- 送信は POST、`Content-Encoding: aes128gcm`、`Content-Type: application/octet-stream`、`TTL: 86400`、`Urgency: normal|high`。
- 2xx は `Delivered`、404 と 410 は `Gone`、それ以外の状態と接続の失敗と 3 秒の時間切れは `Failed`（`eprintln!` に 1 行の警告を出し、`// SILENT:` を付ける）。
- 時刻は呼び出し側の `Clock` ではなく、送る直前の時刻を使ってよい。
  - `infrastructure` は `Utc::now()` を呼んでよい層である。

- [ ] **Step 1: 失敗するテストを書く**
  - `encrypts_the_rfc8291_appendix_a_example`（RFC 8291 Appendix A の鍵・salt・平文から、同じ本文のバイト列になる。送り手の一時的な鍵と salt を渡せる内部の関数を使う）
  - `reads_an_ec_private_key_pem_from_opentofu`（`-----BEGIN EC PRIVATE KEY-----` の PEM を読み、公開鍵が 65 バイトの非圧縮点の base64url になる）
  - `rejects_an_unreadable_pem`
  - `signs_a_vapid_jwt_the_public_key_verifies`（`aud`・`exp`・`sub` の値と、署名の検証）
  - `sends_the_web_push_headers`（ローカルの HTTP のサーバーで受け、ヘッダーと本文の長さを確かめる）
  - `maps_404_and_410_to_gone_and_others_to_failed`
  - `times_out_after_three_seconds`（答えないサーバーに送り、`Failed` が 3〜4 秒で返る）
- [ ] **Step 2: 失敗を確かめる** — Run: `cargo test -p infrastructure --test integration web_push` → コンパイルエラー。
- [ ] **Step 3: 実装する**
- [ ] **Step 4: 通す** — Run: Global Constraints の 3 つのコマンド。アーキテクチャの検査（`architecture.rs`）も通ること。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): send Web Push with RFC 8291 encryption and VAPID"`。

### Task 3: Notification repositories

**Branch:** `feat/dystopia-rust-notifications-repositories`

**Files:**
- Create: `crates/application/src/notifications/ports/{notification_repository.rs, preference_repository.rs, push_subscription_repository.rs}`
- Create: `crates/infrastructure/src/postgres/notifications/{mod.rs, notification_repository.rs, preference_repository.rs, push_subscription_repository.rs}`
- Create: `crates/testing/src/notifications/{fake_notification_repository.rs, fake_preference_repository.rs, fake_push_subscription_repository.rs}`
- Test: `crates/infrastructure/tests/integration/postgres/notifications/...`

**Interfaces:**
- Consumes: Task 1 の型、application の `Cursor`・`Listed`。
- Produces（port のファイルに置く。Ruby の同名の repository のメソッドと 1 対 1）:
  - `Notification { id, recipient: ProfileId, kind: NotificationType, target_resource_id: String, actor_count: i32, latest_actor: ProfileId, latest_event_at: DateTime<Utc>, read_at: Option<DateTime<Utc>>, target_post_id: Option<String> }`。
  - `NotificationRepository`: `list(recipient, after: Option<&Cursor>, limit: u32) -> Vec<Listed<Notification>>`（`latest_event_at DESC, id DESC`。カーソルは Ruby の `CursorPagination` と同じ形 `{"created_at": <latest_event_at>, "id": <uuid>}`）、`unread_actor_ids(recipient) -> Vec<ProfileId>`、`count_unread(recipient, actors: &[ProfileId]) -> i32`、`mark_read(id, recipient, now) -> bool`、`mark_all_read(recipient, now) -> i32`。
  - `PreferenceRepository`: `find(profile) -> Option<Preferences>`、`upsert(profile, &Preferences, now) -> Preferences`。
  - `PushSubscription { endpoint, p256dh, auth: String, account: AccountId, profile: ProfileId }`。
  - `PushSubscriptionRepository`: `upsert(account, profile, endpoint, p256dh, auth, now)`（1 transaction で、同じ endpoint の別のアカウントの購読を消し、同じ endpoint の残りの鍵をそろえ、登録する）、`list_by_profile(profile) -> Vec<PushSubscription>`（`created_at, id` の順）、`profile_counts_by_endpoint(profiles: &[ProfileId], endpoints: &[String]) -> HashMap<String, i64>`、`subscribed(profile, endpoint) -> bool`、`delete_for_profile(profile, endpoint)`、`release_endpoint(account, endpoint)`、`delete_by_endpoint(endpoint)`。

- [ ] **Step 1: 失敗するテストを書く** — Ruby の `push_subscription_repository_spec.rb`（10 件）を移し、次を足す。
  - `upsert_removes_other_accounts_on_the_same_endpoint`
  - `list_pages_by_latest_event_and_reads_ruby_cursors`（Ruby の `encode_cursor` が出す文字列を固定値で読む）
  - `count_unread_counts_only_listed_actors`
- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: Global Constraints の 3 つのコマンド。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): add notification repositories"`。

### Task 4: Notification use cases

**Branch:** `feat/dystopia-rust-notifications-use-cases`

**Files:**
- Create: `crates/application/src/notifications/use_cases/{mod.rs, list_notifications.rs, get_unread_count.rs, mark_read.rs, mark_all_read.rs, get_preferences.rs, update_preferences.rs, get_push_config.rs, register_push_subscription.rs, unregister_push_subscription.rs, get_push_subscription_status.rs, claim_push_endpoint.rs, send_push.rs}`
- Test: `crates/application/tests/integration/notifications/use_cases/...`

**Interfaces:**
- Consumes: Task 1〜3、profile の `ListVisibleProfileIds`・`SummarizeProfiles`（既存）。
- Produces:
  - 各 use case は Ruby の同名の use case と同じ入力・結果にする。プロフィールは `ProfileId`、アカウントは `AccountId`、ID の文字列は use case が解析する。
  - `ListNotifications::call(recipient, limit: i32, cursor: Option<Cursor>) -> NotificationPage { items: Vec<NotificationView>, next_cursor, has_more, unread_count: i32 }`。`limit` は 0 で 20、上限 50、`fill` で発火者が表示できない行を除く（Ruby の `ListNotifications`）。`NotificationView` は `Notification` と発火者の `Option<ProfileSummary>`。
  - `GetPushConfig::call() -> String`（送る口がなければ空文字）。
  - `RegisterPushSubscription::call(account, profile, endpoint: &str, p256dh: &str, auth: &str) -> Result<(), RegisterPushSubscriptionError>`（`Invalid` と `Port`）。
  - `MarkRead::call(recipient, id: &str)`：読めない ID は何もしない（Ruby は DB のエラーで INTERNAL になるが、狭い入力なので揃えない）。
  - `SendPush::call(SendPushInput { recipient: ProfileId, kind: NotificationType, actor: ProfileId, post_id: Option<String>, thread_id: Option<String>, excerpt: Option<String> })`：Ruby の `SendPush` と同じ条件・送り先・中身・「購読が無効」の削除。送る口がなければ何もしない。すべての購読を `PushSender::deliver_all` に 1 回で渡し、すべての結果を待ってから戻る。失敗しても呼び出し元にエラーを返さない。

- [ ] **Step 1: 失敗するテストを書く** — Ruby の `send_push_spec.rb`（12 件）・`get_unread_count_spec.rb`（5 件）・`list_notifications_spec.rb`・`update_preferences_spec.rb`・`register/unregister/claim/get_push_subscription_status` の spec の場合を移す。
- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: Global Constraints の 3 つのコマンド。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): add notification use cases"`。

### Task 5: Notification gRPC and composition

**Branch:** `feat/dystopia-rust-notifications-grpc`

**Files:**
- Modify: `bin/codegen`（`notifications` を足す）、`crates/presentation/src/grpc/stub/`（`notifications.v1` の生成物）
- Create: `crates/presentation/src/grpc/notifications/{mod.rs, handlers/{mod.rs, notification_handler.rs}, presenters/{mod.rs, notification_presenter.rs}}`
- Modify: `crates/presentation/src/grpc/shared/caller.rs`（`acting_account`）
- Create: `crates/server/src/composition/notifications.rs`、Modify: `crates/server/src/composition/mod.rs`、`crates/server/src/vars.rs`
- Modify: `dystopia/e2e/bin/stack`（`SERVER_SERVICES` に `notifications`）、`.github/workflows/dystopia-server-test.yaml`（paths に `proto/dystopia/notifications/**`）
- Test: `crates/presentation/tests/integration/grpc/notifications/...`、`crates/server/tests/integration/notifications.rs`

**Interfaces:**
- Consumes: Task 4 の use case。
- Produces: `acting_account(&request) -> Result<AccountId, Status>`（未ログインは `UNAUTHENTICATED`「Authentication required」）。`NotificationServiceServer<NotificationHandler>` を `composition::server` で `add` する。

挙動:

- `GetPushConfig` と `ClaimPushEndpoint` は `acting_account`、ほかは `acting_profile` で始める。
- `RegisterPushSubscription` の `Invalid` は `INVALID_ARGUMENT`「この端末の通知を登録できませんでした」。
- `Port` は `unexpected("notifications.v1.notification_service", error)`。
- presenter は Ruby の `notification_handler.rb` と同じ（`type` の enum、`latest_actor` は `ProfileSummaryPresenter`、`read_at` は既読のときだけ、`target_post_id` は無ければ空、`next_cursor` は無ければ空）。
- `Vars` は `VAPID_PRIVATE_KEY` と `VAPID_SUBJECT` を読む。どちらかが空なら送る口を作らず、PEM が読めなければ起動を失敗させる（`invalid configuration: ...`）。

- [ ] **Step 1: stub を生成する** — Run: `./bin/codegen` → `notifications.v1` の stub ができ、既存の stub に差分がない。
- [ ] **Step 2: 失敗するテストを書く** — Ruby の `preferences_rpc_spec.rb`・`push_subscription_rpc_spec.rb`（10 件）を移し、次を足す。
  - `push_config_needs_only_an_account`（プロフィールのない呼び出し元が公開鍵を受け取る）
  - `every_use_case_error_maps_to_ruby_status`
  - `startup_fails_on_an_unreadable_vapid_key`（`server` の startup のテスト）
- [ ] **Step 3〜4: 実装 → 通す** — Run: Global Constraints の 3 つのコマンドと、`dystopia/e2e/bin/stack up` の上で `cd dystopia/e2e && pnpm test`（全部 PASS、Rust のログに `notifications.v1.notification_service` がある）。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): serve notifications.v1.NotificationService"`。

### Task 6: Serve notifications from the Rust server in production

**Branch:** `feat/dystopia-route-notifications-to-server`

**Files:**
- Modify: `dystopia/lambda/aws/modules/lambda.tf`（`SERVER_SERVICES = "media,review,notifications"`）、`dystopia/lambda/aws/modules/tests/hosting.tftest.hcl`、`dystopia/lambda/README.md`

- [ ] **Step 1: tftest の assert を `media,review,notifications` にして、失敗を確かめる** — Run: `tofu test`。
- [ ] **Step 2: `lambda.tf` と README を直して通す** — Run: `tofu test` → 全部 pass。
- [ ] **Step 3: commit・積む** — `git commit -s -m "feat(dystopia/lambda): serve notifications from the Rust server"`。PR の Affected Areas に、merge 後の確かめ方（Task 7）を書く。

### Task 7: Check in production

この作業はユーザーと一緒に行う。

- [ ] **Step 1: Task 1〜6 が merge され、デプロイが成功し、確認の probe が通ったことを確かめる。**
- [ ] **Step 2: ユーザーに画面で使ってもらう**（通知の一覧、未読の数、既読、すべて既読、通知の設定の変更、「この端末で受け取る」のオンとオフ）。
- [ ] **Step 3: ログを確かめる**（読み取りだけ）: `notifications.v1.notification_service` の RPC がすべて出ていて OK、`Unexpected error` が 0 件、monolith に notifications の要求が 0 件。
- [ ] **Step 4: #2092 に、notifications を移したことを報告する。**
