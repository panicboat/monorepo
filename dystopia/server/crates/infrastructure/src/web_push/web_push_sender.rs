use std::sync::Arc;
use std::time::Duration;

use application::notifications::ports::{DeliveryOutcome, PushDelivery, PushSender, Urgency};
use async_trait::async_trait;
use bytes::Bytes;
use chrono::Utc;
use http_body_util::Full;
use hyper::header::{AUTHORIZATION, CONTENT_ENCODING, CONTENT_TYPE};
use hyper::{Request, StatusCode};
use hyper_rustls::{HttpsConnector, HttpsConnectorBuilder};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::{Connect, HttpConnector};
use hyper_util::rt::TokioExecutor;
use url::Url;

use super::vapid::{VapidKey, VapidKeyError};
use super::{encryption, payload};

const TTL_SECONDS: &str = "86400";
const TIMEOUT: Duration = Duration::from_secs(3);

struct Shared<C> {
    client: Client<C, Full<Bytes>>,
    vapid: VapidKey,
    subject: String,
}

pub struct WebPushSender<C = HttpsConnector<HttpConnector>> {
    shared: Arc<Shared<C>>,
}

impl WebPushSender {
    pub fn new(private_key_pem: &str, subject: String) -> Result<WebPushSender, VapidKeyError> {
        // The provider is named because sqlx also enables ring, so rustls cannot pick a default.
        let connector = HttpsConnectorBuilder::new()
            .with_provider_and_webpki_roots(rustls::crypto::aws_lc_rs::default_provider())
            .expect("aws-lc-rs supports the default TLS versions")
            .https_only()
            .enable_http1()
            .build();
        WebPushSender::with_connector(connector, private_key_pem, subject)
    }
}

impl<C> WebPushSender<C>
where
    C: Connect + Clone + Send + Sync + 'static,
{
    pub fn with_connector(
        connector: C,
        private_key_pem: &str,
        subject: String,
    ) -> Result<WebPushSender<C>, VapidKeyError> {
        let vapid = VapidKey::from_pem(private_key_pem)?;
        let client = Client::builder(TokioExecutor::new()).build(connector);
        Ok(WebPushSender {
            shared: Arc::new(Shared {
                client,
                vapid,
                subject,
            }),
        })
    }
}

fn urgency_value(urgency: Urgency) -> &'static str {
    match urgency {
        Urgency::Normal => "normal",
        Urgency::High => "high",
    }
}

fn audience(endpoint: &Url) -> Option<String> {
    endpoint
        .host_str()
        .map(|host| format!("{}://{host}", endpoint.scheme()))
}

fn outcome_of(status: StatusCode) -> Result<DeliveryOutcome, String> {
    match status {
        status if status.is_success() => Ok(DeliveryOutcome::Delivered),
        StatusCode::NOT_FOUND | StatusCode::GONE => Ok(DeliveryOutcome::Gone),
        status => Err(format!("the push service answered {}", status.as_u16())),
    }
}

// hyper's own message is only "client error (Connect)", so the causes tell DNS, TLS and refusals apart.
fn with_causes(error: &(dyn std::error::Error + 'static)) -> String {
    std::iter::successors(Some(error), |error| error.source())
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(": ")
}

impl<C> Shared<C>
where
    C: Connect + Clone + Send + Sync + 'static,
{
    async fn deliver(&self, delivery: PushDelivery, urgency: Urgency) -> DeliveryOutcome {
        let endpoint = Url::parse(&delivery.target.endpoint).ok();
        let host = endpoint
            .as_ref()
            .and_then(Url::host_str)
            .unwrap_or_default()
            .to_string();
        let result = match endpoint {
            Some(endpoint) => self.send(&endpoint, &delivery, urgency).await,
            None => Err("the endpoint is not a URL".to_string()),
        };
        result.unwrap_or_else(|reason| {
            eprintln!("[Notifications::WebPushSender] Failed to deliver to {host}: {reason}");
            // SILENT: An unreachable device must not fail the action that triggered the push.
            DeliveryOutcome::Failed
        })
    }

    async fn send(
        &self,
        endpoint: &Url,
        delivery: &PushDelivery,
        urgency: Urgency,
    ) -> Result<DeliveryOutcome, String> {
        let audience = audience(endpoint).ok_or("the endpoint has no host")?;
        let target = &delivery.target;
        let plaintext = payload::serialize(&delivery.message);
        let body = encryption::encrypt(plaintext.as_bytes(), &target.p256dh, &target.auth)
            .map_err(|error| error.to_string())?;
        let authorization = self
            .vapid
            .authorization(&audience, &self.subject, Utc::now())
            .ok_or("the VAPID token could not be signed")?;
        let request = Request::post(target.endpoint.as_str())
            .header(CONTENT_TYPE, "application/octet-stream")
            .header("TTL", TTL_SECONDS)
            .header("Urgency", urgency_value(urgency))
            .header(CONTENT_ENCODING, "aes128gcm")
            .header(AUTHORIZATION, authorization)
            .body(Full::new(Bytes::from(body)))
            .map_err(|_| "the request could not be built")?;
        let response = tokio::time::timeout(TIMEOUT, self.client.request(request))
            .await
            .map_err(|_| "the push service did not answer in time")?
            .map_err(|error| with_causes(&error))?;
        outcome_of(response.status())
    }
}

#[async_trait]
impl<C> PushSender for WebPushSender<C>
where
    C: Connect + Clone + Send + Sync + 'static,
{
    async fn deliver_all(
        &self,
        deliveries: Vec<PushDelivery>,
        urgency: Urgency,
    ) -> Vec<DeliveryOutcome> {
        let tasks: Vec<_> = deliveries
            .into_iter()
            .map(|delivery| {
                let shared = Arc::clone(&self.shared);
                tokio::spawn(async move { shared.deliver(delivery, urgency).await })
            })
            .collect();
        let mut outcomes = Vec::with_capacity(tasks.len());
        for task in tasks {
            // FALLBACK: a delivery whose task panicked counts as failed.
            outcomes.push(task.await.unwrap_or(DeliveryOutcome::Failed));
        }
        outcomes
    }

    fn public_key(&self) -> String {
        self.shared.vapid.public_key().to_string()
    }
}

#[cfg(test)]
mod tests;
