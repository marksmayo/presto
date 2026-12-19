//! Where the README's benchmark tables go when its markers are not as the last run left them.

use presto_bench::report::{update_readme, update_readme_section};

#[test]
fn markers_in_the_wrong_order_are_not_a_section_the_tables_go_where_there_are_none() {
    let backwards = "# x\n<!-- benchmark:end -->\nold\n<!-- benchmark:start -->\n";
    let out = update_readme(backwards, "t\n");
    assert!(out.starts_with(backwards.trim_end()), "{out}");
    assert!(out.ends_with("<!-- benchmark:start -->\nt\n<!-- benchmark:end -->\n"), "{out}");
    let with_license = format!("{backwards}\n## License\nMIT\n");
    let out = update_readme(&with_license, "t\n");
    assert!(out.contains("<!-- benchmark:start -->\nt\n<!-- benchmark:end -->\n\n## License\nMIT"), "{out}");
}

#[test]
fn a_section_with_no_markers_goes_before_the_license_or_at_the_end() {
    let out = update_readme_section("# x\n\n## License\nMIT\n", "web", "w\n");
    assert_eq!(out, "# x\n\n<!-- benchmark-web:start -->\nw\n<!-- benchmark-web:end -->\n\n## License\nMIT\n");
    assert_eq!(update_readme_section("# x\n", "web", "w\n"), "# x\n\n<!-- benchmark-web:start -->\nw\n<!-- benchmark-web:end -->\n");
}

#[test]
fn a_sections_markers_in_the_wrong_order_are_not_replaced_between() {
    let backwards = "# x\n<!-- benchmark-web:end -->\nold\n<!-- benchmark-web:start -->\n";
    let out = update_readme_section(backwards, "web", "w\n");
    assert_eq!(out, "# x\n<!-- benchmark-web:end -->\n\n<!-- benchmark-web:start -->\nw\n<!-- benchmark-web:end -->\n\nold\n<!-- benchmark-web:start -->\n");
}
