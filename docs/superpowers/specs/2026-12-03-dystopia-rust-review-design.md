# Dystopia Rust Review Design

## Intent

monolith を Rust に移すかを決めるために、クチコミ（review）を `dystopia/server` に作る。
media の試作は、規則が少なく、他のドメインとのつながりも少ないドメインだった。
そのため、土台の設計（[Rust Monolith Architecture](2026-12-01-dystopia-rust-monolith-architecture-design.md)）の Open Points の多くは試せていない。
クチコミは、規則・閲覧判定・伏せた表示・添付・他のドメインへの依存がいちばん多いドメインである。
これを作り、Open Points に答えを出してから、ユーザーが「全部書き直す / slice ごとに移す / 移さない」を決める。

## Goals

- `review.v1.ReviewService` の 11 個の RPC を、Ruby と同じ挙動で Rust に作る。
- クチコミが頼る profile・social・identity・media の判定を、Rust の use case として最小限作る。
- Open Points のうち、クチコミで試せるものに答えを出し、土台の設計に反映する。
- 本番品質で作って main に merge する。
- e2e では、クチコミを Rust に向けて確かめる。
  - main の e2e は、2026-11-22（e2e 0.24.0）から、テストを集める段階のエラー（`COLLECTION_ERROR`）でテストが 1 本も動いていない。
    - e2e 0.24.0 から、テストの本体で fixture を分割代入しないと集められなくなったため。
  - 加えて、e2e と `@e2e-dev/web` が 2 つの版の core を使い、設定のエラー（`INVALID_CONFIG`）になる。
  - 2 つの e2e の修正を別の PR にして、クチコミの PR の下に積む（ユーザーが選んだ）。

## Non-goals

- 本番の frontend をクチコミについて Rust に向けること。
  - 本番は Ruby のまま動かし、向け先の切り替えは試作の後にユーザーが決める。
- Ruby のクチコミを消すこと。
  - 片方を消すのは、ユーザーが進め方を決めた後にする（試作の spec と同じ）。
- profile・social・identity・media の RPC を Rust に作ること。
  - クチコミが呼ぶ判定だけを use case として作る。
- 一覧の閲覧判定を SQL に移して速くすること。
- 仕様（`dystopia/docs/features/reviews.md`）を変えること。

## Anti-goals

- Ruby とクチコミの挙動が変わること。
  - 返す status の code、伏せる条件、一覧の並び、カーソルの扱いを含む。
- 土台の設計の規則を、クチコミのために緩めること。
  - 規則が合わないときは、規則を直す提案として Open Points に戻す。
- 利用者に Rust のクチコミが出ること。

## Constraints

- 仕様は [クチコミ](../../../dystopia/docs/features/reviews.md) と Ruby の `slices/review` の実装である。
  - 仕様書と実装が食い違ったら、実装に合わせ、食い違いを報告する。
- Ruby の monolith が同じ表に並べて書き込む。
  - Ruby の書き込みは、クチコミの行を `FOR UPDATE` でロックしてから行う（作成と削除を除く）。
- 表は Ruby の migration が作る。
  - Rust からは migration を足さない。
- 依存の追加はユーザーの承認が要る。
  - Cargo.toml に新しい crate を足すときは、plan の段階で名前と理由を挙げて承認を得る。
- 外部 crate の制限（`domain` と `application`）は土台の設計に従う。
- e2e のスタックと CI は、media と同じ仕組みに乗せる。

## Approaches

### Dependencies on other domains

| 案 | 内容 | 採否 |
|---|---|---|
| A | クチコミが使う判定を、profile・social・identity・media の use case として Rust に最小限作る | 採用（ユーザーが選んだ） |
| B | 足りない判定を、Ruby の monolith に内部の RPC を足して聞く | 不採用 |

- A は、ドメインの組み立てる順、別のドメインの use case の呼び方、表をまたぐ SQL を試せる。
  - 判定の一部が Ruby と Rust の 2 か所になる。
- B は作る量が少ないが、全部書き直すときに捨てる形で、Open Points の肝心な部分を試せない。

### Scope

- 11 個の RPC を全部作る（ユーザーが選んだ）。
  - 一覧の 4 つでしか試せない Open Points（読み取り用のモデル、カーソル、SQL の断片）があるため。
  - 切り替えればそのまま使える形にするため。

### Visibility filtering

| 案 | 内容 | 採否 |
|---|---|---|
| 取ってから絞る | Ruby と同じく、1 ページ分を取得し、profile・social の use case で絞り、足りなければ続きを取る | 採用（私の判断） |
| SQL で絞る | ブロック・有効性・鍵の条件を、一覧の SQL に入れる | 不採用 |

- 取ってから絞る形は、A で作る use case をそのまま使い、Ruby の spec を同じ形で移せる。
  - Ruby と挙動がずれる恐れが小さい。
- SQL で絞る形は速いが、閲覧の規則を `domain` と SQL の 2 か所に書き、一致をテストで確かめる必要がある。
  - 速さは今回の目的ではない。

## Design

### Domains and use cases

作るものを、ドメインごとに挙げる。
名前は plan で変えてよい。

| ドメイン | 作るもの | Ruby の対応 |
|---|---|---|
| identity | 値 `Role`（ゲスト・キャスト）、use case `GetAccountRole` | `AuthorizeGuest` が読む `account_repository` |
| profile | use case `ListVisibleProfileIds`・`GetVisibleRole`・`SameAccount`・`ListLockedProfileIds`・`SummarizeProfiles` | 同名の use case |
| social | use case `ListBlockedProfileIds`（双方向）・`ListReachableProfileIds`・`ListLockPassableProfileIds` | `block_repository`、`filter_visible_posts`（到達の判定に使う部分）、`list_lock_passable_profile_ids` |
| media | use case `GetMediaFiles`（ID から URL 付き）・`SelectOwnedMediaIds`・`DiscardDetachedMedia` | `get_media_batch`・`select_owned_media_ids`、post の `discard_detached_media` と media の `discard_media` |
| review | 11 個の RPC の use case、集約 `Review`、閲覧と伏せる規則 | `slices/review` |

- `ListReachableProfileIds` は、有効でブロック関係がないプロフィールと、閲覧者自身を返す。
  - Ruby の `filter_visible_posts` に著者の ID だけを渡したときの結果と同じにする。
- `DiscardDetachedMedia` は、投稿・コメント・プロフィール（アバター・カバー）・クチコミの添付のどれにも使われていない media だけを消す。
  - 使われているかは、`infrastructure` の media の SQL が各ドメインの表を読んで判定する。
    - 条件で絞るだけなので、土台の設計の Queries の規則で SQL に書いてよい。
  - ファイルを消せなかった media は、行を残す（Ruby と同じ）。
  - media を参照する表が増えたら、Ruby と Rust の両方に足す必要がある。
    - このことを SQL の横に 1 行のコメントで残す。
- review の use case は、別のドメインの use case を直接呼ぶ。
  - ドメインの間で use case の呼び出しは循環しない。
    - Ruby では review → post（添付の後片付け）→ review（使用中の添付）と循環していたが、後片付けを media に置き、使用中の判定を SQL にしたため。

### Review aggregate

- `domain/review/entities/review.rs` に、クチコミとその出来事・添付を 1 つの集約として持つ。
  - 出来事（`ReviewEvent`）は集約の子の entity、添付（`EventMedia`）は出来事が持つ値の並びにする。
- 集約のメソッドが、仕様の規則を当てる。
  - 評価の範囲、出来事の追加・編集・削除、最後の出来事を消したら集約ごと消えること、最終出来事日の追従、活動日時と更新日時。
  - 作者アカウントかどうかの確認も、集約のメソッドにする。
- 出来事の入力の検査（段階・結果・タグ・補足・日付・添付の数・種別・重複）は、`domain/review/values/` の値の型で行う。
  - 段階・結果・タグの一覧は、Ruby の `Catalog` と同じ値にする。
  - 補足の長さは文字（Unicode のコードポイント）で数え、空白だけの判定は Unicode の White_Space で行う。
    - Ruby の `String#length` と `[[:space:]]` に合わせるため。
  - 日本時間の今日は、use case が `Clock` から求めて渡す。
- 新しい添付を付けられるのが書いたプロフィールだけという規則は、集約が判定する。
  - その media がプロフィールのものかは、use case が `SelectOwnedMediaIds` に尋ね、結果を集約に渡す。

### Open Point: Decision

- `update` に渡す closure は、`Result<Decision, ReviewRejection>` を返す。
  - `ReviewRejection` は、集約の規則の違反を列挙する `domain` の型にする。
  - 集約のメソッドが返すエラーと同じ型にし、closure はそれをそのまま返す。
- `update` は、次の結果を返す。

```rust
pub enum UpdateError {
    NotFound,
    Rejected(ReviewRejection),
    Port(PortError),
}

pub enum Updated {
    Saved(Review),
    Kept(Review),
    Deleted(Review),
}

async fn update(&self, key: ReviewKey, change: Change<'_>) -> Result<Updated, UpdateError>;
```

- 拒否したときは、transaction を rollback する。
- use case は、`UpdateError` を自分のエラーに写す。
- `Decision` に値を持たせる代わりに、更新後の集約を `Updated` で返す。
  - 更新後の状態を、そのまま応答に使えるため。
  - `Saved` は、書いた後に同じ transaction で読み直した集約にする。
    - Ruby は書いた後に読み直した DB の値（マイクロ秒の精度の時刻など）で応答するため。
  - `Deleted` は、消す前の集約を持つ。
    - 消したクチコミの添付を、use case が後片付けするため。
- 土台の設計の `Result<bool, PortError>` の形は、この形に置き換える。

### Open Point: Child key

- `update` の対象は、`ReviewKey` で指定する。

```rust
pub enum ReviewKey {
    Review(ReviewId),
    Event(EventId),
}
```

- `ReviewKey::Event` のときは、repository が出来事の親のクチコミの行をロックして集約を読む。
  - 1 回の port の呼び出しで、出来事から親を探してロックまでを行う。
  - 出来事が無いときは `NotFound` を返す。
- 出来事を受け取る use case は、集約の中の出来事を ID で探して操作する。
- 2 回に分ける形（先に親の ID を引き、次に `update`）は採らない。
  - 1 回の呼び出しを 1 transaction にする規則を、そのまま守れるため。

### Open Point: Children

- repository は、読んだときの集約と closure の後の集約を比べて、差分だけを書く。
  - クチコミの行は、値が変わったときだけ更新する。
  - 出来事は ID で比べ、増えたものを挿入し、変わったものを更新し、無くなったものを消す。
  - 添付は出来事の値として扱い、添付が変わった出来事だけ、その出来事の添付の行を消して入れ直す。
    - Ruby の `replace_media` と同じ書き方にする。
- 集約ごと置き換える形は採らない。
  - 評価だけを変えるときにも、全部の出来事を書き直すため。
- Ruby の書き込みと並んでも、差分が他の書き込みを失わない。
  - Ruby の出来事と評価の書き込みは、同じクチコミの行をロックしてから行うため。
  - Ruby のクチコミの削除はロックしないが、行が消えると Rust の `update` は `NotFound` になる。

### Open Point: Create within a limit

- クチコミの作成には上限がないため、クチコミでは試せない。
  - Open Points に残す。
- 作成は、集約を作る use case が `create` の port を 1 回呼び、クチコミ・最初の出来事・添付を 1 transaction で保存する。
  - `create` は、書いた後に同じ transaction で読み直した集約を返す（`Saved` と同じ理由）。

### Open Point: SQL fragments and dynamic conditions

- 1 つのドメインの中で複数のファイルが使う SQL の断片は、`infrastructure/src/postgres/<domain>/sql.rs` に `macro_rules!` で置き、`pub(crate) use` で公開する。
  - 表示できるプロフィールの条件は、`postgres/profile/sql.rs` に移し、呼び出し元の判定と profile の use case の SQL から使う。
- 別のドメインの SQL の断片は使わない。
  - 別のドメインの表を読むときも、条件は読む側のファイルに書く。
    - 断片を共有すると、別のドメインの SQL の変更が読む側を黙って変えるため。
  - media の使用中の判定は、post・profile・review の表を読む条件を media の SQL に書く。
- 条件が変わる SQL は、文字列を組み立てず、1 つの静的な SQL で書く。
  - あるかないかが変わる条件は、NULL を渡せる bind で書く（例: `$2::timestamptz IS NULL OR ...`）。
  - ID の並びは、配列の bind と `= ANY($1)` で書く。
- sqlx の `QueryBuilder` は使わない。

### Open Point: Read models and cursors

- 新しい役割のディレクトリは作らない。
- 読み取り用のモデルは、それを返すものと同じファイルに置く。
  - port が返すものは port のファイル、use case が返すものは use case のファイルに置く（土台の設計の規則のまま）。
  - 別のドメインが使うものも、返す use case のファイルに置く。
    - `ProfileSummary` は `SummarizeProfiles` のファイルに置く。
- 一覧の port は、集約 `Review`（出来事と添付を含む）を返す。
  - 一覧のためだけの別の型は作らない。
- カーソルは、`infrastructure` が作って読む中身の見えない値にする。
  - `application/shared` に、文字列を包むだけの `Cursor` を置く。
  - 一覧の port は、行ごとに、その行の次から読むための `Cursor` を付けて返す。
  - 形式は Ruby と同じ（Base64 の URL 安全な形の JSON、キーも同じ）にする。
    - 途中で Ruby と Rust を切り替えても、続きを読めるようにするため。
  - 読めないカーソルは、Ruby と同じく先頭のページとして扱う。
- 閲覧判定で取り除いて足りないときに続きを取る処理（Ruby の `VisiblePage`）は、`application/shared` に置く。

### Open Point: Presenters and media URLs

- presenter は、別のドメインの presenter を呼んでよい。
  - use case と同じく、同じ層で循環しないため。
  - `profile.v1.ProfileSummary` の presenter を `presentation/grpc/profile/presenters/` に置き、review の presenter が呼ぶ。
- ID から URL 付きの media を返す use case は、media に置く（`GetMediaFiles`）。
  - プロフィールのアバターとクチコミの添付が使う。
- 伏せる・返さないの判定は、presenter ではなく、`domain/review/policies/` と use case で行う。
  - presenter は、use case が決めた結果を message に変えるだけにする。

### Open Point: Composition order

- `composition` のファイルは、ドメインごとに、そのドメインの use case をまとめた構造体を返す関数にする。
  - 別のドメインの use case が要るドメインは、その構造体を引数で受け取る。
- `composition::server` が、依存の順に呼ぶ。
  - identity → media → profile → social → review。
  - `main.rs` にドメインの名前を出さないため（土台の設計の Server の節）。
- media の repository と storage の組み立ても、この形に合わせて書き直す。
- 循環するドメインの組み立ては、クチコミでは起きないため試せない。
  - Open Points に残す。

### Open Point: Viewer and id parsing

- クチコミの 11 個の RPC は、すべて使用中のプロフィールを要する（Ruby の `authenticate_user!`）。
  - handler は media と同じ入口を使う。
  - 閲覧者がいなくてもよい RPC の入口は、クチコミでは試せないため、Open Points に残す。
- 文字列の ID は、use case が解析する（media と同じ）。
  - 読めない ID への応答が use case ごとに違うため（「見つからない」「知らないプロフィール」など）。
  - handler は、要求の message から use case の入力へ、型を変えずに詰め替える。
    - 段階の enum と、評価の 0 を未評価にする変換は、handler で行う。

### Open Point: Use case and testing layout

- `use_cases` はドメインの中で平らに並べ、分けない。
  - クチコミの use case は、11 個の RPC と共通の手順（閲覧判定・伏せる判定・応答の組み立て）で 15 個ほどになり、平らでも探せるため。
- `testing` は、ドメインごとのディレクトリに分ける。
  - 他の crate と同じ並びにするため。
  - 既存の media と profile の偽物と、`fixed_clock.rs`・`postgres.rs` もこの形に移す。
    - `fixed_clock.rs` と `postgres.rs` は `shared` に置く。

### Open Point: Mechanical checks

`server` の `architecture.rs` に、ソースの文字列を調べるテストを足す。

- 別のドメインの `ports` と `entities` を `use` していないこと。
- `infrastructure/src/postgres/<domain>/` の `INSERT`・`UPDATE`・`DELETE` が、`<domain>.` の表だけに書くこと。
- 役割のディレクトリが、土台の設計の表にある名前だけであること。
- `domain` と `application` が `Utc::now()` を呼ばないこと。
- 検査は、正規表現でソースのファイルを読むだけにする。
  - 構文木を読む crate は足さない。

### Errors

- Ruby と同じ status の code と message を返す。
  - 書き手でない、ゲストでないは `PERMISSION_DENIED`。
  - 規則の違反、見つからない、見られないは `INVALID_ARGUMENT`。
  - DB の check 制約の違反（Ruby の「Review state changed」）は扱わない。
    - 評価・段階・添付の種別の範囲は `domain` が先に検査し、Rust からは起きないため。
    - 起きたときは、他の DB のエラーと同じく `INTERNAL` になる。
  - 呼び出し元の判定の失敗は、media と同じ。
- エラーの種類は handler で全部列挙し、`_` でまとめない。

### Masking and visibility

- 閲覧の条件（仕様の「閲覧」の表）は、`domain/review/policies/` の関数にする。
  - 関数は、閲覧者・当事者の有効性・ブロック・到達・鍵を通れるかを引数で受け取り、出すかどうかを返す。
- 伏せる条件（書き手・対象の有効性、鍵付きのゲスト、添付を返すか、書き手のプロフィール ID を返すか）も、`domain/review/policies/` の関数にする。
- use case は、profile・social の use case から事実を集めて、関数に渡す。

### Transport

- `review.v1` の stub を、media と同じく `presentation/src/grpc/stub` に生成して commit する。
  - `review.v1` が `profile.v1` を import するため、`profile.v1` の stub も生成する。
- `GrpcServer::add` で ReviewService を登録する。
  - access log の service の名前は `review.v1.review_service` になる。
- frontend に `REVIEW_SERVICE_URL` を足し、クチコミの client だけをその宛先に向ける。
  - 未設定なら monolith に向ける（`MEDIA_SERVICE_URL` と同じ）。
- e2e のスタックは、`REVIEW_SERVICE_URL` を Rust のサーバーに向ける。
- 本番の Lambda には `REVIEW_SERVICE_URL` を設定しない。

### Tests

- Ruby の review の spec（約 134 件）の場合を、Rust のテストに移す。
  - 移さない場合は、理由を plan に書く。
- 規則は `domain`、手順とエラーは `application`（偽の port）、SQL は `infrastructure`（Postgres）で確かめる。
- 閲覧と伏せる表示は、`server` のテストで、Postgres に行を入れて gRPC 越しに確かめる。
  - Ruby の `locked_reviews_spec.rb`・`list_reviews_spec.rb`・`review_media_spec.rb` の場合を移す。
- 差分の保存が Ruby と並んでも書き込みを失わないことを、`infrastructure` のテストで確かめる。
  - 同じクチコミに Rust の `update` と、Ruby と同じ SQL（`FOR UPDATE` の後の書き込み）を並べて走らせる。
- e2e の全部のテストが、クチコミを Rust に向けて通ること。
  - `reviews.e2e.ts` に加え、クチコミを使う `profiles.e2e.ts`・`account.e2e.ts` も含む。
  - e2e の修正の PR では、クチコミを Ruby に向けたまま全部通ることを先に確かめる。

### Docs

- 土台の設計の Open Points を、この設計で決めたもので書き換える。
  - Transactions・Queries・Directories・Tests の節にも反映する。
- `dystopia/server/README.md` の Layout と Request Flow に、ドメインの間の呼び出しを足す。
- 実装の後に、行数・テストの数・作る手間を、media の報告と同じ形で #2092 に報告する。

## Left to the builder

- 型・関数・ファイルの細かい名前。
- 偽の port の作り方。
- commit の分け方。
- Ruby の spec の場合を、どの crate のテストに移すか。
