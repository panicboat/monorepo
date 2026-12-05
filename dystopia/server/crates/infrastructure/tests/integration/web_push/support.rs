// openssl ecparam -name prime256v1 -genkey -noout, the form OpenTofu's tls_private_key writes.
pub const EC_PRIVATE_KEY_PEM: &str = "-----BEGIN EC PRIVATE KEY-----
MHcCAQEEIB6579xfYvFinELAftPcLeKVrycHfixjqpAEOHLYFywkoAoGCCqGSM49
AwEHoUQDQgAEGqTCnw8kzvg5BnAupT07jKLmDI2vsME3LXNe21YsDrBOB4dDmpHl
J0pq8UMO9OVW54Fq5QsHyMsYo3bbzflpsw==
-----END EC PRIVATE KEY-----
";

// The same key as EC_PRIVATE_KEY_PEM in PKCS#8.
pub const PKCS8_PRIVATE_KEY_PEM: &str = "-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgHrnv3F9i8WKcQsB+
09wt4pWvJwd+LGOqkAQ4ctgXLCShRANCAAQapMKfDyTO+DkGcC6lPTuMouYMja+w
wTctc17bViwOsE4Hh0OakeUnSmrxQw705VbngWrlCwfIyxijdtvN+Wmz
-----END PRIVATE KEY-----
";

// openssl ec -pubout -outform DER on EC_PRIVATE_KEY_PEM, last 65 bytes in base64url.
pub const PUBLIC_KEY: &str =
    "BBqkwp8PJM74OQZwLqU9O4yi5gyNr7DBNy1zXttWLA6wTgeHQ5qR5SdKavFDDvTlVueBauULB8jLGKN22835abM";

pub const P384_PRIVATE_KEY_PEM: &str = "-----BEGIN EC PRIVATE KEY-----
MIGkAgEBBDAVrzXxxqbP1A1WDtygvokRuniFCSmXsiOPg2l4eC5Uylq+9kRkDIHT
5bNe8v1QOv6gBwYFK4EEACKhZANiAAQfZMsv6k/QLnU0MDmqSk8ed7DKxnjuEEPO
K0G+0T9n9YK4CdgGF3FgJyz3hLVvFxWQDI84+Xk6ZOL5V8LGtPRxTJ0QUPcWClRc
dTceVPO1UywG3um0LfIpQQ6PUWw2j04=
-----END EC PRIVATE KEY-----
";

// RFC 8291 Section 5 receiver keys.
pub const UA_PUBLIC: &str =
    "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
pub const AUTH_SECRET: &str = "BTBZMqHH6r4Tts7J_aSIgg";
