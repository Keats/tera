use std::time::Instant;

use tera::{Context, ErrorKind, RenderLimits, Tera};

const NESTED_LOOPS: &str = "{% for a in range(end=100) %}{% for b in range(end=100) %}{% for c in \
                            range(end=100) %}{% endfor %}{% endfor %}{% endfor %}";

// https://github.com/Keats/tera/issues/1058 — the reported doubling loop
// (`s = s ~ s`, 30 iterations) allocates ~17 GiB inside single `~`
// instructions, so an instruction budget alone cannot bound it before the
// allocation happens; that needs the separate string-size limit. This loop
// grows the string linearly over many iterations, so the budget trips first.
const STRING_GROWTH: &str = "{% set_global s = \"\" %}{% for i in \
                            range(end=100000) %}{% set_global s = s ~ \"x\" %}{% endfor %}";

#[test]
fn no_limits_by_default_renders_nested_loops() {
    let tera = Tera::default();
    let out = tera
        .render_str(NESTED_LOOPS, &Context::new(), false)
        .unwrap();
    assert_eq!(out, "");
}

#[test]
fn default_render_limits_are_unlimited() {
    let mut tera = Tera::default();
    tera.set_render_limits(RenderLimits::default());
    let out = tera
        .render_str(NESTED_LOOPS, &Context::new(), false)
        .unwrap();
    assert_eq!(out, "");
}

#[test]
fn exceeding_instruction_limit_returns_error() {
    let mut tera = Tera::default();
    tera.set_render_limits(RenderLimits {
        max_instructions: Some(1_000),
    });

    let err = tera
        .render_str(NESTED_LOOPS, &Context::new(), false)
        .unwrap_err();
    assert_eq!(
        err.kind(),
        &ErrorKind::InstructionLimitExceeded {
            max_instructions: 1_000
        }
    );
}

#[test]
fn within_instruction_limit_renders() {
    let mut tera = Tera::default();
    tera.set_render_limits(RenderLimits {
        max_instructions: Some(1_000_000),
    });

    let out = tera
        .render_str(
            "Hello {{ name }}!",
            &tera::context! { name => "world" },
            false,
        )
        .unwrap();
    assert_eq!(out, "Hello world!");
}

#[test]
fn zero_instruction_limit_rejects_any_render() {
    let mut tera = Tera::default();
    tera.set_render_limits(RenderLimits {
        max_instructions: Some(0),
    });

    let err = tera
        .render_str("Hello!", &Context::new(), false)
        .unwrap_err();
    assert_eq!(
        err.kind(),
        &ErrorKind::InstructionLimitExceeded {
            max_instructions: 0
        }
    );
}

#[test]
fn instruction_limit_bounds_string_growth_loop() {
    let mut tera = Tera::default();
    tera.set_render_limits(RenderLimits {
        max_instructions: Some(10_000),
    });

    let start = Instant::now();
    let err = tera
        .render_str(STRING_GROWTH, &Context::new(), false)
        .unwrap_err();
    assert!(
        start.elapsed() < std::time::Duration::from_secs(10),
        "doubling loop should be bounded by the instruction limit"
    );
    assert_eq!(
        err.kind(),
        &ErrorKind::InstructionLimitExceeded {
            max_instructions: 10_000
        }
    );
}

#[test]
fn instruction_limit_applies_across_includes() {
    let mut tera = Tera::default();
    tera.add_raw_template(
        "loop.html",
        "{% for i in range(end=100) %}{% for j in range(end=100) %}x{% endfor %}{% endfor %}",
    )
    .unwrap();
    tera.add_raw_template("main.html", "{% include \"loop.html\" %}")
        .unwrap();
    tera.set_render_limits(RenderLimits {
        max_instructions: Some(1_000),
    });

    let err = tera.render("main.html", &Context::new()).unwrap_err();
    assert_eq!(
        err.kind(),
        &ErrorKind::InstructionLimitExceeded {
            max_instructions: 1_000
        }
    );
}
