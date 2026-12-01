# dystopia server

## What

`media.v1.MediaService` を提供する Rust の gRPC サーバー。
利用者から見た挙動は monolith の media slice と同じで、`media.files` の表と S3 バケットを共有する。

- monolith も media slice を持つ。
  - post・profile・review の各 slice とアカウントの削除処理は、同じプロセスの中で media slice を呼ぶ。
- frontend は `MEDIA_SERVICE_URL` で media の向き先を選ぶ。
  - 設定すればこのサーバーに向き、無ければ monolith に向く。
- DB の migration はこのサーバーが持たない。
  - 表は monolith（Hanami）が作る。

機能の仕様は [メディア](../docs/features/media.md) にある。

## Why

monolith を Rust に移すかを決めるために、media slice だけを Rust で作り、Ruby と並べて動かして測る。
設計と測る項目は [Dystopia Rust Media Pilot Design](../../docs/superpowers/specs/2026-11-28-dystopia-rust-media-pilot-design.md) にある。

## Configuration

環境変数で設定する。

| 変数 | 既定値 | 意味 |
|---|---|---|
| `SERVER_BIND_ADDRESS` | `127.0.0.1:9002` | gRPC の待ち受けアドレス |
| `DATABASE_URL` | なし（必須） | PostgreSQL の接続 URL |
| `MEDIA_STORAGE` | `local` | `local` か `s3`。<br>`local` は S3 を使わず、`APP_URL` 配下の URL を返す |
| `APP_URL` | `http://localhost:3000` | `local` のとき、アップロード URL と配信 URL に使う origin |
| `LOCAL_UPLOADS_DIR` | `../monolith/public/uploads` | `local` のとき、ファイルの有無の確認と削除をするディレクトリ。<br>受け取りと配信は monolith が行うため、monolith の `public/uploads` を指す |
| `MEDIA_BUCKET_NAME` | なし（`s3` のとき必須） | media の S3 バケット名 |
| `MEDIA_BUCKET_REGION` | `ap-northeast-1` | `s3` のとき、バケットのリージョン |

## Layout

`src/` は役割で 4 つに分ける。

- `main.rs` は起動を担当する。
  - 待ち受けアドレスと DB を用意してサーバーを始めるだけで、slice の名前を知らない。
- `grpc`・`types`・`database.rs`・`vars.rs` は slice に共通の部品を置く。
  - `grpc` はサーバーと、全 RPC の前後で行う処理（呼び出し元の判定・access log）を持つ。
  - `types` は UUID や時刻のように、機能に依らない値の扱いを持つ。
  - `vars.rs` は設定値の読み方（未設定・必須・形式の誤り）だけを持つ。
- `slices/<slice>` は機能ごとのコードを置く。
  - 名前は monolith の slice に合わせる。
  - 提供する slice の一覧は `slices/mod.rs` が持つ。
  - 中は役割ごとに分け、その slice が持つ役割だけを置く。
    - 役割は gRPC の受け口（`handler.rs`）、処理（`use_cases`）、DB（`repository.rs`）、応答の組み立て（`presenter.rs`）。
    - `media` は 4 つに加えて、S3 とローカルのファイルの扱い（`storage`）を持つ。
    - `profile` は gRPC の受け口を持たず、共通の部品から使われる照会だけを持つ。
- `stub` は proto から生成したコードを置く。

設定は使う側が持ち、全体の設定をまとめた型は置かない。

- 1 つの slice だけが使う設定を共通に置くと、その slice を持たないサーバーにも必須になるため。
- 環境変数を読むのは `main.rs` だけで、各部品は `Vars` から値を受け取る。
  - テストが環境変数に触らずに済むため。

依存の向きは次のように決める。

- `slices` は共通の部品を使い、共通の部品は `slices` を使わない。
  - 共通の部品が slice を知ると、slice を足したり移したりするたびに共通の部品を直すことになり、依存も循環しやすくなるため。
  - 共通の部品が slice の持ち物を使うときは、共通の部品が trait を定義し、`slices/mod.rs` で slice の実装を渡す。
- slice が別の slice の機能を使うときは、その slice の use case を呼び、repository や SQL は使わない。
  - 別の slice の表や規則が変わっても、直す場所がその slice の中の 1 か所で済むため。

## Request Flow

`RegisterMedia` を例にした、1 つの RPC の流れ。
どの RPC も共通の処理を 1 回通ってから slice に入り、slice から戻った後に access log を出す。

```mermaid
sequenceDiagram
  participant F as frontend
  box rgba(37, 99, 235, 0.12) 共通
    participant M as grpc<br>middleware
  end
  box rgba(217, 119, 6, 0.14) profile
    participant P as visibility
  end
  box rgba(22, 163, 74, 0.12) media
    participant H as handler
    participant U as use_cases
    participant R as repository
    participant S as storage
  end
  participant E as Postgres / S3

  F->>M: RegisterMedia
  Note over M,P: 共通の処理
  M->>P: プロフィールの持ち主（trait 経由）
  P->>E: SQL
  E-->>P: アカウント ID
  P-->>M: アカウント ID
  M->>M: Caller を作り、要求に付ける
  M->>H: 要求 + Caller
  Note over H,S: media の処理
  H->>H: acting_profile（無ければ拒否）
  H->>U: call
  U->>U: キーの検査
  U->>S: tag
  S->>E: PutObjectTagging
  U->>R: create
  R->>E: INSERT
  U-->>H: 行 / 専用エラー
  H-->>M: 応答 / Status
  Note over M: access log を 1 行出す
  M-->>F: 応答 / Status
```

- slice は `GrpcServer::add` で登録し、この関数が必ず共通の処理で包む。
  - RPC ごとに共通の処理を呼ぶ書き方では、書き忘れた RPC だけが認証と access log を通らないため。
- 共通の処理を通らない要求は、呼び出し元が分からないので handler が拒否する。

## Development

`proto/dystopia/media` から `crates/server/src/stub` の Rust のコードを生成する。
buf が必要で、生成したコードは commit する。

```bash
./bin/codegen
```

テストは Postgres を使う。
monolith の migration を済ませた `monolith_test` に接続するので、先に `HANAMI_ENV=test` で `hanami db migrate` を実行しておく。
接続先は `TEST_DATABASE_URL` で変えられる。

```bash
cargo test
```
