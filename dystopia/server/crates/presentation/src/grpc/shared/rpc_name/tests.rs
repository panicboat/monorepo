use super::*;

fn name(service: &str, method: &str) -> RpcName {
    RpcName {
        service: service.to_string(),
        method: method.to_string(),
    }
}

#[test]
fn names_the_rpc_like_the_ruby_access_log() {
    assert_eq!(
        RpcName::from_path("/media.v1.MediaService/GetUploadUrl"),
        name("media.v1.media_service", "get_upload_url")
    );
    assert_eq!(
        RpcName::from_path("/a.v1.HTTPService/GetURLOfV2Item"),
        name("a.v1.http_service", "get_url_of_v2_item")
    );
}

#[test]
fn keeps_a_path_without_a_service_as_the_method() {
    assert_eq!(RpcName::from_path("/health"), name("", "health"));
    assert_eq!(RpcName::from_path(""), name("", ""));
}
