# Replacing this key invalidates every browser's push subscription, so each device has to turn notifications on again.
resource "tls_private_key" "vapid" {
  algorithm   = "ECDSA"
  ecdsa_curve = "P256"
}

locals {
  app_function_name  = "dystopia"
  task_function_name = "dystopia-task"

  # Avoid 9001 because the Lambda Runtime API listens on 127.0.0.1:9001.
  grpc_port = 50051

  # Avoid 50051 and 9001 because the monolith gRPC server and the Lambda Runtime API already listen on them.
  server_port = 50052

  database_url = "postgres://${var.database_username}:${var.database_password}@${var.database_host}:${var.database_port}/${var.database_name}"

  # Stripe is unreachable without IPv4 egress, but the monolith refuses to boot unless these settings are present.
  shared_environment = {
    DATABASE_URL              = local.database_url
    COGNITO_REGION            = var.aws_region
    COGNITO_USER_POOL_ID      = var.user_pool_id
    COGNITO_CLIENT_ID         = var.user_pool_client_id
    MEDIA_BUCKET_NAME         = var.media_bucket_name
    MEDIA_BUCKET_REGION       = var.aws_region
    STRIPE_API_KEY            = "disabled"
    STRIPE_WEBHOOK_SECRET     = "disabled"
    STRIPE_PRICE_ID_GUEST     = "disabled"
    STRIPE_PRICE_ID_CAST      = "disabled"
    BILLING_SUCCESS_URL       = "disabled"
    BILLING_CANCEL_URL        = "disabled"
    BILLING_PORTAL_RETURN_URL = "disabled"
    VAPID_PRIVATE_KEY         = tls_private_key.vapid.private_key_pem
    VAPID_SUBJECT             = "https://${var.domain_name}"
  }
}

resource "aws_ecr_repository" "app" {
  name                 = "dystopia"
  image_tag_mutability = "MUTABLE"
}

resource "aws_ecr_lifecycle_policy" "app" {
  repository = aws_ecr_repository.app.name

  policy = jsonencode({
    rules = [{
      rulePriority = 1
      description  = "Keep the 10 most recent images"
      selection = {
        tagStatus   = "any"
        countType   = "imageCountMoreThan"
        countNumber = 10
      }
      action = {
        type = "expire"
      }
    }]
  })
}

resource "aws_iam_role" "lambda" {
  name = "dystopia-lambda"

  assume_role_policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Principal = { Service = "lambda.amazonaws.com" }
      Action    = "sts:AssumeRole"
    }]
  })
}

resource "aws_iam_role_policy_attachment" "lambda_vpc_access" {
  role       = aws_iam_role.lambda.name
  policy_arn = "arn:aws:iam::aws:policy/service-role/AWSLambdaVPCAccessExecutionRole"
}

resource "aws_iam_role_policy" "lambda_app" {
  name = "dystopia-lambda-app"
  role = aws_iam_role.lambda.id

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [
      {
        Effect   = "Allow"
        Action   = ["cognito-idp:AdminDeleteUser", "cognito-idp:ListUsers"]
        Resource = var.user_pool_arn
      },
      {
        Effect   = "Allow"
        Action   = ["s3:PutObject", "s3:GetObject", "s3:DeleteObject", "s3:PutObjectTagging", "s3:GetObjectTagging"]
        Resource = "${var.media_bucket_arn}/*"
      },
      {
        Effect    = "Allow"
        Action    = ["s3:ListBucket"]
        Resource  = var.media_bucket_arn
        Condition = { StringLike = { "s3:prefix" = ["media/*"] } }
      }
    ]
  })
}

resource "aws_cloudwatch_log_group" "app" {
  name              = "/aws/lambda/${local.app_function_name}"
  retention_in_days = 30
}

resource "aws_cloudwatch_log_group" "task" {
  name              = "/aws/lambda/${local.task_function_name}"
  retention_in_days = 30
}

resource "aws_lambda_function" "app" {
  function_name = local.app_function_name
  role          = aws_iam_role.lambda.arn
  package_type  = "Image"
  image_uri     = "${aws_ecr_repository.app.repository_url}:latest"
  architectures = ["arm64"]
  memory_size   = 1024
  timeout       = 30

  vpc_config {
    subnet_ids                  = data.aws_subnets.private.ids
    security_group_ids          = [data.aws_security_group.internal.id]
    ipv6_allowed_for_dual_stack = true
  }

  environment {
    variables = merge(local.shared_environment, {
      GRPC_BIND_ADDRESS                = "0.0.0.0:${local.grpc_port}"
      MONOLITH_URL                     = "http://127.0.0.1:${local.grpc_port}"
      SERVER_BIND_ADDRESS              = "127.0.0.1:${local.server_port}"
      SERVER_URL                       = "http://127.0.0.1:${local.server_port}"
      SERVER_SERVICES                  = "media,review,notifications,messaging,footprints"
      MEDIA_STORAGE                    = "s3"
      COGNITO_ADAPTER                  = "aws"
      OTEL_SDK_DISABLED                = "true"
      AWS_LWA_PORT                     = "3000"
      AWS_LWA_READINESS_CHECK_PORT     = tostring(local.grpc_port)
      AWS_LWA_READINESS_CHECK_PROTOCOL = "tcp"
    })
  }

  # The deploy workflow owns the running image so that migrations can run before the application is updated.
  lifecycle {
    ignore_changes = [image_uri]
  }

  depends_on = [
    aws_cloudwatch_log_group.app,
    aws_iam_role_policy_attachment.lambda_vpc_access,
  ]
}

resource "aws_lambda_function" "task" {
  function_name = local.task_function_name
  role          = aws_iam_role.lambda.arn
  package_type  = "Image"
  image_uri     = "${aws_ecr_repository.app.repository_url}:latest"
  architectures = ["arm64"]
  memory_size   = 1024
  timeout       = 900

  image_config {
    entry_point       = ["node", "/app/lambda/task.mjs"]
    working_directory = "/app/monolith"
  }

  vpc_config {
    subnet_ids                  = data.aws_subnets.private.ids
    security_group_ids          = [data.aws_security_group.internal.id]
    ipv6_allowed_for_dual_stack = true
  }

  environment {
    variables = merge(local.shared_environment, {
      AWS_LWA_PORT                 = "8080"
      AWS_LWA_READINESS_CHECK_PATH = "/"
      AWS_LWA_ERROR_STATUS_CODES   = "500-599"
    })
  }

  lifecycle {
    ignore_changes = [image_uri]
  }

  depends_on = [
    aws_cloudwatch_log_group.task,
    aws_iam_role_policy_attachment.lambda_vpc_access,
  ]
}

# Scheduler invokes the task function asynchronously, where Lambda retries a failure twice by default; the deploy-time migrate is a synchronous invoke and ignores this.
resource "aws_lambda_function_event_invoke_config" "task" {
  function_name          = aws_lambda_function.task.function_name
  maximum_retry_attempts = 0
}

resource "aws_lambda_function_url" "app" {
  function_name      = aws_lambda_function.app.function_name
  authorization_type = "NONE"
  invoke_mode        = "BUFFERED"
}

resource "aws_lambda_permission" "app_function_url" {
  statement_id           = "AllowPublicFunctionUrl"
  action                 = "lambda:InvokeFunctionUrl"
  function_name          = aws_lambda_function.app.function_name
  principal              = "*"
  function_url_auth_type = "NONE"
}

# Function URLs also require lambda:InvokeFunction, scoped here to invocations that arrive through the URL.
resource "aws_lambda_permission" "app_function_url_invoke" {
  statement_id             = "AllowPublicFunctionUrlInvoke"
  action                   = "lambda:InvokeFunction"
  function_name            = aws_lambda_function.app.function_name
  principal                = "*"
  invoked_via_function_url = true
}

data "aws_caller_identity" "current" {}

resource "aws_iam_role" "scheduler" {
  name = "dystopia-scheduler"

  assume_role_policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect    = "Allow"
      Principal = { Service = "scheduler.amazonaws.com" }
      Action    = "sts:AssumeRole"
      Condition = { StringEquals = { "aws:SourceAccount" = data.aws_caller_identity.current.account_id } }
    }]
  })
}

resource "aws_iam_role_policy" "scheduler_invoke_task" {
  name = "dystopia-scheduler-invoke-task"
  role = aws_iam_role.scheduler.id

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = [{
      Effect   = "Allow"
      Action   = ["lambda:InvokeFunction"]
      Resource = aws_lambda_function.task.arn
    }]
  })
}

resource "aws_scheduler_schedule" "purge_deactivated" {
  name                         = "dystopia-purge-deactivated"
  schedule_expression          = "cron(0 4 * * ? *)"
  schedule_expression_timezone = "Asia/Tokyo"

  flexible_time_window {
    mode = "OFF"
  }

  target {
    arn      = aws_lambda_function.task.arn
    role_arn = aws_iam_role.scheduler.arn
    input    = jsonencode({ task = "purge_deactivated" })

    # The purge is idempotent and the next daily run redoes it, while the default policy retries for 24 hours.
    retry_policy {
      maximum_retry_attempts = 0
    }
  }
}
