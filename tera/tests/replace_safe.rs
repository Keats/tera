use tera::{Context, Tera};

#[test]
fn replace_with_a_safe_string_matches_the_unescaped_value() {
    let mut tera = Tera::default();
    tera.add_raw_template(
        "t.html",
        r#"{{ value | replace(from="&", to="<br>" | safe) }}|{{ value | replace(from="lt", to="x" | safe) }}"#,
    )
    .unwrap();
    let mut context = Context::new();
    context.insert("value", "a & <b>");

    assert_eq!(
        tera.render("t.html", &context).unwrap(),
        "a <br> &lt;b&gt;|a &amp; &lt;b&gt;"
    );
}
