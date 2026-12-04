# Dystopia Rust Rewrite Stage 0 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** frontend の向け先を `SERVER_URL` と `SERVER_SERVICES` の 1 つの仕組みにまとめ、本番のクチコミを Rust のサーバーに向ける。

**Architecture:** frontend の gRPC の client は、サービスの名前（proto の package 名）で向け先を選ぶ。`SERVER_SERVICES` に名前があれば `SERVER_URL`、なければ `MONOLITH_URL` に向ける。仕組みの PR と、本番の一覧にクチコミを足す PR を分けて積む。

**Tech Stack:** TypeScript（Next.js の frontend、vitest）、OpenTofu（`dystopia/lambda`、`tofu test`）、bash（e2e のスタック）。

**Spec:** `docs/superpowers/specs/2026-12-04-dystopia-rust-rewrite-design.md`（Order の段 0、Routing の節）

## Global Constraints

- コードの識別子・コメント・commit message は英語、docs の見出しは英語・本文は日本語（1 文 1 行、箇条書きは要点 1 文で補足は下の階層）。
- commit は `git commit -s`、`Co-Authored-By` は付けない。
- コードのコメントは 1 行で Why not だけを書き、タスクや修正に触れない。
- frontend の検証は `pnpm exec vitest run` と `pnpm exec tsc --noEmit --incremental false`（ESLint は壊れているので使わない、tsc の終了コードはパイプせずに取る）。
- `dystopia/lambda` の検証は、`dystopia/lambda/aws/modules` で `tofu test`。
- 新しい依存は足さない。
- PR は Draft で作り、`panicboat/.github` のテンプレートに従う。

## Review Focus

- `SERVER_SERVICES` に知らない名前（打ち間違い）があるとき、黙って monolith に向けず、起動の時点で失敗すること → Task 1 の `rejects an unknown service name`。
- `SERVER_SERVICES` があるのに `SERVER_URL` がないとき、黙って monolith に向けず失敗すること → Task 1 の `requires SERVER_URL when a service is routed to the server`。
- `SERVER_SERVICES` の空白や空の要素（`"media, review,"`）で誤らないこと → Task 1 の `ignores blanks around service names`。
- post の 3 つの client（投稿・いいね・コメント）が同じ向け先になること → Task 1 の `routes every client of a service together`。
- 本番で media の向け先が変わらないこと（Task 1 の時点では `media` だけ）→ Task 1 の tftest。

---

## Stack

- 前提: #2127 が main に merge されていること。
  - merge されていなければ止めて報告する。
- `docs/dystopia-rust-rewrite`（設計書と plan）の上に、Task 1 と Task 2 のブランチを `gh stack` で積む。
  - worktree は `.worktrees/docs-dystopia-rust-rewrite` の 1 つを使う。
  - 始める前に `gh stack rebase` で main に揃える。

### Task 1: Route services by one setting

**Branch:** `feat/dystopia-server-services`

**Files:**
- Modify: `dystopia/frontend/src/lib/grpc-endpoints.ts`、`dystopia/frontend/src/lib/grpc-endpoints.test.ts`、`dystopia/frontend/src/lib/grpc.ts`、`dystopia/frontend/src/lib/grpc.test.ts`（新規）
- Modify: `dystopia/e2e/bin/stack`
- Modify: `dystopia/lambda/aws/modules/lambda.tf`、`dystopia/lambda/aws/modules/tests/hosting.tftest.hcl`
- Modify: `dystopia/docs/README.md`、`dystopia/lambda/README.md`、`dystopia/server/README.md`

**Interfaces:**
- Produces（`grpc-endpoints.ts`）:
  - `type ServiceName = "bookmarks" | "discovery" | "feed" | "footprints" | "identity" | "karte" | "media" | "messaging" | "notifications" | "post" | "profile" | "report" | "review" | "schedule" | "social"`（proto の package 名。billing は frontend に client がないので含めない）。
  - `monolithUrl(env: NodeJS.ProcessEnv): string`（今のまま）。
  - `serviceUrl(service: ServiceName, env: NodeJS.ProcessEnv): string`。
  - `mediaServiceUrl` と `reviewServiceUrl` は消す。

挙動:

- `SERVER_SERVICES` はカンマ区切りで、各要素の前後の空白を除き、空の要素は無視する。
- `service` が一覧にあれば `SERVER_URL` を返し、なければ `monolithUrl(env)` を返す。
- 一覧に `ServiceName` にない名前があれば、`Error` を投げる（message に名前を含める）。
- 一覧に 1 つでも名前があり、`SERVER_URL` が空なら、`Error` を投げる。
- `grpc.ts` は、URL ごとに transport を 1 つだけ作る（monolith と server の最大 2 つ）。
  - 各 client は `serviceUrl` の結果の transport を使う。
  - post の `PostService`・`LikeService`・`CommentService` は `"post"`、social の 2 つは `"social"` を使う。

- [ ] **Step 1: 失敗するテストを書く**（`grpc-endpoints.test.ts` を書き直す）

```ts
describe("serviceUrl", () => {
  it("sends a service to the monolith when it is not listed", () => {
    expect(serviceUrl("post", { NODE_ENV: "test", MONOLITH_URL: "http://127.0.0.1:50051", SERVER_URL: "http://127.0.0.1:50052", SERVER_SERVICES: "media" })).toBe("http://127.0.0.1:50051");
  });
  it("sends a listed service to the server", () => {
    expect(serviceUrl("review", { NODE_ENV: "test", MONOLITH_URL: "http://127.0.0.1:50051", SERVER_URL: "http://127.0.0.1:50052", SERVER_SERVICES: "media,review" })).toBe("http://127.0.0.1:50052");
  });
  it("ignores blanks around service names", () => {
    expect(serviceUrl("review", { NODE_ENV: "test", SERVER_URL: "http://s", SERVER_SERVICES: " media , review ," })).toBe("http://s");
  });
  it("falls back to the local monolith", () => {
    expect(serviceUrl("media", { NODE_ENV: "test" })).toBe("http://localhost:9001");
  });
  it("rejects an unknown service name", () => {
    expect(() => serviceUrl("media", { NODE_ENV: "test", SERVER_URL: "http://s", SERVER_SERVICES: "media,reviews" })).toThrow("reviews");
  });
  it("requires SERVER_URL when a service is routed to the server", () => {
    expect(() => serviceUrl("post", { NODE_ENV: "test", SERVER_SERVICES: "media" })).toThrow("SERVER_URL");
  });
});
```

`grpc.ts` は `transportFor(service: ServiceName): Transport` を export し、`grpc.test.ts` で次を確かめる。

- `routes every client of a service together`: `SERVER_SERVICES` が `"post"` のとき、`transportFor("post")` が 3 回とも同じ transport を返し、`transportFor("media")` とは別のものを返す。
- `shares one transport per destination`: `transportFor("media")` と `transportFor("review")` が、どちらも server に向くとき同じ transport を返す。

- [ ] **Step 2: 失敗を確かめる** — Run: `cd dystopia/frontend && pnpm exec vitest run src/lib/grpc-endpoints.test.ts` → `serviceUrl` が無いので失敗する。

- [ ] **Step 3: 実装する**（上の挙動のとおり。`grpc.ts` の transport は URL をキーにした `Map` で 1 つずつ作る）

- [ ] **Step 4: 設定を置き換える**
  - `dystopia/e2e/bin/stack`: `MEDIA_SERVICE_URL`・`REVIEW_SERVICE_URL` を消し、`SERVER_URL="http://${SERVER_ADDRESS}" SERVER_SERVICES="media,review"` にする。
  - `lambda.tf`: `MEDIA_SERVICE_URL` を消し、`SERVER_URL = "http://127.0.0.1:${local.server_port}"`、`SERVER_SERVICES = "media"` にする（本番の向け先は変えない）。
  - `hosting.tftest.hcl`: `MEDIA_SERVICE_URL` の assert を、`SERVER_URL == "http://127.0.0.1:50052"` と `SERVER_SERVICES == "media"` に置き換え、task 関数が受け取らない key の一覧も置き換える。
  - README 3 つ: `MEDIA_SERVICE_URL`・`REVIEW_SERVICE_URL` の記述を、`SERVER_URL` と `SERVER_SERVICES` の記述に直す。

- [ ] **Step 5: 通す**
  - Run: `cd dystopia/frontend && pnpm exec vitest run && pnpm exec tsc --noEmit --incremental false` → 全部 PASS、tsc は終了コード 0。
  - Run: `cd dystopia/lambda/aws/modules && tofu init -backend=false && tofu test` → 全部 pass。
  - Run: `dystopia/e2e/bin/stack up` の上で `cd dystopia/e2e && pnpm test` → 全部 PASS。Rust のログに `media.v1.media_service` と `review.v1.review_service` の行があり、monolith のログに review の行がない。

- [ ] **Step 6: commit・push・Draft PR**
  - `git commit -s -m "feat(dystopia/frontend): choose the gRPC destination per service with one setting"`
  - `gh stack add feat/dystopia-server-services` で積み、`gh stack submit --auto` で Draft の PR を作る。PR の本文はテンプレートで書き直す。

### Task 2: Serve reviews from the Rust server in production

**Branch:** `feat/dystopia-route-review-to-server`

**Files:**
- Modify: `dystopia/lambda/aws/modules/lambda.tf`、`dystopia/lambda/aws/modules/tests/hosting.tftest.hcl`、`dystopia/lambda/README.md`

**Interfaces:**
- Consumes: Task 1 の `SERVER_SERVICES`。

- [ ] **Step 1: 失敗するテストを書く** — `hosting.tftest.hcl` の assert を `SERVER_SERVICES == "media,review"` にする。
- [ ] **Step 2: 失敗を確かめる** — Run: `tofu test` → この assert が失敗する。
- [ ] **Step 3: `lambda.tf` の `SERVER_SERVICES` を `"media,review"` にし、`dystopia/lambda/README.md` の本番の向け先の記述を直す。**
- [ ] **Step 4: 通す** — Run: `tofu test` → 全部 pass。
- [ ] **Step 5: commit・push・Draft PR** — `git commit -s -m "feat(dystopia/lambda): serve reviews from the Rust server"`、`gh stack add feat/dystopia-route-review-to-server`、`gh stack submit --auto`。PR の本文の Affected Areas に、merge 後の確かめ方（Task 3）を書く。

### Task 3: Check in production

この作業はユーザーと一緒に行う。

- [ ] **Step 1: Task 1 と Task 2 が merge され、Lambda のデプロイが成功したことを確かめる。** — Run: `gh run list --workflow deploy-dystopia-lambda.yaml --branch main --limit 1` → `completed success`。
- [ ] **Step 2: ユーザーに、クチコミを画面で使ってもらう**（一覧を開く、クチコミを書く、出来事を足す、評価を変える、消す）。
- [ ] **Step 3: ログを確かめる**（読み取りだけ）。
  - Run: `AWS_PROFILE=production aws logs filter-log-events --log-group-name /aws/lambda/<app function> --filter-pattern '"review.v1.review_service"' --start-time <操作の前の時刻>` → 操作した RPC がすべて出ていて、status がすべて `OK` か、利用者の操作どおりのエラーである。
  - Run: 同じ時刻の範囲で `"Unexpected error"` → 0 件。
  - Run: 同じ時刻の範囲で monolith のクチコミの access log（`review_handler`）→ 0 件。
- [ ] **Step 4: #2092 に、段 0 が終わったことを報告する。**
