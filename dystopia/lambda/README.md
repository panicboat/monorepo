# dystopia Lambda hosting

## What

dystopia を AWS Lambda で動かすための構成。
常時稼働のクラスタを持たずに固定費を抑えるため、frontend（Next.js）・monolith（gRPC）・media・クチコミ・通知・メッセージ・足跡の gRPC を提供する Rust のサーバーを 1 つのコンテナイメージに同居させ、CloudFront と Lambda Function URL の後ろで動かす。

```
Browser → CloudFront → Lambda Function URL → Lambda Web Adapter → Next.js :3000
                                                                    ├→ gRPC 127.0.0.1:50051 → RDS
                                                                    └→ Rust の gRPC（呼ぶのは media・クチコミ・通知・メッセージ・足跡） 127.0.0.1:50052 → RDS・S3
```

frontend は `SERVER_URL` に Rust のサーバーの `http://127.0.0.1:50052` を、`SERVER_SERVICES` に `media,review,notifications,messaging,footprints` を設定し、media・クチコミ・通知・メッセージ・足跡の client がそのサーバーに向く。
それ以外の client は monolith の `127.0.0.1:50051` に向く。
Rust のサーバーは [dystopia/server](../server/README.md) にある。

アプリの機能と slice の構成は [dystopia/docs](../docs/README.md) にある。

## Decisions

| 論点 | 決定 | 理由 |
|---|---|---|
| 実行形態 | frontend・monolith・Rust のサーバーを 1 つの Lambda コンテナに同居 | Lambda Web Adapter は HTTP/1.1 しか中継できず、gRPC サーバーを単体の Lambda として公開できない。同居なら Next.js から `127.0.0.1` の gRPC に届き、アプリのコード変更が要らない |
| cold start | 約 5 秒を受け入れる | 追加費用なしで始められる。Provisioned Concurrency は Fargate の最小構成と同水準の費用になる |
| 外向き通信 | IPv6 の egress-only internet gateway のみ | 固定費ゼロで RDS を private に保てる。NAT instance・NAT Gateway は固定費がかかる |
| S3 への経路 | gateway endpoint | 無料。SDK の dualstack 設定はコード変更が要り、環境変数で一括指定すると Cognito が DNS に存在しない dualstack ホスト名を引く |
| 入口 | CloudFront + Lambda Function URL | 静的ファイルをエッジでキャッシュし、ページ表示時の並列リクエストが Lambda に届かないようにする |
| Function URL の認証 | `NONE` | CloudFront の OAC はブラウザからの POST に body の SHA256 ヘッダを要求し、アプリの API 呼び出しが通らない。直接叩かれてもキャッシュを迂回されるだけで、認証はアプリが行う |
| Terraform の置き場 | データ層は `dystopia/monolith/aws`、VPC は platform の `aws/vpc` にあり、この stack は実行環境だけを持つ | 実行環境を EKS に入れ替えても、VPC とデータ層の state に触らずに済む |
| イメージの更新 | CI が関数のコードを更新し、Terraform は `image_uri` を無視 | migration をアプリ更新より先に実行する順序を Terraform の 1 回の apply では表現できない |
| migration・手動 SQL | 同じイメージの task 用関数を呼ぶ | init の 10 秒制限を避ける。踏み台もクラスタもなく、GitHub Actions からも private な RDS に届かない |
| CI の組み込み方 | 専用 workflow。`workflow-config.yaml` で production の除外を外さない | 外すと pennyworth の stack が CI の対象に戻り、この stack も規約ベースの経路と専用 workflow の両方から apply されうる |

採らなかった構成:

- **monolith を HTTP 化して Lambda を 2 本に分ける**: 全 RPC の transport を書き換える必要があり、EKS に戻す前提と合わない
- **ECS Fargate**: gRPC がそのまま動くが、本体と入口の費用が固定でかかる
- **RDS を public にして Lambda を VPC の外に置く**: 送信元 IP を固定できず、5432 番を全世界に開けることになる
- **静的ファイルを S3 から配信する**: CI にイメージからの取り出しと同期の手順が増える
- **API Gateway HTTP API のみ**: 静的ファイルも毎回 Lambda を通り、ページ表示のたびに並列の実行環境が立ち上がる

## Layout

| パス | 内容 |
|---|---|
| `image/Dockerfile` | 統合イメージ。ビルドコンテキストは `dystopia/` |
| `image/start` | アプリ用関数の起動スクリプト。<br>gRPC（Ruby）・Rust のサーバー・Next.js を起動し、どれか 1 つが終了したら全体を終了する |
| `image/task.mjs` | task 用関数の HTTP サーバー。migration、SQL、退会したアカウントの削除処理の実行を受ける |
| `aws/modules` | Terraform。ECR、Lambda、CloudFront、EventBridge Scheduler |
| `aws/production` | Terragrunt の production 設定 |

データ層（`dystopia/monolith/aws`）の出力は、`aws/production/terragrunt.hcl` の `dependency` で受け取る。

VPC・private subnet・security group `internal` は、platform の `aws/vpc` が作ったものを data source で引く。

## Constraints

- gRPC のポートは 50051。Lambda の Runtime API が `127.0.0.1:9001` を使うため、monolith の既定値 9001 は使えない
- Rust の gRPC のポートは 50052。
  - 50051 は monolith が、9001 は Runtime API が使っている。
- Lambda Web Adapter の起動確認が待つのは 50051 だけで、Rust のサーバーの待ち受けは個別に待たない。
  - Rust のサーバーは DB に接続した直後に待ち受けを始め、monolith の起動が済むまでには待ち受けが済んでいる前提にしている。
- migration は起動時に実行しない。Lambda の初期化は 10 秒で打ち切られる
- 外向き通信は IPv6 と S3 gateway endpoint だけ。どちらも platform の `aws/vpc` が持つ
- IPv4 でしか到達できない Stripe には届かないため、課金は動かない
- アカウントの Lambda 同時実行数の上限が、同時に処理できるリクエスト数の上限になる
- 静かな時間帯の最初のリクエストは cold start で約 5 秒かかる

## Deploy

main への push で `.github/workflows/deploy-dystopia-lambda.yaml` が次の順に実行する。

1. ECR リポジトリだけを apply する
2. イメージをビルドし、commit の SHA と `latest` のタグで push する
3. 全体を apply する
4. task 用関数を新しいイメージに更新し、migration を実行する
5. アプリ用関数を新しいイメージに更新する
6. アプリ用関数の Function URL に問い合わせ、応答がなければ失敗にする

migration が失敗すると 5 は実行されない。成否は invoke のエラー有無に加えて、応答の `task` と `exitCode` で判定する。migration はアプリより先に反映されるため、破壊的なスキーマ変更は 2 回のデプロイに分ける。

関数が動かすイメージは workflow が決める。Terraform は関数の作成時に `latest` を使い、以後は `image_uri` を変更しない。

## Operations

task 用関数 `dystopia-task` を呼べるのは、IAM で `lambda:InvokeFunction` を持つ利用者と、削除処理を呼ぶ EventBridge Scheduler だけ。

migration を手動で実行する。

```bash
aws lambda invoke --function-name dystopia-task \
  --cli-binary-format raw-in-base64-out --cli-read-timeout 900 \
  --payload '{"task":"migrate"}' /dev/stdout
```

SQL を実行する。

```bash
aws lambda invoke --function-name dystopia-task \
  --cli-binary-format raw-in-base64-out \
  --payload "$(jq -nc --arg sql 'select count(*) from identity.accounts' '{task:"psql",sql:$sql}')" /dev/stdout
```

退会したアカウントの削除処理は、EventBridge Scheduler が毎日 04:00（日本時間）に task 用関数を `{"task":"purge_deactivated"}` で呼ぶ。削除処理は冪等で翌日の実行がやり直すため、失敗しても再試行しない（既定の再試行は 24 時間続く）。同じ実行で、作成から 24 時間を過ぎても完了していない登録も削除する（[アカウント](../docs/features/account.md)）。手動で実行する。

```bash
aws lambda invoke --function-name dystopia-task \
  --cli-binary-format raw-in-base64-out --cli-read-timeout 900 \
  --payload '{"task":"purge_deactivated"}' /dev/stdout
```

特定のアカウントを、猶予を待たずに削除する（18 歳未満または高校生と分かった利用者。規約の「利用資格」の条）。ユーザー名からアカウントの ID を引き、退会日時を 90 日より前にしてから削除処理を実行する。消える範囲は退会したアカウントと同じ（[アカウント](../docs/features/account.md)）。同じ実行で、猶予を過ぎた他のアカウントと、24 時間を過ぎても完了していない登録も消える。

```bash
aws lambda invoke --function-name dystopia-task \
  --cli-binary-format raw-in-base64-out \
  --payload "$(jq -nc --arg sql "select account_id from profile.profiles where lower(username) = lower('<ユーザー名>')" '{task:"psql",sql:$sql}')" /dev/stdout
aws lambda invoke --function-name dystopia-task \
  --cli-binary-format raw-in-base64-out \
  --payload "$(jq -nc --arg sql "update identity.accounts set deactivated_at = now() - interval '91 days' where id = '<アカウントの ID>'" '{task:"psql",sql:$sql}')" /dev/stdout
aws lambda invoke --function-name dystopia-task \
  --cli-binary-format raw-in-base64-out --cli-read-timeout 900 \
  --payload '{"task":"purge_deactivated"}' /dev/stdout
```

応答の `exitCode` が 0 以外のとき、invoke の結果に `FunctionError` が付く。`output` は末尾 256 KiB までを返す。

ログは CloudWatch Logs の `/aws/lambda/dystopia` と `/aws/lambda/dystopia-task` にある。

## Tests

```bash
sh dystopia/lambda/aws/modules/tests/contract_test.sh
(cd dystopia/lambda/aws/modules && tofu test)
node --test dystopia/lambda/image/tests/task.test.mjs
bash dystopia/lambda/image/tests/image_test.sh
```

`contract_test.sh` は、この stack が VPC・RDS・Cognito・S3 を持たないことと、`production/terragrunt.hcl` の `mock_outputs` が apply で使われないことを検査する。

`image_test.sh` は Docker を使う。イメージのビルドを含むため、初回は 10 分ほどかかる。

## Teardown

- RDS・Cognito user pool・media バケットはデータ層（`dystopia/monolith/aws`）にあり、この stack の destroy では消えない
- この stack はデータ層より先に destroy する。`dependency` の mock 出力は destroy で使えないため、データ層が先に消えるとこの stack を destroy できない
- データ層を消すときは、destroy の前に user pool の `deletion_protection` を `INACTIVE`、RDS の `deletion_protection` を `false` にして apply し、media バケットを空にする
- ECR リポジトリはイメージが残っていると削除できない。destroy の前に空にする
- Lambda は VPC 内のネットワークインターフェースを実行ロールの権限で片付ける。destroy では関数の直後にロールも消えるため、この stack の destroy 後にインターフェースが `available` のまま残ることがあり、platform の VPC を destroy するときに `internal` security group と subnet の削除が止まる。その場合は次のコマンドで削除する

```bash
aws ec2 describe-network-interfaces \
  --filters 'Name=description,Values=AWS Lambda VPC ENI-dystopia*' Name=status,Values=available \
  --query 'NetworkInterfaces[].NetworkInterfaceId' --output text \
  | xargs -n 1 aws ec2 delete-network-interface --network-interface-id
```
