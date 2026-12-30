use tera::{Context, Tera};

fn render(body: &str) -> Result<String, tera::Error> {
    let mut tera = Tera::default();
    let template = format!("{{% for x in [1, 2] %}}{body}{{% endfor %}}");
    tera.add_raw_template("t.txt", &template)?;
    tera.render("t.txt", &Context::new())
}

#[test]
fn loop_fields_only_exist_on_loop_itself() {
    assert_eq!(render("{{ loop.index }}").unwrap(), "12");
    assert!(render("{{ loop.index.last }}").is_err());
    assert!(render("{{ loop[0].index }}").is_err());
}
