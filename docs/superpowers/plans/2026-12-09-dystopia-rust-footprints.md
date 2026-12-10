# Dystopia Rust Footprints Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `footprints.v1.FootprintsService` の 4 個の RPC を Rust に作り、本番の足跡を Rust に向ける。

**Architecture:** 土台の設計の層に footprints を足す。ブロック・プロフィール・通知の設定は、Rust にある use case（`ListBlockedProfileIds`・`GetVisibleProfile`・`ListVisibleProfileIds`・`SummarizeProfiles`・`GetPreferences`）を呼ぶ。層ごとの PR を stack に積み、本番の切り替えは最後の小さい PR にする。

**Tech Stack:** Rust（tonic・prost・sqlx）、Postgres、OpenTofu。新しい依存はない。

**Spec:** 全体の設計 `docs/superpowers/specs/2026-12-04-dystopia-rust-rewrite-design.md`（段 2）、規則 `docs/superpowers/specs/2026-12-01-dystopia-rust-monolith-architecture-design.md`。挙動の仕様は Ruby の `dystopia/monolith/slices/footprints` と `dystopia/docs/features/footprints.md`。

## Stage 2 Order

段 2 の中の順を、次のように決める（全体の設計で plan を書くときに決めてよいとした）。

1. footprints
2. schedule
3. karte
4. post
5. feed
6. bookmarks
7. discovery
8. report

- feed・bookmarks・discovery は、投稿を返すときに post の `ListPostsByIds`（投稿の組み立て）を呼ぶ。
  - post より先に移すと、post の読み出しのほぼ全部を最小限の use case として先に作ることになるため、post の後に置く。
- footprints・schedule・karte は、Rust にすでにある profile・social・notifications の use case でほぼ足りるため、先に置く。
  - schedule は post の表に書く（`post_repository`）ので、その部分だけ最小限の port を作る。
- report は、全体の設計どおり最後に置く。

## Global Constraints

- コードの識別子・コメントは英語、docs の見出しは英語・本文は日本語（1 文 1 行、箇条書きは要点 1 文で補足は下の階層）。
- commit は `git commit -s` で、commit message と PR は `~/.githooks/commit-msg` と `gh-guard` の規則に従う。PR の本文は `~/.claude/hooks/gh-guard.py template pr` のテンプレートで書く。
- コードのコメントは 1 行で Why not だけを書き、タスクや修正に触れない。
- 新しい依存を足さない。
- 挙動・status の code と文言は Ruby と同じにする（Ruby の `grpc/footprints_handler.rb` から写す）。
- 土台の設計の規則（`use_cases/` には use case だけ、port 1 回 = 1 transaction、`Clock` を使い `Utc::now()` を呼ばない、エラーの写しに `_` を使わない、テストは `tests/integration/`、テストのためだけに公開しない）に従う。
- Rust の検証は `cargo fmt --all --check`、`cargo clippy --locked --workspace --all-targets -- -D warnings`、`cargo test --locked --workspace`（`dystopia/server` で、test DB を migrate 済みで）。
- PR は Draft で作る。stack は `gh stack add` と `gh stack submit --auto` で積む。
- `PurgeProfile`（プロフィールの削除で足跡を消す）は作らない。
  - 呼ぶのは Ruby の profile で、表を共有しているので Ruby のまま正しく消える。段 3 の profile で作る。

## Review Focus

- 訪問先の ID が空・UUID でない・存在しないとき、記録せず空の応答を返すこと → Task 2 の `record_visit_ignores_an_unknown_visited_profile`。
  - Ruby は UUID でない文字列で DB のエラー（INTERNAL）になるが、利用者に見える挙動ではないので、messaging の宛先と同じく「見つからない」として扱う。
- 既読時刻ちょうどの訪問は既読、後の訪問は未読になること → Task 1 の `unread_is_strictly_after_the_last_read`。
- 一覧と未読数が、ブロック（どちら向きでも）と見えない訪問者（無効化・退会中）を同じように除くこと → Task 2 の `unread_count_matches_the_listed_visitors`。
- 見えない訪問者を除いて 1 ページが足りないとき、続きを取って埋め、`has_more` を除いた後の件数で決めること → Task 2 の `list_footprints_fills_a_page_past_hidden_visitors`。
- Ruby が出したカーソル（`{"created_at","id"}` に最終訪問日時を入れたもの）で 2 ページ目を読めること → Task 1 の `list_for_visited_reads_ruby_cursors`。

---

## Stack

- `docs/dystopia-rust-footprints`（この plan）の上に、Task 1〜4 のブランチを `gh stack` で 1 列に積む。
- worktree は `.worktrees/docs-dystopia-rust-footprints` の 1 つを使う。

### Task 1: Footprints rules and repository

**Branch:** `feat/dystopia-rust-footprints-repository`

規則が小さい（記録の判定と未読の判定だけ）ので、domain と repository を 1 枚にする。

**Files:**
- Create: `crates/domain/src/footprints/{mod.rs, values/{mod.rs, visit_id.rs}, policies/{mod.rs, visit_recording.rs, unread.rs}}`
- Create: `crates/application/src/footprints/{mod.rs, ports/{mod.rs, footprints_repository.rs}}`
- Create: `crates/infrastructure/src/postgres/footprints/{mod.rs, footprints_repository.rs}`
- Create: `crates/testing/src/footprints/fake_footprints_repository.rs`、Modify: `crates/testing/src/shared/postgres.rs`（`insert_visit`・`insert_footprint_read_state` と、`footprints.*` の行の後片付け）
- Test: `crates/domain/tests/integration/footprints/...`、`crates/infrastructure/tests/integration/postgres/footprints/...`

**Interfaces:**
- Produces:
  - `VisitId`（既存の ID 型と同じ形）。
  - `visit_recording::decide(is_self: bool, blocked_either_way: bool, visitor_records_visits: bool, visited_is_visible: bool) -> bool`（Ruby の `RecordVisit` の判定。`footprints.md` の記録条件の表）。
  - `unread::is_unread(last_visited_at: DateTime<Utc>, last_read: Option<DateTime<Utc>>) -> bool`（既読時刻がなければ未読、あれば `last_visited_at > last_read`）。
  - port（Ruby の `footprints_repository.rb` のメソッドと 1 対 1。削除の 2 つは除く）:
    - `Visit { id: VisitId, visitor: ProfileId, visited: ProfileId, last_visited_at: DateTime<Utc>, visit_count: i32 }`
    - `FootprintsRepository`: `upsert_visit(visitor, visited, now)`、`list_for_visited(visited, after: Option<&Cursor>, limit, excluded_visitors: &[ProfileId]) -> Vec<Listed<Visit>>`（並びは `last_visited_at DESC, id DESC`、カーソルは Ruby と同じ `{"created_at","id"}` に最終訪問日時を入れる）、`unread_visitor_ids(profile) -> Vec<ProfileId>`、`last_read_at(profile) -> Option<DateTime<Utc>>`、`mark_read(profile, now)`。
  - `list_for_visited` は `limit` 件まで返し、use case が `limit + 1` を渡す（messaging と同じ）。

- [ ] **Step 1: 失敗するテストを書く** — 次を含める。
  - `visit_recording_follows_the_rules_table`（表の各行）
  - `unread_is_strictly_after_the_last_read`（既読時刻なし → 未読、ちょうど → 既読、後 → 未読）
  - `upsert_visit_counts_revisits_on_one_row`（2 回で 1 行・回数 2・最終訪問日時が 2 回目の `now`）
  - `list_for_visited_orders_by_last_visit_and_excludes_visitors`
  - `list_for_visited_reads_ruby_cursors`（Ruby の `encode_cursor(created_at: …, id: …)` と同じ文字列の固定値）
  - `unread_visitor_ids_uses_the_read_state`
- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: Global Constraints の 3 つのコマンド。書き込みは `footprints.*` の表だけ。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): add the footprints repository"`、`gh stack add`・`gh stack submit --auto`、自分の PR の本文だけを書き直す。

### Task 2: Footprints use cases

**Branch:** `feat/dystopia-rust-footprints-use-cases`

**Files:**
- Create: `crates/application/src/footprints/use_cases/{mod.rs, record_visit.rs, list_footprints.rs, get_unread_count.rs, mark_read.rs}`
- Test: `crates/application/tests/integration/footprints/use_cases/...`

**Interfaces:**
- Consumes: Task 1、`ListBlockedProfileIds`・`GetVisibleProfile`・`ListVisibleProfileIds`・`SummarizeProfiles`・`GetPreferences`、`shared::visible_page::{fill, page_limit}`、`Clock`。
- Produces（エラーは use case ごとの enum で、どれも `Port` だけ）:
  - `RecordVisit::call(visitor: ProfileId, visited: &str) -> Result<(), RecordVisitError>`（`visited` を `ProfileId::parse` できなければ何もしない。判定は Ruby の順: 自分 → ブロック → 設定 → 訪問先が見えるか）。
  - `ListFootprints::call(viewer, limit: i32, cursor: Option<Cursor>) -> Result<FootprintPage, ListFootprintsError>`、`FootprintPage { footprints: Vec<FootprintView>, next_cursor, has_more }`、`FootprintView { visitor: ProfileSummary, last_visited_at, visit_count, is_unread }`（`page_limit` で 0 は 20、上限 50）。
  - `GetUnreadCount::call(profile) -> Result<i32, GetUnreadCountError>`、`MarkRead::call(profile) -> Result<(), MarkReadError>`。

- [ ] **Step 1: 失敗するテストを書く** — Ruby の `record_visit_spec.rb`・`list_footprints_spec.rb`・`get_unread_count_spec.rb`・`mark_read_spec.rb` を移し、次を足す。
  - `record_visit_ignores_an_unknown_visited_profile`（空・UUID でない・存在しない ID で、記録せず `Ok`）
  - `unread_count_matches_the_listed_visitors`（ブロックの両向きと、無効化・退会中の訪問者を、一覧と未読数の両方で除く）
  - `list_footprints_fills_a_page_past_hidden_visitors`
  - `list_footprints_reads_unread_before_mark_read`（一覧は既読時刻の更新の前の値で未読を決める）
- [ ] **Step 2〜4: 失敗 → 実装 → 通す** — Run: Global Constraints の 3 つのコマンド。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): add footprints use cases"`。

### Task 3: Footprints gRPC and composition

**Branch:** `feat/dystopia-rust-footprints-grpc`

**Files:**
- Modify: `bin/codegen`（`footprints` を足す）、`crates/presentation/src/grpc/stub/`（`footprints.v1` の生成物だけ）
- Create: `crates/presentation/src/grpc/footprints/{mod.rs, handlers/{mod.rs, footprints_handler.rs}, presenters/{mod.rs, footprint_presenter.rs}}`（訪問者は既存の `profile_summary_presenter` で写す）
- Create: `crates/server/src/composition/footprints.rs`、Modify: `crates/server/src/composition/mod.rs`
- Modify: `dystopia/e2e/bin/stack`（`SERVER_SERVICES` に `footprints`）、`.github/workflows/dystopia-server-test.yaml`（paths に `proto/dystopia/footprints/**`）、`dystopia/docs/README.md`・`dystopia/server/README.md`・`dystopia/e2e/README.md` の server が提供するサービスの記述
- Test: `crates/presentation/tests/integration/grpc/footprints/...`、`crates/server/tests/integration/footprints.rs`

**Interfaces:**
- Consumes: Task 2 の use case。
- Produces: `FootprintsServiceServer<FootprintsHandler>` を `composition::server` で `add` する。footprints は notifications の `GetPreferences` を使うので、組み立ては notifications の後に置く。

- [ ] **Step 1: stub を生成する** — Run: `./bin/codegen` → `footprints.v1` の stub だけが増え、既存の stub に差分がない。
- [ ] **Step 2: 失敗するテストを書く** — Ruby の `footprints_handler_spec.rb`（5 件）を移し、次を足す。
  - `every_use_case_error_maps_to_ruby_status`
  - `list_footprints_sends_last_visited_at_with_nanos`（Ruby の `to_proto_ts` と同じく秒とナノ秒）
- [ ] **Step 3〜4: 実装 → 通す** — Run: Global Constraints の 3 つのコマンドと、`dystopia/e2e/bin/stack up` の上で `cd dystopia/e2e && pnpm test`（全部 PASS、Rust のログに `footprints.v1.footprints_service` があり、monolith のログに footprints の要求がない）。
- [ ] **Step 5: commit・積む** — `git commit -s -m "feat(dystopia/server): serve footprints.v1.FootprintsService"`。

### Task 4: Serve footprints from the Rust server in production

**Branch:** `feat/dystopia-route-footprints-to-server`

**Files:**
- Modify: `dystopia/lambda/aws/modules/lambda.tf`（`SERVER_SERVICES = "media,review,notifications,messaging,footprints"`）、`dystopia/lambda/aws/modules/tests/hosting.tftest.hcl`、本番の向け先を書いた docs の文

- [ ] **Step 1: tftest の assert を変えて失敗を確かめる** — Run: `tofu test`。
- [ ] **Step 2: `lambda.tf` と docs を直して通す** — Run: `tofu test` → 全部 pass。
- [ ] **Step 3: commit・積む** — `git commit -s -m "feat(dystopia/lambda): serve footprints from the Rust server"`。PR の Affected Areas に、merge 後の確かめ方（Task 5）を書く。

### Task 5: Check in production

この作業はユーザーと一緒に行う。

- [ ] **Step 1: Task 1〜4 が merge され、デプロイが成功し、Rust の起動ログに `serving on` があることを確かめる。**
- [ ] **Step 2: ユーザーに、別のプロフィールのページを開くことと、足跡のページを開くことを頼む。**
- [ ] **Step 3: ログを読む** — Rust の access log に `footprints.v1.footprints_service` の 4 つの RPC が OK で届き、monolith に footprints の要求がなく、`Unexpected error` が 0 件であることを確かめる。DB（task 関数の `psql`）で `footprints.visits` と `footprints.read_states` の行を確かめる。
- [ ] **Step 4: #2092 に報告し、worktree と merge 済みのブランチを消す。**
