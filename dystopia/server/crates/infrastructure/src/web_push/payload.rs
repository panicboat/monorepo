use domain::notifications::policies::PushMessage;
use serde::Serialize;

// Field order is the key order, kept as Ruby's JSON.generate writes the push message.
#[derive(Serialize)]
struct Payload<'a> {
    title: &'a str,
    body: &'a str,
    url: &'a str,
}

pub fn serialize(message: &PushMessage) -> String {
    serde_json::to_string(&Payload {
        title: &message.title,
        body: &message.body,
        url: &message.url,
    })
    .expect("string fields always serialize")
}

#[cfg(test)]
mod tests;
