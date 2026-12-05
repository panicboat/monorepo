# Dystopia Rust Monolith Architecture Design

Issue: #2092

## Intent

Rust で monolith を作るときの、コードの分け方と依存の規則を決める。
media の試作（[Dystopia Rust Media Pilot Design](2026-11-28-dystopia-rust-media-pilot-design.md)）では分け方を先に決めず、置き場所の修正を 3 回繰り返した。
言語が変わってもクリーンアーキテクチャで作り続け、置き場所を都度直さずに済む形にする。
コードは主に AI エージェントが書き、ユーザーはレビューする。

## Goals

- 層の依存の向きを、レビューではなくコンパイラと CI が守る。
- 新しいファイルをどこに置くかが、判断なしに決まる。
- 業務の規則を、DB・S3・gRPC なしでテストできる。
- 今の 16 個のドメインを、どれもこの形で書ける。
- media をこの形に作り直し、利用者から見た挙動を変えない。

## Non-goals

- media 以外のドメインを Rust に移さない。
  - 全部を書き直すか、少しずつ移すか、移さないかは、試作の測定の後にユーザーが決める。
- Ruby の monolith のコードを、この形に直さない。
- DB の表・migration・proto を変えない。
- `dystopia/server` の名前を変えない。

## Anti-goals

- `domain` と `application` が、DB・S3・gRPC のライブラリを知ること。
- ファイルの数や大きさで、置き場所の規則が変わること。
- 使い道が決まっていない抽象を置くこと。

## Constraints

- crate は循環する依存を持てない。
- slice の依存を静的に数えた結果（2026-12-01、origin/main）は次のとおり。
  - 16 個のうち 11 個が、1 つの循環に入っている。
    - messaging・schedule・review・post・bookmarks・footprints・social・notifications・profile・identity・billing。
  - use case 単位では、循環は 0 件。
    - 文字列の解析なので、動的な呼び出しは見落としうる。
  - 他の slice の repository を直接使う箇所が 41 ある。
  - transaction を始める記述は 23 か所ある。
    - 別のドメインの書き込みを含むのは、予定の保存、予定の削除、プロフィールの削除（アカウントの削除処理を含む）。
    - プロフィールの作成・無効化・有効化・削除とアカウントの削除処理は、identity のアカウントの行をロックして直列にしている。
  - 他の slice の表を読む SQL が 11 か所ある。
- Lambda のイメージ、e2e、CI は `dystopia/server` の `dystopia-server` というバイナリを使う。
- 足してよい外部 crate は、ユーザーが承認したものだけ。

## Approaches

### Boundary

- **層を crate にし、その中をドメインのモジュールで分ける**（採用、ユーザーが選んだ）
  - 層は循環しないので、依存の向きをコンパイラが守る。
  - 1 つの機能が 4 つの crate に散らばる。
- **ドメインを先に分け、その中を層で分ける**
  - 1 つの機能がまとまって読める。
  - ドメインは循環していて crate にできず、層の違反をコンパイラが止めない。
- **ドメインごとに crate を分ける**
  - 今の依存のままでは循環して作れない。

### Transactions

- **port の 1 回の呼び出しを 1 つの transaction にする**（採用、ユーザーが選んだ）
  - use case は transaction を知らない。
  - ドメインをまたぐ書き込みは、同時に成功・失敗しない。
    - 途中で失敗しても、やり直せば揃うことで足りるとユーザーが判断した。
- **use case が transaction を開始して repository に渡す**
  - ドメインをまたぐ書き込みも、同時に成功・失敗する。
  - transaction の型がすべての port に現れる。

### Profile Deletion

- **各ドメインの削除の use case を順に呼ぶ**（採用、ユーザーが選んだ）
  - 消し方の規則（メッセージは送り主だけ外す、など）を、各ドメインが持つ。
  - 削除が途中で失敗し、本人がやり直さずに有効に戻すと、データの一部が消えたプロフィールになる。
    - 失敗と操作が重なったときだけ起きるので、許容するとユーザーが判断した。
    - 今も、ストレージのファイルでは同じことが起きる。
- **上の形に「削除中」の印を足す**
  - 有効に戻すことを防げるが、列と仕様が増える。
- **専用の port で、全ドメインの表を 1 つの transaction で消す**
  - 挙動は今と同じになる。
  - 各ドメインの消し方の規則が `infrastructure` の 1 か所に集まる。

## Design

### Crates

`dystopia/server` を Cargo の workspace にし、`crates/` に 6 つの crate を置く。

| crate | 役割 | 使ってよい内部の crate | 使ってよい外部の crate |
|---|---|---|---|
| `domain` | 規則と型 | なし | `uuid`・`chrono`・`thiserror`・`regex` |
| `application` | use case と port | `domain` | 上に加えて `async-trait` |
| `infrastructure` | port の実装（Postgres・S3・ローカルのファイル・システムの時計・Web Push） | `domain`・`application` | 制限しない |
| `presentation` | gRPC の受け口と応答の組み立て | `domain`・`application` | 制限しない |
| `server` | 起動、設定、依存の組み立て | `application`・`infrastructure`・`presentation` | 制限しない |
| `testing` | テスト専用。偽の port、テスト用の DB の準備、テスト用の鍵 | `domain`・`application` | 制限しない |

- `presentation` と `infrastructure` は互いを使わない。
- `testing` は dev-dependencies からだけ使い、本番のバイナリには入らない。
- `server` のバイナリの名前は `dystopia-server` のままにする。
- 外部 crate の版は、workspace の `Cargo.toml` の 1 か所に書く。
- 依存の規則は、`server` のテストで検査する。
  - 内部の crate は、すべての crate の本番の依存が表と一致するかを検査する。
  - 外部の crate は、`domain` と `application` の本番の依存だけ検査する。
    - 外部 crate を `Cargo.toml` に足すことは、コンパイラには止められないため。
  - `presentation` と `infrastructure` が互いを使わないことと、`testing` が dev-dependencies からだけ使われることも検査する。
- 置き場所と書き方の規則のうち次のものは、`server` のテストが `src` のファイルを正規表現で読んで検査する。
  - `server` 以外の crate で、別のドメインの `ports` と `entities` を `use` していないこと。
    - `server` は、すべてのドメインを組み立てるため対象にしない。
  - `infrastructure` の `postgres/<domain>/` の `INSERT`・`UPDATE`・`DELETE` が、`<domain>.` の表だけに書くこと。
  - `domain`・`application`・`presentation` の役割のディレクトリが、Directories の表にある名前だけであること。
  - `domain` と `application` が `Utc::now()` を呼ばないこと。
- ソースの検査のために、構文木を読む crate は足さない。
  - 依存を増やさずに、`Cargo.toml` からは分からない規則を検査するため。

### Directories

```
crates/
  domain/src/
    identity/
      values/
    media/
      entities/
      values/
    profile/
      values/
    review/
      entities/
      policies/
      values/
    shared/
  application/src/
    identity/
      use_cases/
      ports/
    media/
      use_cases/
      ports/
    profile/
      use_cases/
      ports/
    review/
      use_cases/
      ports/
    social/
      use_cases/
      ports/
    shared/
  infrastructure/src/
    postgres/
      connect.rs
      identity/
      media/
      profile/
      review/
      social/
    s3/
      media/
    local/
      media/
    system/
      clock.rs
  presentation/src/
    grpc/
      media/
        handlers/
        presenters/
      profile/
        presenters/
      review/
        handlers/
        presenters/
      shared/
      stub/
  server/src/
    main.rs
    vars.rs
    composition/
  testing/src/
    identity/
    media/
    profile/
    review/
    social/
    shared/
      fixed_clock.rs
      postgres.rs
```

- ドメインの名前は Ruby の slice と同じにし、`slices/` は置かない。
  - slice は Hanami の名前空間・DI・境界を兼ねた仕組みで、Rust に要るのは境界だけのため。
- 役割ごとのディレクトリは、ファイルが 1 つでも作り、無い役割のディレクトリは作らない。
- 置ける役割は次のものだけにする。

| crate | 役割 | 中身 |
|---|---|---|
| `domain` | `entities` | 集約と、その規則 |
| `domain` | `values` | ID など、値だけの型とその規則 |
| `domain` | `policies` | 複数の集約にまたがる規則 |
| `application` | `use_cases` | 1 ファイルに 1 つの use case と、その入力・出力・エラー |
| `application` | `ports` | 外に求めるものの trait と、その引数・戻り値・エラーの型 |
| `infrastructure` | `postgres`・`s3`・`local`・`system`・`web_push` など | 技術の名前で分け、その中をドメインで分ける。<br>ドメインに属さない部品（DB への接続、システムの時計）は、技術のディレクトリの直下に置く。<br>外への HTTP の client の部品も、直下に置く（External HTTP） |
| `presentation` | `grpc`・`http`・`jobs` | 入口の種類で分け、その中をドメインで分ける |
| `presentation` | `handlers` | 1 ファイルに 1 つの service（入口が `grpc` のとき） |
| `presentation` | `presenters` | 応答の message への変換 |

- 1 ファイルには、公開する主な型を 1 つだけ置く。
  - その型の入力・出力・エラーは、同じファイルに置く。
- `use_cases` に置くのは use case だけにする。
  - use case でない部品は、port の provided method にするか、`shared` に置く。
    - ファイルをまとめて消す処理は `MediaStorage` の provided method、日本時間の日付は `domain` の `shared` に置く。
- `use_cases` は、ドメインの中で平らに並べ、分けない。
  - use case のいちばん多いクチコミでも、平らなままで探せたため。
- 読み取り用のモデルは、新しい役割のディレクトリを作らず、それを返す port または use case のファイルに置く。
  - 別のドメインが使うものも、返す use case のファイルに置く。
    - `ProfileSummary` は `SummarizeProfiles` のファイルに置く。
  - 一覧の port は、一覧のためだけの型を作らず、集約を返す。
- 複数のドメインが使うものも、持ち主のドメインに置く。
  - `AccountId` は identity、`ProfileId` は profile の `values` に置く。
- 持ち主のドメインがないものだけを、各 crate の `shared` に置く。
  - UUID の形式の判定、`PortError`、`Clock`、middleware など。
  - 一覧のカーソル（`Cursor`・`Listed`）と、閲覧判定で取り除いて足りないときに続きを取るページ（`Page`・`fill`）は、`application` の `shared` に置く。
    - カーソルは `infrastructure` が作って読む、中身の見えない値にする。
  - `shared` の中は、役割のディレクトリに分けない。
- `testing` は、ドメインごとのディレクトリに分ける。
  - 他の crate と同じ並びにするため。
  - ドメインに属さないもの（固定した時計、テスト用の DB の準備）は `shared` に置く。

### Domain

- 規則のあるもの（クチコミ・カルテ・投稿・プロフィール・予定・メディア）は、集約の型に規則を持たせる。
- 規則のないもの（ブックマークなど）は、値だけの型にする。
- ID は種類ごとに型を分ける（`ProfileId`・`AccountId`・`MediaId`）。
  - 取り違えをコンパイルで止めるため。
- 別のドメインのものは、`values` だけを使う。
  - `policies` は、別のドメインの事実を引数で受け取る。

### Application

- use case は、具体型ではなく `Arc<dyn Port>` を受け取る。
- port の失敗は、中身を隠した型 `PortError` で表す。
  - DB や S3 のエラー型を `application` に出さないため。
  - 呼び出し側が区別する失敗（重複など）があるときは、port が専用のエラー型を返し、残りを `PortError` にする。
- use case は、use case ごとのエラーを返す。
  - 規則の違反、対象が無いこと、`PortError` を区別する。
- 別のドメインを使うときは、相手の use case を直接呼ぶ。
  - 相手の port や repository は使わない。
  - 間に trait を挟まない。
    - 同じ層で、use case 単位では循環しないため。
- 文字列の ID は、use case が解析する。
  - 読めない ID への応答が、use case ごとに違うため（「見つからない」「対象がキャストではない」など）。
  - handler は、要求の message を、型を変えずに use case の入力へ詰め替える。
    - proto の enum の変換と、0 を値なしとする変換だけは handler で行う。
- 現在時刻は `Clock` という port から得る。
- 署名付き URL は use case が作り、presenter は変換だけを行う。
  - 別のドメインが media を URL 付きで返すときは、media の `GetMediaFiles` を呼ぶ。
- 返す future が `Send` でなければならない所では、async closure（`AsyncFnMut`）を受け取らず、future を返す closure を受け取る。
  - async closure の future は、use case を借りると `Send` にならず、handler から呼べないため。

### Transactions

- port の 1 回の呼び出しを、1 つの transaction にする。
  - 同じドメインの表なら、1 回の呼び出しで複数を書いてよい。
  - 行のロックは読み取りに数え、別のドメインの行でもよい。
    - Ruby の monolith と並べて動かす間も、同じ行のロックで直列になるため。
- 読んで規則を当ててから書く操作は、次の形の port にする。

```rust
pub enum Decision {
    Save,
    Keep,
    Delete,
}

pub type Change<'a> = &'a mut (dyn FnMut(&mut Review) -> Result<Decision, ReviewRejection> + Send);

pub enum ReviewKey {
    Review(ReviewId),
    Event(EventId),
}

pub enum Updated {
    Saved(Review),
    Kept(Review),
    Deleted(Review),
}

pub enum UpdateError {
    NotFound,
    Rejected(ReviewRejection),
    Port(PortError),
}

#[async_trait]
pub trait ReviewRepository: Send + Sync {
    async fn update(&self, key: ReviewKey, change: Change<'_>) -> Result<Updated, UpdateError>;
}
```

- `change` は、集約の規則の違反を `domain` の型（`ReviewRejection`）で返す。
  - 集約のメソッドが返すエラーと同じ型にし、`change` はそれをそのまま返す。
  - 拒否したときは、transaction を rollback して `Rejected` を返す。
- `update` は、`Decision` に値を持たせる代わりに、更新後の集約を `Updated` で返す。
  - `Saved` は、書いた後に同じ transaction で読み直した集約にする。
    - DB が持つ値（時刻の精度など）で応答するため。
  - `Kept` は読んだときの集約、`Deleted` は消す前の集約にする。
    - 消した集約の添付を、use case が後片付けするため。
  - 対象が無いときは `NotFound` を返す。
- 作る操作の port（`create`）も、書いた後に同じ transaction で読み直した集約を返す。
- 子の ID から始まる操作は、対象を子の ID で指定する（`ReviewKey::Event`）。
  - repository は、1 回の呼び出しの中で、子から親を探して親の行をロックし、集約を読む。
  - use case は、集約の中の子を ID で探して操作する。
  - 先に親の ID を引いてから `update` を呼ぶ形は採らない。
    - 1 回の呼び出しを 1 つの transaction にする規則を、そのまま守れるため。
- 子は、差分で保存する。
  - repository は、読んだときの集約と `change` の後の集約を比べ、変わった行だけを書く。
    - 親の行は、値が変わったときだけ更新する。
    - 子は ID で比べ、増えたものを挿入し、変わったものを更新し、無くなったものを消す。
    - 子が持つ値の並び（出来事の添付など）は、変わった子の分だけ消して入れ直す。
  - 集約ごと置き換える形は採らない。
    - 親の値だけを変えるときにも、全部の子を書き直すため。
  - 並走する Ruby の monolith の書き込みも、同じ親の行をロックしてから行うので、差分で書いても書き込みを失わない。
- `change` の中では、DB や S3 を呼べない。
  - 別のドメインに尋ねることは、`update` の前に済ませて渡す。
- ドメインをまたぐ書き込みは、途中で失敗してもやり直せば揃うように作る。
  - 後の書き込みが使う ID は、先に決めて保存しておく。
    - お知らせ付きの予定は、投稿の ID を予定に保存してから、その ID で投稿を作る。
    - やり直しで投稿が二重にできないようにするため。
  - 消す操作は 2 回実行しても同じ結果になるようにし、操作の対象を最後に消す。
- プロフィールの削除は、profile の use case が各ドメインの削除の use case を順に呼び、プロフィールの行を最後に消す。
  - 仕様書（`dystopia/docs/features/profiles.md`）の「1 つのトランザクションで消す」は、profile を Rust に移すときに直す。
- `update` が Ruby の monolith の書き込みと直列になることは、`infrastructure` のテストで実際の Postgres を使って確かめる。
  - 同じ集約に、Rust の `update` と、Ruby と同じ SQL（`FOR UPDATE` の後の書き込み）を並べて走らせる。

### Queries

- 書き込みの SQL は、自分のドメインの表だけに触れる。
- 読み取りの SQL は、`infrastructure` の中でだけ、別のドメインの表も読んでよい。
  - 閲覧判定をメモリ上で行うと、一覧のために大量の行を読むため。
- 別のドメインの規則による判断が要るときは、相手の use case を呼ぶ。
  - 条件で絞るだけなら、SQL で読んでよい。
- 1 つのドメインの中で複数のファイルが使う SQL の断片は、`postgres/<domain>/sql.rs` に `macro_rules!` で置き、`concat!` でつなぐ。
  - sqlx は `'static` の SQL しか受け取らず、`format!` で組み立てた文字列を渡せないため。
- 別のドメインの SQL の断片は使わない。
  - 別のドメインの表を読むときも、条件は読む側のファイルに書く。
    - 断片を共有すると、別のドメインの SQL の変更が読む側を黙って変えるため。
- 条件が変わる SQL も、文字列を組み立てず、1 つの静的な SQL で書く。
  - あるかないかが変わる条件は、NULL を渡せる bind で書く（例: `$2::timestamptz IS NULL OR ...`）。
  - ID の並びは、配列の bind と `= ANY($1)` で書く。
  - sqlx の `QueryBuilder` は使わない。
- 同じ規則を `domain` と SQL の両方で使うときは、`domain` を正解とし、SQL が同じ結果を返すことをテストで確かめる。
  - SQL でしか使わない条件は、SQL だけに書く。
    - 表示できるプロフィールの条件は、これに当たる。

### External HTTP

- 外への HTTP の client は、`infrastructure` の、技術の名前のディレクトリに置く。
  - Web Push は `web_push` に置く。
  - 技術の中の部品（暗号化・署名・送信）は、ドメインで分けずにそのディレクトリの直下に置く。
- use case は、client を `application` の port を通して呼ぶ。
  - Web Push は notifications の `PushSender` を通す。
  - HTTP と TLS の型を `application` に出さないため。
- テストは、接続先の作り方（connector）を受け取るコンストラクターで、通信の手段を差し替える。
  - Web Push は `WebPushSender::with_connector` で、本番の `new` は `hyper-rustls` の connector を渡す。
  - テストは HTTPS ではないローカルのサーバーにつなぐ connector を渡し、送った要求をそのサーバーで確かめる。
- TLS の証明書は、`webpki-roots` の一覧を使う。
  - Lambda のイメージの証明書の束に頼らないため。
- TLS の暗号の実装は、connector を作るときに aws-lc-rs の provider を引数で渡す。
  - sqlx が rustls の ring も有効にするので、rustls が既定の provider を 1 つに決められないため。
  - プロセス全体の既定を設定する `install_default` は呼ばない。
    - 部品の動作を、プロセスで 1 回だけ設定できる全体の状態に頼らせないため。

### Presentation

- 認証と access log は、全 service の手前の middleware が 1 回ずつ行う。
  - service の登録は 1 つの関数だけで行い、その関数が必ず middleware で包む。
  - middleware を通らない要求は、handler が拒否する。
- 呼び出し元の判定は、`application/profile` の use case にする。
  - middleware はそれを呼び、結果を要求に付けて handler に渡す。
- handler は、呼び出し元から要るものを、`presentation` の `shared` の入口で取り出す。
  - 使用中のプロフィールが要る RPC は、`acting_profile` を使う。
  - アカウントは要るがプロフィールは要らない RPC は、`acting_account` を使う。
    - ログインしていなければ `UNAUTHENTICATED` にし、プロフィールは見ない。
    - 通知の `GetPushConfig` と `ClaimPushEndpoint` が当たる。
- use case のエラーを gRPC の status に変えるのは handler だけにする。
  - エラーの種類はすべて列挙し、`_` でまとめない。
- presenter は、別のドメインの presenter を呼んでよい。
  - use case と同じく、同じ層で循環しないため。
  - クチコミの presenter は、profile の `ProfileSummaryPresenter` を呼ぶ。
- 伏せる・返さないの判定は、presenter ではなく、`domain` の `policies` と use case で行う。
  - presenter は、use case が決めた結果を message に変えるだけにする。

### Server

- `main.rs` は、設定を読み、DB につなぎ、組み立てて起動するだけにする。
- 依存は `composition` で手で組み立て、ドメインごとに 1 ファイルにする。
  - DI の仕組みと自動の登録は入れない。
    - 何を提供するサーバーかを、コードから読めるようにするため。
- `composition` のドメインごとのファイルは、そのドメインの use case をまとめた構造体を返す関数を持つ。
  - 別のドメインの use case が要るドメインは、その構造体を引数で受け取る。
  - 別のドメインに渡す use case は、構造体の中で `Arc` で持つ。
- `composition::server` が、依存の順にドメインを組み立て、service を登録する。
  - 順は identity → media → profile → social → review → notifications になる。
  - `main.rs` に、ドメインの名前を出さないため。
- 環境変数を読むのは `server` だけにし、他の crate には型付きの値を渡す。
- AWS の認証情報だけは、AWS SDK が環境変数から自分で読む。
  - `infrastructure` の `s3` が SDK の標準の探し方（環境変数、共有設定、実行環境のロール）に任せ、設定の型を通さないため。

### Tests

| crate | 確かめること | 使うもの |
|---|---|---|
| `domain` | 規則 | なし |
| `application` | 手順とエラー | 偽の port |
| `infrastructure` | SQL と S3 への要求 | Postgres、偽の S3 |
| `presentation` | status と応答の変換、middleware | 偽の port |
| `server` | 組み立てたサーバーの挙動、crate の依存、ソースの規則 | Postgres、gRPC |

- テストは `tests/integration/` に置き、`src` と同じ並びにする（ユーザーが選んだ）。
  - 本番のファイルにテストを混ぜないため。
  - テストだけを直したときに、本番のコードを再コンパイルしないため。
  - 実行ファイルは crate ごとに 1 つにまとめる。
  - `server` の `tests/integration/` だけは、`src` と同じ並びにせず、確かめる対象ごとにファイルを分ける。
    - `server` は組み立てたサーバーを外から確かめ、`src` の `main.rs`・`vars.rs`・`composition` に 1 対 1 で対応しないため。
    - `startup.rs`・`review.rs`・`notifications.rs` はバイナリを起動して確かめる。
      - `review.rs` は、実際の組み立てを通して、クチコミの閲覧・伏せる表示・添付を gRPC 越しに確かめる。
    - `media.rs` と `caller.rs` は、部品を Postgres とともに手で組み合わせて確かめる。
    - `architecture.rs` は、crate の依存とソースの規則を確かめる。
    - `support.rs` は、バイナリを起動する部品を持つ。
- 外から見えないものを使うテストだけ、別ファイル `tests.rs` に置く。
  - `src` のファイルに残すのは `#[cfg(test)]` と `mod tests;` だけにする。
  - テストのためだけに公開しない。
    - 外から使うテストは、公開している API を通して確かめる。
    - 協力者を差し替える口は、テストのためだけの公開ではなく通常の注入なので、公開してよい。
      - access log の出力先（`AccessLog`・`AccessLogEntry`・`GrpcServer::with_access_log`）と、それを受け取る `Middleware`。
      - 待ち受けの listener（`GrpcServer::serve_on`）。
      - S3 の client（`S3MediaStorage::with_client`）。
      - Web Push の connector（`WebPushSender::with_connector`）。
  - `testing` は、`application` と `domain` の `src/` の中のテスト（`tests.rs`）からは使わない。
    - `testing` はこの 2 つの crate を使っていて、`src/` の中のテストから使うと、同じ crate が 2 つの別の型として扱われてコンパイルできないため。
    - それ以外の crate の `tests.rs` と、すべての crate の `tests/` からは使える。
- 試作のテストのうち gRPC 越しの挙動を確かめるものは、アサーションを変えずに残す。

## Applying to media

- 対象は `media.v1.MediaService` の 3 つの RPC と、呼び出し元の判定。
- 挙動・環境変数・ポート・access log の形は変えない。
  - 仕様は [メディア](../../../dystopia/docs/features/media.md) と、試作の spec の RPC・Authentication・Storage・Lambda の節。
- media のキーの規則と種別の規則は `domain` に置く。
- Ruby が書いた古い行（値の無い列がある行）も読める。
- stub は `crates/presentation/src/grpc/stub` に生成し、commit する。
- 試作の spec の Layout の節は、この設計への参照に差し替える。
- `dystopia/server/README.md` の Layout と Request Flow を、この形に書き直す。
- media には、読んで規則を当ててから書く集約がない。
  - `update` の形は、クチコミ（[Dystopia Rust Review Design](2026-12-03-dystopia-rust-review-design.md)）が使う。

## Open Points

次の項目は、media とクチコミでは決める必要がなく、意図して決めていない。
これらは、必要とする最初のドメインを移す前に決める。

- 上限の中で作る操作を、集約ではない行のロックとともにどう書くかを決めていない。
  - プロフィールの作成は identity のアカウントの行をロックして直列にしていて、`update` が扱う集約の行ではないため。
  - クチコミの作成には上限がなく、この形を試せていないため。
- use case の呼び出しがドメインの単位で循環するときの組み立て方を決めていない。
  - `composition::server` はドメインを依存の順に組み立てて構造体を渡すので、互いの use case を使う 2 つのドメインは、どちらも先に組み立てられないため。
  - クチコミが使うドメインの間では、循環が起きなかったため。
- ログインしていない呼び出し元を受け付ける RPC の handler の入口を決めていない。
  - アカウントは要るがプロフィールは要らない場合は、Presentation の `acting_account` で決まっている。
  - identity を移す前に決める。
- 書き込みの use case が 1 つのエラー型を共有するかを決めていない。
  - クチコミの書き込みの use case 6 つが、`From<WriteFailure>` の同じ変換をそれぞれ書いているため。
  - 作者でないときと対象がないときの、利用者に見せる文言が、クチコミの port のファイル（`review_repository.rs`）にあるため。

## Left to the builder

- crate と lib の名前の細部、workspace の `Cargo.toml` の書き方。
- 依存の検査の実装。
- 試作のテストを、どの crate に置き直すか。
- commit の分け方。
