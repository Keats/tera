use std::collections::{BTreeMap, HashMap, HashSet};

use tera::{ComponentArgType, Tera, Value};

#[test]
fn test_get_component_definition() {
    let mut tera = Tera::default();
    tera.add_raw_template(
        "components.html",
        r#"{% component Button(label: String, size: Integer = 1, variant = "primary", message, ...restant) {"doc": "An alert box", "deprecated": true} %} %}<button>{{ label }}</button>{% endcomponent Button %}"#,
    )
        .unwrap();

    let info = tera.get_component_definition("Button").unwrap();
    assert_eq!(info.name(), "Button");
    assert_eq!(info.args().len(), 4);
    assert_eq!(info.rest_param(), Some("restant"));

    let args: HashMap<_, _> = info.args().iter().map(|x| (x.name(), x)).collect();

    let label = args.get("label").unwrap();
    assert_eq!(label.name(), "label");
    assert!(label.is_required());
    assert_eq!(label.arg_type().unwrap(), ComponentArgType::String);
    assert!(label.default().is_none());

    let size = args.get("size").unwrap();
    assert!(!size.is_required());
    assert_eq!(size.arg_type().unwrap(), ComponentArgType::Integer);
    assert_eq!(size.default().unwrap(), &Value::from(1));

    let variant = args.get("variant").unwrap();
    assert!(!variant.is_required());
    // Type is inferred from the default value
    assert_eq!(variant.arg_type().unwrap(), ComponentArgType::String);
    assert_eq!(variant.default().unwrap(), &Value::from("primary"));

    let meta = info.metadata();
    assert_eq!(meta.get("doc").unwrap(), &Value::from("An alert box"));
    assert_eq!(meta.get("deprecated").unwrap(), &Value::from(true));

    assert!(tera.get_component_definition("DoesNotExist").is_none());
}

#[test]
fn negative_component_defaults_preserve_value_and_type() {
    let mut tera = Tera::default();
    tera.add_raw_template(
        "components.html",
        r#"{% component Metrics(integer=-1, float=-1.5, positive_array=[1], negative_array=[-1], negative_map={"foo": -1}) %}{% endcomponent Metrics %}"#,
    )
    .unwrap();

    let info = tera.get_component_definition("Metrics").unwrap();
    let args: HashMap<_, _> = info.args().iter().map(|arg| (arg.name(), arg)).collect();

    let integer = args.get("integer").unwrap();
    assert_eq!(integer.arg_type(), Some(ComponentArgType::Integer));
    assert_eq!(integer.default(), Some(&Value::from(-1)));

    let float = args.get("float").unwrap();
    assert_eq!(float.arg_type(), Some(ComponentArgType::Float));
    assert_eq!(float.default(), Some(&Value::from(-1.5)));

    let positive_array = args.get("positive_array").unwrap();
    assert_eq!(positive_array.arg_type(), Some(ComponentArgType::Array));
    assert_eq!(positive_array.default(), Some(&Value::from(vec![1])));

    let negative_array = args.get("negative_array").unwrap();
    assert_eq!(negative_array.arg_type(), Some(ComponentArgType::Array));
    assert_eq!(negative_array.default(), Some(&Value::from(vec![-1])));

    let negative_map = args.get("negative_map").unwrap();
    assert_eq!(negative_map.arg_type(), Some(ComponentArgType::Map));
    assert_eq!(
        negative_map.default(),
        Some(&Value::from(BTreeMap::from([("foo", -1)])))
    );
}

#[test]
fn test_get_template_variables() {
    let mut tera = Tera::new();
    tera.add_raw_templates(vec![
        (
            "page.html",
            r#"{{ name }} {{ user.name }}
{% set x = 1 %}{{ x }}
{% set a = some_value %}
{{ y }}{% set y = 2 %}
{% if cond %}{% set maybe = 1 %}{% endif %}{{ maybe }}
{% if cond2 %}{% set z = 1 %}{% else %}{% set z = 2 %}{% endif %}{{ z }}
{{ item }}{% for item in items %}{% set_global g = 1 %}{{ item }} {{ loop.index }}{% endfor %}
{{ g }}"#,
        ),
        (
            "parent.html",
            r#"{% set nav = "main" %}{{ title }} {{ nav }}{% block content %}{% endblock %}"#,
        ),
        (
            "child.html",
            r#"{% extends "parent.html" %}{% block content %}{{ body }}{% include "inc.html" %}{% endblock %}"#,
        ),
        (
            "inc.html",
            r#"{{ inc_var }}{% include "inc_nested.html" %}"#,
        ),
        ("inc_nested.html", r#"{{ inc_nested_var }}"#),
        (
            "inc_parent.html",
            r#"{{ inc_parent_var }}{% block b %}{% endblock %}"#,
        ),
        (
            "inc_child.html",
            r#"{% extends "inc_parent.html" %}{% block b %}{{ inc_child_var }}{% endblock %}"#,
        ),
        ("uses_inc_child.html", r#"{% include "inc_child.html" %}"#),
    ])
        .unwrap();

    let expected_cases: Vec<(&str, HashSet<&str>)> = vec![
        (
            "page.html",
            HashSet::from([
                "name",
                "user",
                "some_value",
                "y",
                "cond",
                "cond2",
                "item",
                "items",
            ]),
        ),
        (
            "child.html",
            HashSet::from(["title", "body", "inc_var", "inc_nested_var"]),
        ),
        (
            "uses_inc_child.html",
            HashSet::from(["inc_parent_var", "inc_child_var"]),
        ),
    ];

    for (template_name, expected) in expected_cases {
        assert_eq!(
            tera.get_template_variables(template_name).unwrap(),
            expected,
            "unexpected variables for template `{template_name}`",
        );
    }
}

#[test]
fn test_get_referenced_templates() {
    let mut tera = Tera::new();
    tera.set_fallback_prefixes(["themes/cool/"]).unwrap();
    tera.add_raw_templates(vec![
        ("grandparent.html", r#"{% block content %}{% endblock %}{% include "footer.html" %}"#),
        (
            "parent.html",
            r#"{% extends "grandparent.html" %}{% block content %}{% include "nav.html" %}{% endblock %}"#,
        ),
        (
            "child.html",
            r#"{% extends "parent.html" %}{% block content %}{% include "widget.html" %}{% endblock %}"#,
        ),
        ("widget.html", r#"{% include "widget_part.html" %}"#),
        ("widget_part.html", ""),
        ("footer.html", ""),
        // only found through the fallback prefix
        ("themes/cool/nav.html", ""),
        ("box.html", r#"{% extends "box_base.html" %}{% block b %}{% endblock %}"#),
        ("box_base.html", r#"{% block b %}{% endblock %}"#),
        ("uses_box.html", r#"{% include "box.html" %}{% include "box.html" %}"#),
        (
            "components.html",
            r#"{% component Button(label) %}{% include "icon.html" %}{{<Badge/>}}{% endcomponent Button %}"#,
        ),
        ("badges.html", r#"{% component Badge() %}!{% endcomponent Badge %}"#),
        ("icon.html", ""),
        ("uses_button.html", r#"{{<Button label="Ok"/>}}"#),
        (
            "own_component.html",
            r#"{% component Local() %}{% endcomponent Local %}{{<Local/>}}"#,
        ),
    ])
    .unwrap();

    let expected_cases: Vec<(&str, HashSet<&str>)> = vec![
        (
            "child.html",
            HashSet::from([
                "parent.html",
                "grandparent.html",
                "footer.html",
                "themes/cool/nav.html",
                "widget.html",
                "widget_part.html",
            ]),
        ),
        ("widget.html", HashSet::from(["widget_part.html"])),
        (
            "uses_box.html",
            HashSet::from(["box.html", "box_base.html"]),
        ),
        ("footer.html", HashSet::new()),
        (
            "uses_button.html",
            HashSet::from(["components.html", "icon.html", "badges.html"]),
        ),
        ("own_component.html", HashSet::new()),
    ];

    for (template_name, expected) in expected_cases {
        assert_eq!(
            tera.get_referenced_templates(template_name).unwrap(),
            expected,
            "unexpected referenced templates for template `{template_name}`",
        );
    }

    assert!(tera.get_referenced_templates("missing.html").is_err());
}
