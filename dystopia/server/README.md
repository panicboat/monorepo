# dystopia server

## What

`media.v1.MediaService`・`review.v1.ReviewService`・`notifications.v1.NotificationService`・`messaging.v1.MessagingService`・`footprints.v1.FootprintsService` を提供する Rust の gRPC サーバー。
利用者から見た挙動は monolith の media・review・notifications・messaging・footprints の slice と同じで、`media`・`review`・`notifications`・`messaging`・`footprints` の schema の表と S3 バケットを共有する。
`media`・`review`・`notifications`・`messaging`・`footprints` の表には書き込み、`identity`・`profile`・`social`・`post` の表は読むだけ。

- monolith も media・review・notifications・messaging・footprints の slice を持つ。
  - post・profile・review の各 slice とアカウントの削除処理は、同じプロセスの中で media slice を呼ぶ。
  - Web Push は、メッセージの送信をこのサーバーが処理するときだけ、このサーバーが送る。
    - ほかの通知の Web Push は monolith の notifications slice が送る。
- frontend は `SERVER_URL` にこのサーバーの URL を、`SERVER_SERVICES` にこのサーバーへ向ける service をカンマ区切りで指定する。
  - `SERVER_SERVICES` に書いた service の client はこのサーバーに向き、書かない service は monolith に向く。
  - service 名は proto の package 名（`media`・`review` など）。
  - 知らない名前があるとき、また `SERVER_SERVICES` があって `SERVER_URL` が空のときは、frontend が gRPC client を読み込むときに失敗する。
- クチコミが頼る identity・profile・social・media の判定は、このサーバーの中の use case として持つ。
  - それらのドメインの RPC は提供しない。
- DB の migration はこのサーバーが持たない。
  - 表は monolith（Hanami）が作る。

機能の仕様は [メディア](../docs/features/media.md)・[クチコミ](../docs/features/reviews.md)・[通知](../docs/features/notifications.md)・[メッセージ](../docs/features/messages.md)・[足跡](../docs/features/footprints.md) にある。

## Why

monolith を Rust に書き直すため、ドメインを順に Rust で作り、Ruby と並べて動かす。
全体の計画は [Dystopia Rust Rewrite Design](../../docs/superpowers/specs/2026-12-04-dystopia-rust-rewrite-design.md) にある。
ドメインごとの設計は [Dystopia Rust Media Pilot Design](../../docs/superpowers/specs/2026-11-28-dystopia-rust-media-pilot-design.md)・[Dystopia Rust Review Design](../../docs/superpowers/specs/2026-12-03-dystopia-rust-review-design.md)・[Dystopia Rust Notifications Design](../../docs/superpowers/specs/2026-12-05-dystopia-rust-notifications-design.md) にある。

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
| `VAPID_PRIVATE_KEY` | なし | Web Push の VAPID の秘密鍵（P-256 の PEM）。<br>`VAPID_SUBJECT` とどちらかが空（空白だけを含む）なら、何も送らず、`GetPushConfig` が返す公開鍵は空になる。<br>PEM が読めないときは、起動に失敗する |
| `VAPID_SUBJECT` | なし | VAPID の署名に入れる連絡先 |

- 環境変数を読むのは `crates/server/src/main.rs` だけで、各部品は `Vars` から値を受け取る。
  - テストが環境変数に触らずに済むため。
- AWS の認証情報だけは、AWS SDK が環境変数から自分で読む。
  - `S3MediaStorage` が SDK の標準の探し方（環境変数、共有設定、実行環境のロール）に任せるため。
- 設定は、それを使う組み立てが持つ（`composition/media.rs` の `StorageConfig` など）。
  - 1 つのドメインだけが使う設定を共通に置くと、そのドメインを持たないサーバーにも必須になるため。

## Layout

`dystopia/server` は Cargo の workspace で、層を crate に分ける。
crate ごとの依存の規則と分けた理由は [Dystopia Rust Monolith Architecture Design](../../docs/superpowers/specs/2026-12-01-dystopia-rust-monolith-architecture-design.md) にある。
依存の規則は `crates/server/tests/integration/architecture.rs` が検査する。

| crate | 置くもの |
|---|---|
| `domain` | 規則と型 |
| `application` | use case と、外に求める port |
| `infrastructure` | port の実装（Postgres・S3・ローカルのファイル・システムの時計・Web Push） |
| `presentation` | gRPC の受け口、応答の組み立て、middleware、生成した stub |
| `server` | 起動、設定、依存の組み立て（バイナリ `dystopia-server`） |
| `testing` | 偽の port、テスト用の DB の準備、テスト用の鍵 |

ファイルの置き場所は、種類ごとに次のとおり。

| 種類 | 例 | 場所 |
|---|---|---|
| 規則と型 | `MediaKey` | `crates/domain/src/media/values/media_key.rs` |
| use case | `RegisterMedia` | `crates/application/src/media/use_cases/register_media.rs` |
| port | `MediaRepository` | `crates/application/src/media/ports/media_repository.rs` |
| port の実装 | `PgMediaRepository` | `crates/infrastructure/src/postgres/media/media_repository.rs` |
| gRPC の受け口 | `MediaHandler` | `crates/presentation/src/grpc/media/handlers/media_handler.rs` |
| 依存の組み立て | `media::use_cases`・`media::service` | `crates/server/src/composition/media.rs` |
| ドメインを組み立てる順 | `composition::server` | `crates/server/src/composition/mod.rs` |

- 置ける役割のディレクトリは次のものだけで、無い役割のディレクトリは作らない。
  - `domain` は `entities`（集約）・`values`（値だけの型）・`policies`（複数の集約にまたがる規則）。
  - `application` は `use_cases`・`ports`。
  - `presentation` は、入口の種類（`grpc`）の中のドメインに `handlers`（1 ファイルに 1 つの service）・`presenters`（応答の message への変換）。
- `infrastructure` は技術の名前（`postgres`・`s3`・`local`・`system`・`web_push`）で分け、その中をドメインで分ける。
  - DB への接続（`postgres/connect.rs`）と時計（`system/clock.rs`）は、技術のディレクトリの直下に置く。
  - Web Push の暗号化・署名・送信も、ドメインで分けずに `web_push` の直下に置く。
- 1 ファイルには公開する主な型を 1 つだけ置き、`mod.rs` から re-export して `domain::media::values::MediaKey` の形で使う。
- 複数のドメインが使うものも、持ち主のドメインに置く。
  - `AccountId` は `identity`、`ProfileId` は `profile` の `values` にある。
- 持ち主のドメインがないものだけを、各 crate の `shared` に置く。
  - `PortError`・`Clock`・UUID の形式の判定・middleware・一覧のカーソルなど。
- `crates/presentation/src/grpc/stub` は proto から生成したコードで、commit する。

ドメインの間の呼び出しは、次の形にする。

- use case は、別のドメインの use case を直接呼ぶ。
  - 別のドメインの port や repository は使わない。
  - クチコミの use case は、identity・profile・social・media の use case を呼ぶ。
- presenter は、別のドメインの presenter を呼んでよい。
  - クチコミの presenter は、profile の `ProfileSummaryPresenter` を呼ぶ。
- `composition` のドメインごとのファイルは、そのドメインの use case をまとめた構造体を返す。
  - 別のドメインの use case が要るドメインは、その構造体を引数で受け取る。
  - `composition::server` が、identity → media → profile → social → review → notifications → messaging → footprints の順に組み立て、service を登録する。

```mermaid
flowchart LR
  review --> identity
  review --> profile
  review --> social
  review --> media
  social --> profile
  profile --> media
  notifications --> profile
  messaging --> profile
  messaging --> social
  messaging --> notifications
  footprints --> profile
  footprints --> social
  footprints --> notifications
```

- 矢印は、use case を呼ぶ向きを表す。
- 別のドメインの `ports` と `entities` を使わないことは、`crates/server/tests/integration/architecture.rs` が検査する。

## Request Flow

`RegisterMedia` を例にした、1 つの RPC の流れ。
どの RPC も、middleware が呼び出し元を判定してから handler に入り、handler から戻った後に access log を出す。

```mermaid
sequenceDiagram
  participant F as frontend
  box rgba(37, 99, 235, 0.12) presentation
    participant M as Middleware
    participant H as MediaHandler
  end
  box rgba(217, 119, 6, 0.14) application
    participant RC as ResolveCaller
    participant UC as RegisterMedia
  end
  box rgba(124, 58, 237, 0.12) domain
    participant MK as MediaId・MediaKey
  end
  box rgba(22, 163, 74, 0.12) infrastructure
    participant CP as PgCallerProfiles
    participant ST as S3MediaStorage
    participant RP as PgMediaRepository
  end
  participant DB as Postgres
  participant S3

  F->>M: RegisterMedia
  Note over M,CP: 呼び出し元の判定
  M->>RC: call（x-user-id・x-profile-id）
  RC->>CP: CallerProfiles port
  CP->>DB: SELECT
  DB-->>CP: 行
  CP-->>RC: プロフィール / アカウント
  RC-->>M: Caller
  M->>M: Caller を要求に付ける
  M->>H: 要求 + Caller
  Note over H,RP: RegisterMedia の処理
  H->>H: Caller から acting_profile を取り出す
  H->>UC: call
  UC->>MK: ID と key の検査
  UC->>ST: MediaStorage port の tag
  ST->>S3: PutObjectTagging
  UC->>RP: MediaRepository port の create
  RP->>DB: INSERT
  UC->>ST: MediaStorage port の download_url
  UC-->>H: MediaView / RegisterMediaError
  H->>H: MediaView は MediaPresenter で応答にし、エラーは status に変える
  H-->>M: 応答 / Status
  Note over M: access log を 1 行出す
  M-->>F: 応答 / Status
```

- service は `GrpcServer::add` だけで登録でき、この関数が必ず middleware で包む。
- middleware を通らない要求は `Caller` を持たないので、handler が INTERNAL で拒否する。
- 呼び出し元の判定が失敗したときは、handler を呼ばずに INTERNAL を返し、access log は出す。
- use case のエラーを gRPC の status に変えるのは handler だけで、エラーの種類をすべて列挙する。
- 署名付き URL は use case が作り、presenter は変換だけを行う。
- 図の `S3MediaStorage` は `MEDIA_STORAGE` が `s3` のときの実装で、`local` のときは `LocalMediaStorage` が同じ port を実装する。

`CreateReview` を例にした、別のドメインの use case を呼ぶ RPC の流れ。
middleware と access log は上の図と同じなので省く。

```mermaid
sequenceDiagram
  participant M as Middleware
  box rgba(37, 99, 235, 0.12) presentation
    participant H as ReviewHandler
    participant P as ReviewPresenter
  end
  box rgba(217, 119, 6, 0.14) application
    participant UC as CreateReview
    participant O as 別のドメインの use case
    participant PR as PresentReviews
  end
  box rgba(124, 58, 237, 0.12) domain
    participant R as Review
  end
  box rgba(22, 163, 74, 0.12) infrastructure
    participant RP as PgReviewRepository
  end
  participant DB as Postgres

  M->>H: 要求 + Caller
  H->>UC: call（ID は文字列のまま）
  UC->>O: ゲストか、対象がキャストか、同じアカウントか、自分の media か
  UC->>R: 出来事の検査と集約の作成
  UC->>RP: ReviewRepository port の create
  RP->>DB: INSERT と、同じ transaction での読み直し
  UC->>PR: one
  PR->>O: プロフィールの要約、鍵を通れるか、media の URL
  PR-->>UC: ReviewView
  UC-->>H: ReviewView / CreateReviewError
  H->>P: ReviewView
  P->>P: ProfileSummaryPresenter で当事者を変換する
  P-->>H: 応答の message
  H-->>M: 応答 / Status
```

- 別のドメインに尋ねることは、use case が相手の use case を直接呼んで行う。
- 文字列の ID は use case が解析し、handler は要求の message を型を変えずに渡す。
- 伏せる・返さないの判定は `PresentReviews` と `domain` の `policies` が行い、presenter は変換だけを行う。

## Development

全 crate のテストは `cargo test --workspace` で実行する。
`cargo test` だけでは、`default-members` に指定した `server` のテストしか実行しない。

```bash
cargo test --workspace
```

`infrastructure` と `server` のテストは Postgres を使う。
monolith の migration を済ませた `monolith_test` に接続するので、先に `HANAMI_ENV=test` で `hanami db migrate` を実行しておく。
接続先は `TEST_DATABASE_URL` で変えられる。

proto から Rust のコードを生成するには、`bin/codegen` を実行する。
`proto/dystopia` の media・review・profile・notifications・messaging・footprints から `crates/presentation/src/grpc/stub` に出力する。
buf が必要で、生成したコードは commit する。

```bash
./bin/codegen
```

テストは次の場所に置く。
置き方の理由は、[Dystopia Rust Monolith Architecture Design](../../docs/superpowers/specs/2026-12-01-dystopia-rust-monolith-architecture-design.md) の Tests にある。

- 各 crate の `tests/integration/` に、`src` と同じ並びで置く。
  - `server` の `tests/integration/` は、`src` と同じ並びにせず、確かめる対象ごとのファイルにする。
    - `startup.rs`・`review.rs`・`notifications.rs`・`messaging.rs`・`footprints.rs` はバイナリを起動して確かめる。
    - `media.rs` と `caller.rs` は、部品を Postgres とともに手で組み合わせて確かめる。
    - `architecture.rs` は、crate の依存とソースの規則を確かめる。
    - `support.rs` は、バイナリを起動する部品を持つ。
- 外から見えないものを使うテストだけ、`<ファイル名>/tests.rs` に置く。
  - `caller.rs` のテストは `caller/tests.rs` に置き、`caller.rs` に残すのは `#[cfg(test)]` と `mod tests;` だけにする。
  - テストのためだけに公開しない。
- 偽の port・DB の準備・テスト用の鍵は `testing` に、ドメインごとのディレクトリに分けて置く。
  - DB の準備と固定した時計は `testing` の `shared` に置く。
  - Web Push のテスト用の鍵は `testing` の `notifications` に置く。
    - `infrastructure` の `tests.rs` と `tests/` の両方が使うため。
  - `application` と `domain` の `tests.rs` からは使えず、他の crate の `tests.rs` と、すべての crate の `tests/` から使える。
