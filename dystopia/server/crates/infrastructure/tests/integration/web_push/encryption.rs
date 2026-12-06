use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use infrastructure::web_push::encryption::encrypt_with_fixed_sender_key_and_salt;

use super::support::{AUTH_SECRET, UA_PUBLIC};

// RFC 8291 Appendix A.
const PLAINTEXT: &str = "V2hlbiBJIGdyb3cgdXAsIEkgd2FudCB0byBiZSBhIHdhdGVybWVsb24";
const AS_PRIVATE: &str = "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw";
const SALT: &str = "DGv6ra1nlYgDCS1FRnbzlw";
const HEADER: &str = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8";
const CIPHERTEXT: &str =
    "8pfeW0KbunFT06SuDKoJH9Ql87S1QUrdirN6GcG7sFz1y1sqLgVi1VhjVkHsUoEsbI_0LpXMuGvnzQ";
// RFC 8291 Section 5, the header and the ciphertext together.
const BODY: &str = "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN";

fn decode(value: &str) -> Vec<u8> {
    URL_SAFE_NO_PAD.decode(value).unwrap()
}

#[test]
fn encrypts_the_rfc8291_appendix_a_example() {
    let salt: [u8; 16] = decode(SALT).try_into().unwrap();

    let body = encrypt_with_fixed_sender_key_and_salt(
        &decode(PLAINTEXT),
        UA_PUBLIC,
        AUTH_SECRET,
        &decode(AS_PRIVATE),
        salt,
    )
    .unwrap();

    let header = decode(HEADER);
    assert_eq!(header.len(), 86);
    assert_eq!(&body[..86], header.as_slice());
    assert_eq!(&body[86..], decode(CIPHERTEXT).as_slice());
    assert_eq!(body, decode(BODY));
}
