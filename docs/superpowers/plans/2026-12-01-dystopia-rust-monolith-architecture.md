# Dystopia Rust Monolith Architecture Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `dystopia/server` を、層を crate に分けた Cargo の workspace に作り直し、media の 3 つの RPC を同じ挙動のまま移す。

**Architecture:** 今の 1 つの crate をそのまま `crates/server` に移し、`domain` → `application` → `infrastructure` → `presentation` の順に切り出す。各 Task の終わりで全テストが通る。最後に `server` を起動と組み立てだけにする。

**Tech Stack:** Rust 1.100.0、tonic 0.14、sqlx 0.9、aws-sdk-s3。新しい外部 crate は足さない。

**Spec:** `docs/superpowers/specs/2026-12-01-dystopia-rust-monolith-architecture-design.md`（Issue #2092）

## Global Constraints

- 作業場所は `.worktrees/feat-dystopia-rust-media-pilot`、ブランチは `feat/dystopia-rust-media-pilot`（PR #2093）。
- gRPC の応答（status・message・`error-reason`・各項目）、環境変数、ポート、access log の形、バイナリ名 `dystopia-server`、`target/release/dystopia-server` の場所を変えない。
- `dystopia/monolith/**`・`dystopia/frontend/**`・proto・migration を変えない。
- 外部 crate を足さない。workspace 内の crate 同士の依存と、既にある crate の feature は足してよい。
- 通常の依存: `domain` は `uuid`・`chrono`・`thiserror`・`regex`。`application` はそれに `domain`・`async-trait`。`infrastructure` と `presentation` の内部の依存は `domain`・`application` だけ。
- 公開する型は `values/mod.rs` などの `mod.rs` から re-export し、`domain::media::values::MediaKey` の形で使う。
- 1 ファイルに公開する主な型は 1 つ。役割のディレクトリは 1 ファイルでも作り、空のものは作らない。
- `use_cases`・`ports`・`domain` は `tonic`・`sqlx`・`aws_*`・stub を知らない。
- handler のエラーの `match` に `_ =>` を使わない。
- gRPC 越しの既存のテスト（`tests/integration/media/handler.rs`・`middleware.rs`・`startup.rs`）と `caller.rs` の assert の行を変えない（型が変わる行は、比べる値が同じなら書き換えてよい。報告に列挙する）。
- コードコメントは英語 1 行で Why not だけ。タスクや修正に触れない。
- コミットは `git commit -s`、`Co-Authored-By` を付けない。push と PR の操作は controller だけが行う。
- テスト DB は `monolith_test`（`TEST_DATABASE_URL`）。表を空にせず、自分で作った行だけを消す。
- 各 Task の最後に、`dystopia/server` で `cargo fmt --all --check`・`cargo clippy --locked --workspace --all-targets -- -D warnings`・`cargo test --locked --workspace` がすべて exit 0。
- 道具を手元に入れない（rbenv・brew・cargo install・bundle install を含む）。

## Review Focus

1. `x-user-id` が大文字の UUID のとき、プロフィールは解決され、S3 のタグには受け取った文字列がそのまま入る → Task 3 と Task 6 のテスト。
2. Ruby が書いた古い行（NULL の列、空文字のキー、`media/image/...` のキー、未知の `media_type`）を読んで落ちない → Task 4 のテスト。
3. middleware を通らない service は登録できず、handler を直接呼ぶと INTERNAL で拒否する → Task 5 のテスト。
4. DB が落ちているとき、応答にも標準エラーの本文以外にも DB の詳細が出ず、INTERNAL になる → Task 6 のテスト。
5. `application` の `Cargo.toml` に sqlx を足すと、CI が落ちる → Task 6 のテスト。

---

### Task 1: Workspace

**Files:**
- Create: `dystopia/server/crates/server/Cargo.toml`
- Modify: `dystopia/server/Cargo.toml`（workspace の定義だけにする）・`buf.gen.yaml`・`.github/workflows/dystopia-server-test.yaml`・`.github/workflows/deploy-dystopia-lambda.yaml`
- Move: `dystopia/server/src` → `crates/server/src`、`dystopia/server/tests` → `crates/server/tests`（`git mv`）

**Interfaces:**
- Produces: workspace `members = ["crates/*"]`、`default-members = ["crates/server"]`、`resolver = "3"`、`[workspace.package] edition = "2024"`、外部 crate の版はすべて `[workspace.dependencies]`。package `dystopia-server`（lib 名 `dystopia_server` と bin は今のまま）。

- [ ] **Step 1: `cargo test --locked -- --list` の名前の一覧を保存する**
- [ ] **Step 2: 移動し、workspace の `Cargo.toml` を書く。** `Cargo.lock` の外部 crate の版を変えない（`git diff Cargo.lock` に `version =` の変更が無い）。
- [ ] **Step 3: `buf.gen.yaml` の `out` を `crates/server/src/stub` にする。** `bin/codegen` が使える環境なら実行し、stub に差分が無いことを確かめる。
- [ ] **Step 4: CI を直す。** server-test の clippy と test に `--workspace`、fmt に `--all`。deploy の除外を `'!dystopia/server/crates/*/tests/**'` にする。
- [ ] **Step 5: `cargo build --release --locked` が `target/release/dystopia-server` を作り、テストの名前の一覧が Step 1 と同じことを確かめる**
- [ ] **Step 6: Commit** `refactor(dystopia/server): turn the server into a workspace`

---

### Task 2: Domain

**Files:**
- Create: `crates/domain/Cargo.toml`・`src/lib.rs`・`src/shared/{mod,uuid_format}.rs`・`src/identity/values/{mod,account_id}.rs`・`src/profile/values/{mod,profile_id}.rs`・`src/media/values/{mod,media_id,media_key,media_kind,upload_content_type}.rs`・`src/media/entities/{mod,media}.rs`（と各 `mod.rs`）
- Modify: `crates/server`（`types/uuid.rs` と `slices/media/key.rs` を消し、`domain` を使う）

**Interfaces（Produces）:**
- `domain::shared::uuid_format::parse(value: &str) -> Option<Uuid>`
- `AccountId`・`ProfileId`・`MediaId`: `Copy + Eq + Hash + Debug + Display`、`new(Uuid) -> Self`、`as_uuid(&self) -> Uuid`、`parse(&str) -> Option<Self>`。`MediaId::generate() -> MediaId`（v7）。
- `MediaKey`: `issue(profile: ProfileId, media: MediaId, filename: &str) -> MediaKey`、`issued_to(raw: &str, profile: ProfileId, media_id: &str) -> Option<MediaKey>`、`owned_by(raw: &str, profile: ProfileId) -> Option<MediaKey>`、`stored(raw: String) -> Option<MediaKey>`（空文字だけ `None`）、`as_str(&self) -> &str`
- `UploadContentType::parse(&str) -> Option<UploadContentType>`、`as_str`
- `enum MediaKind { Image, Video, Unknown }`: `name(&self) -> &'static str`（`image`・`video`・`unknown`）、`from_name(&str) -> MediaKind`（小文字にして比べる）
- `Media { id: MediaId, kind: MediaKind, filename: Option<String>, content_type: Option<String>, size_bytes: Option<i64>, key: Option<MediaKey>, thumbnail_key: Option<MediaKey>, created_at: DateTime<Utc>, uploader: Option<ProfileId>, owner: Option<AccountId> }`、`uploaded_by(&self, ProfileId) -> bool`、`files(&self) -> Vec<&MediaKey>`（本体、サムネイルの順）

`issued_to` の `media_id` は、受け取った文字列のまま渡す（大文字の ID と小文字のキーの組を、今と同じく拒否するため）。UUID かどうかは、呼ぶ前に `MediaId::parse` で確かめる。

- [ ] **Step 1: 失敗するテストを書く。** `key.rs` と `types/uuid.rs` の既存テストを移し（名前とアサーションの値を保つ）、次を足す。

```rust
#[test] fn refuses_an_issued_key_whose_case_differs_from_the_id()  // 大文字の media_id と小文字のキー → None
#[test] fn treats_only_an_empty_stored_key_as_absent()      // stored("") == None, stored("media/image/x.png") は Some
#[test] fn names_kinds_both_ways()                          // "IMAGE"→Image, "gif"→Unknown, Unknown.name()=="unknown"
#[test] fn lists_the_files_that_exist()                     // サムネイルなし → 1 件
#[test] fn is_uploaded_only_by_its_recorded_uploader()      // uploader None → false
```

- [ ] **Step 2: FAIL を確かめ、実装し、PASS を確かめる**
- [ ] **Step 3: `crates/server` を `domain` に切り替え、全テストが通ることを確かめる**
- [ ] **Step 4: Commit** `feat(dystopia/server): add the domain crate`

---

### Task 3: Application and fakes

**Files:**
- Create: `crates/application/`（`src/shared/{mod,port_error,clock}.rs`・`src/media/ports/{mod,media_repository,media_storage}.rs`・`src/media/use_cases/{mod,get_upload_url,register_media,delete_media}.rs`・`src/profile/ports/{mod,caller_profiles}.rs`・`src/profile/use_cases/{mod,resolve_caller}.rs`、`tests/media.rs`・`tests/profile.rs`）
- Create: `crates/testing/`（`src/lib.rs`・`fake_media_repository.rs`・`fake_media_storage.rs`・`fake_caller_profiles.rs`・`fixed_clock.rs`）

**Interfaces（Produces）:**
- `PortError(Box<dyn Error + Send + Sync>)`（Display は中身のもの）、`trait Clock: Send + Sync { fn now(&self) -> DateTime<Utc>; }`
- `trait MediaRepository { find(MediaId) -> Result<Option<Media>, PortError>; create(NewMedia) -> Result<Media, PortError>; delete(MediaId) -> Result<(), PortError> }`（async、`Send + Sync`）。`NewMedia { id, kind, filename: String, content_type: String, size_bytes: i64, key: MediaKey, thumbnail_key: Option<MediaKey>, uploader: ProfileId, owner: AccountId }`
- `trait MediaStorage { upload_url(&MediaKey, &UploadContentType) -> Result<String, PortError>; download_url(&MediaKey, DateTime<Utc>) -> Result<String, PortError>; delete(&MediaKey) -> Result<bool, PortError>; tag(&MediaKey, &[(&str, &str)]) -> Result<bool, PortError> }`
- `trait CallerProfiles { only_visible_of(AccountId) -> Result<Option<ProfileId>, PortError>; visible_owner_of(ProfileId) -> Result<Option<AccountId>, PortError> }`
- `ResolveCaller::new(Arc<dyn CallerProfiles>)`、`call(account: Option<String>, requested_profile: Option<String>) -> Result<Caller, PortError>`
- `Caller { account: Option<String>, profile: Option<ProfileId>, profile_denied: bool }`、`Caller::acting_profile(&self) -> Result<ActingProfile, CallerError>`、`enum CallerError { Unauthenticated, ProfileNotPermitted, ProfileRequired }`、`ActingProfile { account: AccountId, account_text: String, profile: ProfileId }`
- `GetUploadUrl::new(Arc<dyn MediaStorage>)`、`call(filename: &str, content_type: &str, profile: ProfileId) -> Result<IssuedUpload, GetUploadUrlError>`、`IssuedUpload { url, key: MediaKey, id: MediaId }`、エラー `InvalidInput`・`Port(PortError)`
- `RegisterMedia::new(repository, storage, clock)`、`call(RegisterMediaInput) -> Result<MediaView, RegisterMediaError>`。`RegisterMediaInput { acting: ActingProfile, media_id: String, key: String, kind: MediaKind, filename, content_type, size_bytes, thumbnail_key: Option<String> }`、`MediaView { media: Media, url: String, thumbnail_url: String }`（キーが無ければ `""`）、エラー `KeyNotIssued`・`UploadMissing`・`Port`
- `DeleteMedia::new(repository, storage)`、`call(id: &str, profile: ProfileId) -> Result<(), DeleteMediaError>`、エラー `NotFound`・`NotOwned`・`FileNotDeleted`・`Port`

規則と順序は今の `crates/server/src/slices/media/use_cases` と `grpc/caller.rs` のまま。タグの名前は `owner-account-id`、値は `account_text`。`testing` の偽物は、タグ・削除・失敗の指定（今の `FakeStorage` と同じ 4 つ）を記録・再現する。

- [ ] **Step 1: 失敗するテストを書く。** `tests/integration/media/use_cases.rs` の 12 本のうち、`invalid_owner` を除く 11 本を偽の port で書き直し（名前とアサーションの値を保つ）、`caller.rs` の 9 本の規則を偽の `CallerProfiles` で書く。次を足す。

```rust
#[tokio::test] async fn tags_with_the_account_text_as_received()   // account_text が大文字 → タグも大文字、owner は同じ AccountId
#[tokio::test] async fn tags_before_creating_and_creates_nothing_when_tagging_fails()
#[tokio::test] async fn presents_no_url_for_a_media_without_a_key()
#[tokio::test] async fn tries_every_file_before_answering_that_one_remains()
```

`InvalidOwner` は、プロフィールが決まった時点で `AccountId` があるので型として無くなる。報告に書く。

- [ ] **Step 2: FAIL を確かめ、実装し、PASS を確かめる**（DB を止めなくても、`application` の依存に sqlx が無いことで DB なしと分かる）
- [ ] **Step 3: Commit** `feat(dystopia/server): add the application crate with its ports`

---

### Task 4: Infrastructure

**Files:**
- Create: `crates/infrastructure/`（`src/postgres/{mod,connect}.rs`・`src/postgres/media/{mod,media_repository}.rs`・`src/postgres/profile/{mod,caller_profiles}.rs`・`src/s3/media/{mod,media_storage}.rs`・`src/local/media/{mod,media_storage}.rs`・`src/system/{mod,clock}.rs`、`tests/`）
- Create: `crates/testing/src/postgres.rs`（今の `tests/integration/support.rs` の `pool`・`database_url`・`Cleanup` など）

**Interfaces（Produces）:**
- `infrastructure::postgres::connect(url: &str) -> Result<PgPool, String>`（上限 2、文言は今のまま）
- `PgMediaRepository::new(PgPool)`、`PgCallerProfiles::new(PgPool)`、`S3MediaStorage::{new(bucket, region).await, with_client(client, bucket)}`、`LocalMediaStorage::new(app_url: String, uploads_dir: PathBuf)`、`SystemClock`

DB の行の型は `media_repository.rs` の非公開にし、`Media` に変換する。空文字のキーは `MediaKey::stored` で `None` にする。SQL は今のまま。

- [ ] **Step 1: 失敗するテストを書く。** `storage/{s3,local}.rs` のテスト、`media/repository.rs`・`profile.rs` を `crates/infrastructure/tests` に移す（名前とアサーションの値を保つ。空のキーを渡す `an_empty_key_has_no_download_url`・`s3_delete_and_tag_refuse_an_empty_key_without_calling_s3` は、空の `MediaKey` を作れないので消す。`local_delete_refuses_an_empty_key_and_reports_a_failed_removal` は空のキーの部分だけを消し、`local_delete_reports_a_failed_removal` にする。報告に書く）。次を足す。

```rust
#[tokio::test] async fn reads_a_row_ruby_wrote_with_nulls_and_an_unknown_kind()  // media_type "gif" → Unknown
#[tokio::test] async fn reads_an_empty_stored_key_as_absent()
#[tokio::test] async fn hides_the_database_error_type_behind_the_port_error()
```

- [ ] **Step 2: FAIL を確かめ、実装し、PASS を確かめる**
- [ ] **Step 3: Commit** `feat(dystopia/server): add the infrastructure crate`

---

### Task 5: Presentation

**Files:**
- Create: `crates/presentation/`（`src/grpc/media/{handlers,presenters}/{mod,media_handler | media_presenter}.rs`・`src/grpc/shared/{mod,access_log,caller,middleware,rpc_name,server,status}.rs`・`src/grpc/stub/`、`tests/`）
- Modify: `buf.gen.yaml`（`out: crates/presentation/src/grpc/stub`）

**Interfaces（Produces）:**
- `MediaHandler::new(GetUploadUrl, RegisterMedia, DeleteMedia)`
- `GrpcServer::new(Arc<ResolveCaller>)`、`add(service)`、`serve(SocketAddr) -> Result<(), String>`
- `Middleware::new(inner, Arc<ResolveCaller>, Arc<AccessLog>)`
- `grpc::shared::caller::acting_profile(&Request<T>) -> Result<ActingProfile, Status>`（`CallerError` を今の status・文言・`error-reason` に変える。`Caller` が無ければ INTERNAL）

要求に付けるのは `application` の `Caller`。`request_id` は middleware だけが持つ。presenter は `MediaView` を message に変えるだけで、URL を作らない。

- [ ] **Step 1: 失敗するテストを書く。** `middleware.rs` の 5 本と、`access_log`・`rpc_name`・`status`・`presenter`・`server`（`TCP_NODELAY`）のテストを移し、偽の port で次を足す。

```rust
#[tokio::test] async fn maps_every_use_case_error_to_its_status()  // 3 つの RPC の全エラー。Port → INTERNAL "Internal error"
#[tokio::test] async fn maps_every_caller_error_to_its_status_and_reason()
```

- [ ] **Step 2: FAIL を確かめ、実装し、PASS を確かめる**
- [ ] **Step 3: Commit** `feat(dystopia/server): add the presentation crate`

---

### Task 6: Server composition

**Files:**
- Create: `crates/server/src/composition/{mod,media,profile}.rs`・`crates/server/tests/{main,startup,media,caller,architecture}.rs`
- Modify: `crates/server/src/main.rs`・`crates/server/Cargo.toml`（bin だけにする）
- Delete: `crates/server/src/{lib.rs,database.rs,grpc,slices,types,stub}`・`crates/server/tests/integration`

**Interfaces:**
- Consumes: Task 2〜5 のすべて
- Produces: `composition::server(&Vars, &PgPool) -> Result<GrpcServer, VarError>`。storage の設定（`MEDIA_STORAGE`・`APP_URL`・`LOCAL_UPLOADS_DIR`・`MEDIA_BUCKET_NAME`・`MEDIA_BUCKET_REGION`）は `composition/media.rs` が読む。`vars.rs` は今のまま。

- [ ] **Step 1: 失敗するテストを書く。** `media/handler.rs` の 17 本を実際の Postgres と偽の storage で、`caller.rs` の 9 本を実際の Postgres で、`startup.rs` の 5 本をバイナリで残す。`storage/config.rs` の 6 本は `composition/media.rs` の中に移す。次を足す。

```rust
#[test] fn domain_and_application_depend_only_on_the_allowed_crates()
#[test] fn presentation_and_infrastructure_do_not_depend_on_each_other()
#[test] fn nothing_but_tests_depends_on_the_testing_crate()
```

`cargo metadata --no-deps --offline --format-version 1` の通常の依存を、Global Constraints の一覧と完全一致で比べる。

- [ ] **Step 2: FAIL を確かめ、組み立てを書き、古いコードを消し、PASS を確かめる**
- [ ] **Step 3: 検査が効くことを確かめる。** `application/Cargo.toml` に `sqlx` を足すと `domain_and_application_...` が落ちることを見て、元に戻す。
- [ ] **Step 4: テストの名前の一覧を Task 1 の一覧と比べ、消えた名前と理由をすべて報告に書く**
- [ ] **Step 5: Commit** `refactor(dystopia/server): compose the server from its layers`

---

### Task 6b: Test placement

- [ ] **Step 1: `src` の中のテストを、設計の Tests の節の規則どおり `tests/integration/` か `tests.rs` に移す。** テストの名前と比べる値を変えず、件数を減らさない。本番のコードはテストのブロックを失うだけにする。
- [ ] **Step 2: テストのファイルを直したとき、`cargo build` が何も再コンパイルしないことを確かめる**
- [ ] **Step 3: Commit** `refactor(dystopia/server): keep test code out of the source files`

---

### Task 7: Documents

**Files:**
- Modify: `dystopia/server/README.md`（Layout・Request Flow・Development）、`docs/superpowers/specs/2026-11-28-dystopia-rust-media-pilot-design.md`（Layout の節を、設計書への参照に差し替える）

- [ ] **Step 1: README の Layout を、crate の役割・使ってよい依存・置ける役割・テストの置き場所に書き直す。** 理由は設計書に任せて重複させず、リンクを置く。
- [ ] **Step 2: Request Flow の mermaid の図を crate ごとの box にし、`mermaid` の構文として成り立つことを、`npx` などで道具を入れずに読み合わせで確かめる**
- [ ] **Step 3: 古いパス（`src/slices`・`src/grpc`・`src/vars.rs`・`tests/integration`）を `git grep` し、plan と過去の spec 以外に残っていないことを確かめる**
- [ ] **Step 4: Commit** `docs(dystopia/server): describe the layers of the Rust server`

---

### Task 8: Verification and measurement（controller が行う）

- [ ] **Step 1: ブランチ全体のレビューと、その直し**
- [ ] **Step 2: `image_test.sh` が exit 0**
- [ ] **Step 3: `bin/stack up` の後、frontend の API route で、プロフィールなし 422・他人のプロフィール 403・種別違反 400・発行 200・ファイルなしの登録 422・登録 200・削除 `true`・再削除 `false`。`bin/stack down`**
- [ ] **Step 4: 2026-11-30 と同じ手順で、Ruby 4.0.10（YJIT なし・あり）と Rust を測り直す**
- [ ] **Step 5: 行数を数える。** テストと stub を除く Rust の行数を、crate ごとと、作り直す前（1,500 行）との差で出す。
- [ ] **Step 6: push し、PR の本文と #2092 の設計書のコメントを合わせ、CI の全チェックが通ることを確かめる**
