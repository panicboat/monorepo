# Dystopia Rust Notifications Design

## Intent

全部を Rust に書き直す計画（[Rust Rewrite](2026-12-04-dystopia-rust-rewrite-design.md)）の段 1 の最初のドメインとして、通知（notifications）を Rust に移す。
段 1 の目的は、まだ試していない形を、他のドメインを積む前に決めることである。
notifications で決めるのは、外への HTTP（Web Push の送信）の形と、それをテストで差し替える形である。
Web Push を送るのは通知を作る側のドメインで、Rust で送る必要が最初に出るのは、次に移す messaging（メッセージを送ったときの push）である。
そのため、送る部品を notifications と一緒に作る。

## Goals

- `notifications.v1.NotificationService` の 11 個の RPC を、Ruby と同じ挙動で Rust に作る。
- Web Push を送る use case（Ruby の `SendPush`）を Rust に作り、messaging から呼べるようにする。
- 本番の向け先の一覧に `notifications` を足す。

## Non-goals

- 通知を作る処理（Ruby の `Emit`）を Rust に作ること。
  - 呼ぶのは post と social で、それぞれを移すときに作る。
- プロフィールとアカウントの削除のときに購読を消す処理（Ruby の `PurgeProfile`・`PurgeAccount`）を Rust に作ること。
  - 呼ぶのは Ruby の profile と identity で、それぞれを移すときに作る。
- 仕様（`dystopia/docs/features/notifications.md`）を変えること。

## Constraints

- Web Push は、送る中身の暗号化（RFC 8291、`aes128gcm`）と、送り元の署名（VAPID、RFC 8292）が要る。
- VAPID の鍵は、本番では OpenTofu の `tls_private_key`（ECDSA P-256）が作り、`VAPID_PRIVATE_KEY` に PEM（`EC PRIVATE KEY`、RFC 5915）で入る。
  - 連絡先は `VAPID_SUBJECT` に入る。
  - この 2 つは Lambda の中の全プロセスが受け取る（`shared_environment`）。
- Lambda からは、IPv4 では外へ出られず、IPv6 では出られる（`ipv6_allowed_for_dual_stack`）。
  - 本番から Web Push を送ったことはまだなく、送信先に届くかは確かめていない（2026-12-05 時点で、通知は 0 件、購読は 1 件）。
- 依存の追加はユーザーの承認が要る。

## Approaches

| 案 | 内容 | 採否 |
|---|---|---|
| 暗号の部品で自分で書く | 暗号化と署名を `aws-lc-rs` で書き、送信は `hyper` 1.x・`hyper-util`・`hyper-rustls` で行う | 採用（ユーザーが選んだ） |
| `web-push` 0.11 | 1 つの crate で済む | 不採用 |
| `sad-web-push` 0.12 | `web-push` の rustls 版の fork | 不採用 |

- 採用した案で使う crate は、すべて AWS SDK を通してすでに lockfile にある。
  - 新しくダウンロードする crate はなく、Cargo.toml に直接の依存として足すだけである。
  - 暗号は AWS SDK と同じ実装（AWS-LC）を使う。
- `web-push` 0.11 は 2025 年 2 月から更新がなく、古い `hyper` 0.14 と OpenSSL に頼るため、Lambda のイメージに OpenSSL が要る。
- `sad-web-push` 0.12 は 2026-11-21 に公開されたばかりで、使われた実績がほとんどない。

## Design

### Push sender

- `application/notifications/ports` に、送る口（`PushSender`）を置く。
  - 1 つの購読（endpoint・`p256dh`・`auth`）に、中身（`PushMessage` の title・body・url）と優先度（通常・高）を渡して送る。
  - 中身を JSON の文字列にするのは `infrastructure` の送信の部品で、port は JSON を知らない。
  - 結果は「届いた」「購読が無効」「失敗」の 3 つにする（Ruby の `:delivered`・`:gone`・`:failed`）。
  - 公開鍵（base64url）を返す。
  - VAPID が設定されていないときは、送る口を作らず、use case が「送らない」と判断できる形にする。
- `infrastructure` に、技術の名前のディレクトリ `web_push` を置く。
  - 暗号化（RFC 8291）、署名（RFC 8292）、送信を、別のファイルにする。
- 送信の要求は、Ruby の `web-push` gem と同じにする。
  - 有効期間（`TTL`）は 86,400 秒、優先度（`Urgency`）は `normal` か `high`。
  - 接続・読み取りの時間切れは 3 秒。
  - 404 と 410 は「購読が無効」、それ以外の失敗と時間切れは「失敗」にする。
- TLS の証明書は、`webpki-roots` の一覧を使う。
  - Lambda のイメージの証明書の束に頼らないため。
- `SendPush` は、受信者の購読のすべてに並べて送り、すべての結果を待ってから戻る（Ruby と同じ）。
  - 応答の後に続く処理を作らないため、Lambda が応答の後に処理を止めることの影響を受けない。
  - 「購読が無効」の endpoint は、プロフィールに関係なくすべて消す（仕様のとおり）。
  - 送れなくても、呼んだ操作は失敗させない。

### Account-only RPCs

- `GetPushConfig` と `ClaimPushEndpoint` は、使用中のプロフィールがなくても、ログインしたアカウントなら呼べる（Ruby の `authenticate_account!`）。
  - アプリを開いた直後や、プロフィールを作る前に呼ばれるため。
- handler の入口に、アカウントだけを求めるもの（`acting_account`）を足す。
  - 呼び出し元の判定（middleware）が付けた結果からアカウントだけを取り出し、ログインしていなければ `UNAUTHENTICATED` にする。
  - プロフィールを求める入口（`acting_profile`）と同じファイルに置く。
- 土台の設計の「閲覧者がいなくてもよい RPC の入口」のうち、アカウントは要るがプロフィールは要らない場合は、これで決まる。
  - ログインもしていない呼び出し元を受け付ける場合は、identity を移すときに決める。

### Settings

- `server` の `Vars` が `VAPID_PRIVATE_KEY` と `VAPID_SUBJECT` を読み、notifications の組み立てに渡す。
  - どちらかが空なら、送る口を作らない（Ruby と同じく、何も送らず、公開鍵は空）。
  - 鍵の PEM が読めないときは、起動を失敗させる。
    - 黙って送らない状態で動き続けないため。

### Tests

- 暗号化は、RFC 8291 の Appendix A の値で確かめる。
  - 送り手の一時的な鍵と salt を引数で受け取る内部の関数を作り、本番は乱数で作った値で、テストは Appendix A の値で呼ぶ。
- 署名は、作った JWT を公開鍵で検証して確かめる。
- 送信は、テストの中で立てた HTTPS ではないローカルのサーバーに送り、ヘッダー（`Content-Encoding`・`TTL`・`Urgency`・`Authorization`）と、状態の番号ごとの結果を確かめる。
  - そのため、送信の部品は接続先の作り方を外から渡せるようにする（本番は `hyper-rustls`）。
- `SendPush` は、偽の送る口で、送る条件・送り先・中身・「購読が無効」のときの削除を確かめる。
- Ruby の notifications の spec の場合を移す（全体の設計のとおり）。

### Rollout

1. 層ごとの PR の stack で作る（全体の設計のとおり）。
2. 本番の一覧に `notifications` を足す PR を、小さく分ける。
3. 本番で確かめる。
   - 通知の一覧・既読・設定・端末での受け取りのオンとオフを、ユーザーが画面で使う。
   - Web Push の送信は、messaging を移すまで Rust からは起きない。
     - Ruby が送る push（フォローなど）が届くかは、Lambda から外へ出られるかの確認として、先にユーザーに見てもらう。

## Open Points

- 本番の Lambda から Web Push の送信先（Apple・Google など）に届くかは、確かめていない。
  - 届かなければ、Lambda から外へ出る経路を、messaging を移す前に決める。

## Left to the builder

- 型・関数・ファイルの細かい名前。
- `web_push` の中のファイルの分け方の細部。
- PEM を読む方法（`aws-lc-rs` の鍵の読み込みの前に、base64 を外す処理）。
