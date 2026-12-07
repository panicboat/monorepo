use domain::messaging::values::MessageContent;

#[test]
fn content_of_only_whitespace_is_empty() {
    for blank in [
        "",
        " ",
        "\u{3000}\n\t",
        "\u{00a0}",
        "\u{2003}\r\n",
        "\u{0085}\u{2028}\u{2029}",
    ] {
        assert_eq!(MessageContent::parse(blank), None, "{blank:?}");
    }
}

#[test]
fn content_keeps_the_text_as_it_was_sent() {
    for text in [" a ", "\u{3000}こんにちは\n", "a\n\nb", "あ\u{3000}い"] {
        let content = MessageContent::parse(text).unwrap();

        assert_eq!(content.as_str(), text);
    }
}
