# Dystopia Rust Rewrite Design

## Intent

Ruby の monolith（`dystopia/monolith`）を、すべて Rust のサーバー（`dystopia/server`）に書き直す。
media とクチコミを Rust で作った結果（#2092）を見て、ユーザーが全部書き直すと決めた。
動機は、技術的な興味と流行り、GC で止まらないこと、型の厳しさである。
Rust にする利点（起動の速さ、少ないメモリ、待ち行列で詰まらないこと）は、Ruby のプロセスがなくなって初めて全部が手に入る。
そのため、途中で止めず、Ruby を消すところまで進めることを先に決める。

## Goals

- Ruby の monolith が提供する gRPC の RPC と、定期・手動の処理（task 関数）を、billing を除いてすべて Rust で同じ挙動にする。
- 本番の Lambda から Ruby のプロセスをなくし、frontend と Rust のサーバーの 2 つにする。
- `dystopia/monolith` の Ruby のコードとテストと CI を消す。
- 土台の設計（[Rust Monolith Architecture](2026-12-01-dystopia-rust-monolith-architecture-design.md)）の規則で全ドメインを書く。

## Non-goals

- billing（課金）を Rust に移すこと。
  - 本番では一度も動いていない（下の Billing の節）ので、移さずに消す（ユーザーが選んだ）。
  - 課金を始めるときに、外へ出られる構成と一緒に Rust で作り直す。
- billing を消す以外に、仕様（`dystopia/docs/features/*.md`）を変えること。
  - 書き直しの途中で見つけた仕様の穴は、別の Issue にする。
- frontend を書き直すこと。
- EKS に戻すこと。
  - Lambda の構成のまま進め、EKS 向けの定義は、Ruby の分を Rust の分に置き換えるだけにする。
- 本番の既存データを移すこと。
  - 最後に DB を作り直す（ユーザーが選んだ）。

## Anti-goals

- Ruby と Rust の両方に同じ実装が、終わりの見えないまま残ること。
- 書き直しの途中で、利用者から見た挙動が変わること。
  - 返す status の code と文言、伏せる条件、一覧の並び、カーソルを含む。
- 最後に捨てるためだけのコードを書くこと（Ruby から Rust を呼ぶ橋など）。

## Constraints

- 本番は Lambda で、1 つの関数の中で Ruby・Rust・Next.js の 3 つのプロセスが動いている。
  - Lambda からは外のインターネットに IPv4 で出られない。
- 表は Ruby の migration（`dystopia/monolith/config/db/migrate`）が持ち、Ruby と Rust が同じ表を読み書きする。
- Ruby の slice は互いを直接呼ぶ。
  - profile は、プロフィールの削除のときに bookmarks・footprints・media・messaging・notifications・post・schedule・social・identity を呼ぶ。
  - identity は、アカウントの退会と削除のときに billing・notifications・profile を呼ぶ。
  - そのため、Rust に移した順に Ruby の slice を消すことはできない。
- 本番のデータは、アカウント 1 つ、投稿 2 件、メディア 10 件だけである（2026-12-04 に確認した）。
- 依存の追加はユーザーの承認が要る。
  - crate を足すときは、ドメインの plan の段階で名前と理由を挙げて承認を得る。
- RDS・Cognito・S3 の定義は `dystopia/monolith/aws` にある。
  - Ruby のコードではないので、消さずに移す。
- e2e の初期データは Ruby の seed（`dystopia/monolith/config/db/seeds`）が入れている。

## Approaches

| 案 | 内容 | 採否 |
|---|---|---|
| ドメインごとに向け先を切り替え、Ruby は最後に消す | 移したドメインから本番の向け先を Rust にし、Ruby の slice は直さずに残して、最後にまとめて消す | 採用 |
| 全部できるまで Ruby のまま、最後に一度に切り替える | 本番は最後まで Ruby で動かす | 不採用 |
| ドメインを移すたびに Ruby の slice も消す | 残る Ruby から Rust を gRPC で呼ぶ橋を作る | 不採用 |

- 採用した案は、移すたびに本番で確かめられる。
  - 表を共有しているので、Ruby の profile と identity が削除のときに古い slice を呼んでも、データは正しく消える。
- 最後に一度に切り替える案は、本番での確認が最後に集中し、利用者が少なく危険が小さいという今の利点を活かせない。
- 移すたびに消す案は、最後に捨てる橋を書くことになる。

## Design

### Order

| 段 | ドメイン | RPC の数 | Ruby の行数 | この段に置く理由 |
|---|---|---|---|---|
| 0 | review | 11 | 1,542 | #2127 を merge し、本番の向け先を Rust に切り替える |
| 1 | notifications | 11 | 1,021 | 外への HTTP（Web Push）を初めて書く |
| 1 | messaging | 7 | 978 | メッセージの送信で notifications の送信を呼ぶ |
| 2 | feed | 1 | 244 | 他のドメインから呼ばれない |
| 2 | bookmarks | 4 | 309 | 同上 |
| 2 | footprints | 4 | 410 | 同上 |
| 2 | discovery | 5 | 536 | 同上 |
| 2 | schedule | 3 | 511 | 同上 |
| 2 | karte | 10 | 1,037 | 同上 |
| 2 | post | 15 | 2,322 | 同上（いちばん大きい） |
| 2 | report | 1 | 271 | karte・messaging・post・review の後に置く |
| 3 | social | 16 | 1,081 | profile と多くのドメインが頼る |
| 3 | profile | 10 | 1,259 | ほぼ全部のドメインが頼る |
| 3 | identity | 6 | 462 | アカウントと Cognito。最後に移す |
| 4 | （Ruby と billing を消す） | | | |

- 段 0 は、review の本番の向け先を切り替え、向け先の仕組み（下の Routing）を入れる。
  - media は本番で Rust に向いているので、同じ仕組みに載せ替える。
- 段 1 は、外への HTTP を初めて書く。
  - Web Push は応答の前に送り終える（Ruby も、送信の終わりを待ってから応答する）。
    - Lambda が応答の後に処理を止めることの影響は受けない。
  - Lambda から外へ IPv4 で出られない中で、Web Push の送信先に届くかを先に確かめる。
- 段 2 の中の順は、plan を書くときに決めてよい。
  - report は最後に置き、profile の判定は最小限の use case を作って使う（クチコミと同じ）。
- 段 3 は、頼られる順（social → profile → identity）に移す。
- 段 4 は、全ドメインの向け先が Rust になった後に行う。

### Per domain

1 つのドメインを、次の順に作る。

1. ドメインの plan を書く。
   - 仕様は Ruby の実装と `dystopia/docs/features/*.md` で、Ruby の spec の場合を移す。
   - 次のドメインだけ、plan の前に短い設計書を書く。
     - 段 1 の notifications: 外への HTTP の client の形と、テストでの差し替え。
     - 段 3 の各ドメイン: 土台の設計の Open Points のうち、そのドメインで要るもの（下の Settle in stage 3）。
   - ほかのドメインは、決めた規則を当てるだけなので、設計書は書かない。
2. 層ごとの PR の stack にする（ユーザーが選んだ）。
   - 規則と判定（domain・policies）。
   - repository（infrastructure）。
   - use case（application）。
   - gRPC と組み立て（presentation・server）と、e2e の向け先。
   - 本番の向け先の切り替え。
     - 切り替えだけを小さい PR に分け、ほかと別に判断できるようにする。
3. 本番で確かめる。
   - 本番の向け先を切り替えた後、ユーザーがその機能を画面で使い、Rust の access log に要求が届き、エラーがないことを見る。

- 他のドメインの判定が要るときは、まだ Rust にないものだけを最小限の use case として作る（クチコミと同じ）。
  - 後でそのドメインを移すときに、作った use case を広げる。
- 向け先を切り替えた Ruby の slice は、それ以降は直さない。
  - 仕様の変更や不具合の直しが要るときは、Rust 側だけを直す。

### Settle in stage 3

土台の設計の Open Points のうち、次の 3 つは段 3 で要る。
それぞれ、最初に要るドメインの短い設計書で決め、土台の設計に規則として足す。

| Open Point | 最初に要るドメイン | 要る理由 |
|---|---|---|
| 互いを呼び合うドメインの組み立て | profile | プロフィールの削除が messaging・notifications などを呼び、それらは profile の判定を使う |
| 集約ではない行のロックの下で、上限の中で作る操作 | profile | プロフィールの作成は、アカウントの行をロックして数の上限を守る |
| 閲覧者がいなくてもよい RPC の入口 | identity | アカウントの作成などは、プロフィールのない呼び出し元から呼ばれる |

### Routing

- frontend は、gRPC の client ごとに向け先を選ぶ。
  - 今は `MEDIA_SERVICE_URL` と `REVIEW_SERVICE_URL` の 2 つがある。
- ドメインごとの環境変数を増やさず、1 つの仕組みにまとめる（私の案）。
  - Rust のサーバーの URL（`SERVER_URL`）と、Rust に向けるサービスの一覧（`SERVER_SERVICES`、例: `media,review`）にする。
  - ドメインの数だけの環境変数が、途中で Lambda と e2e と frontend に並ぶのを避けるため。
  - 最後に Ruby を消すときに、一覧ごと消して、全部を Rust に向ける。
- e2e は、作ったドメインを常に Rust に向ける。
- 本番は、切り替えの PR で一覧にドメインを足す。

### Billing

- billing は、本番で一度も動いていない。
  - 本番の Stripe の設定は、Lambda から外へ出られないため `"disabled"` になっている。
  - frontend に billing の client がない。
  - Stripe の webhook の受け口は Hanami の HTTP の route で、Lambda でも EKS でも gRPC のプロセスしか動いていないため、受け取れていない。
- Rust には移さず、段 4 で消す（ユーザーが選んだ）。
  - Ruby の billing の slice、`proto/dystopia/billing`、`billing` の schema、Stripe の設定（`lambda.tf` と monolith の settings）、仕様書の `features/billing.md` と `data-model.md` の該当の節、`rake billing:reconcile` を消す。
- identity を Rust に移すときは、退会と削除のときの billing の呼び出しを持ち込まない。
  - 退会のときの購読の解約と、削除のときの課金の情報の削除は、課金を作り直すときに足す。

### Tasks

task 関数（`dystopia-task`）は、今は Ruby の rake と hanami を呼ぶ。

| task | 今 | 最後の形 |
|---|---|---|
| `migrate` | `hanami db migrate` | Rust の migration を当てる |
| `purge_deactivated` | `rake account:purge_deactivated`（毎日 4 時に Scheduler が呼ぶ） | Rust のバイナリの subcommand |
| `psql` | `psql` | 変えない |

- subcommand は、サーバーと同じバイナリに置く。
  - 組み立て（composition）を共有できるため。

### End state

段 4 で、次を行う。

1. DB を作り直す（ユーザーが選んだ）。
   - 表の定義を、Rust の migration として 1 から書く。
     - billing を除いた今の表と同じ形にし、Ruby の migration の履歴は持ち込まない。
   - 本番の DB を空にしてから、Rust の migration を当てる。
     - 消えるのはアカウント 1 つ、投稿 2 件、メディア 10 件で、ユーザーが承知している。
     - S3 のメディアのファイルも消す。
     - Cognito のユーザーも消し、ユーザーは新しく登録し直す（私の案）。
       - DB のアカウントが消えた後に Cognito のユーザーだけが残ると、ログインできてもアカウントがない状態になるため。
   - 本番には初期データを入れない（私の案）。
2. e2e の初期データを、Ruby の seed から Rust に移す。
   - Rust のバイナリの subcommand にする（私の案）。
     - 組み立てと domain の規則を通して入れられるため。
3. Lambda から Ruby をなくす。
   - `image/start` を frontend と Rust の 2 つのプロセスにする。
   - Lambda Web Adapter の readiness を、Ruby のポートから Rust のポートに変える。
   - Dockerfile から Ruby の段を消す。
4. `dystopia/monolith` と billing を消す。
   - RDS・Cognito・S3 の定義（`dystopia/monolith/aws`）は、Rust のサーバーの側に移す。
   - EKS 向けの定義（`dystopia/monolith/kubernetes`）は、Rust のサーバーの分に置き換える。
     - migrate の Job と purge の CronJob も、Rust の subcommand を呼ぶ形にする。
   - CI（`dystopia-monolith-test`）と、release・deploy の設定から monolith を消す。
5. frontend の向け先の仕組み（`SERVER_SERVICES`）を消し、全部を Rust に向ける。
6. docs を、Ruby のない構成に直す。
   - 土台の設計の Constraints から、Ruby と並べて動かす前提を消す。

### Tests

- 各ドメインで、Ruby の spec の場合を Rust のテストに移す（クチコミと同じ）。
  - 移さない場合は、理由をドメインの plan に書く。
- e2e は、作ったドメインを Rust に向けて全部通す。
- 段 4 の後は、e2e がすべて Rust に向いた状態で通ることを確かめる。

### Docs

- 各ドメインの plan は `docs/superpowers/plans/` に置く。
- 短い設計書は `docs/superpowers/specs/` に置き、決めた形は土台の設計に規則として足す。
- 進み具合は #2092 に報告する。

## Open Points

- Rust の migration の道具（sqlx の migrate か、別の道具か）は、段 4 の前に決める。
  - 途中は Ruby の migration が表を持つので、決めなくても進められる。
- 書き直しの途中で表の形を変えたくなったときの扱いは、決めていない。
  - 変えるなら、Ruby の migration で変え、Ruby と Rust の両方を合わせる。
  - 向け先を切り替えた後の Ruby は直さない方針なので、表を変えるのは、そのドメインの Ruby がもう呼ばれないときに限る。
- Lambda から Web Push の送信先に届くかは、確かめていない。
  - 届かなければ、段 1 の短い設計書で、外へ出る経路を決める。

## Left to the builder

- 段 2 の中の順（report を最後に置く範囲で）。
- ドメインごとの PR の行数の目安と、stack の枚数の細部。
- subcommand の名前。
