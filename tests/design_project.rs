use hard_eng::project::Project;

fn file(screens: &str) -> String {
    format!(r#"{{"schema_version":1,"deploy_units":[],"screens":{screens}}}"#)
}

#[test]
fn a_project_file_names_the_screen_folders_of_pages_and_of_the_library() {
    for good in [
        r#"{"pages":["apps/web/app"],"library":["packages/ui/src"]}"#,
        r#"{"library":["src/components/ui/"]}"#,
        r#"{}"#,
    ] {
        let read = Project::from_json(&file(good));
        assert!(read.is_ok(), "{good}: {read:?}");
    }
    for bad in [
        r#"{"pages":["../app"]}"#,
        r#"{"library":["."]}"#,
        r#"{"library":["/abs"]}"#,
        r#"{"library":[""]}"#,
        r#"{"library":["a//b"]}"#,
        r#"{"library":["ui","ui/"]}"#,
        r#"{"parts":["ui"]}"#,
        r#"["ui"]"#,
    ] {
        let read = Project::from_json(&file(bad)).map_err(|why| why.to_string());
        assert!(
            read.as_ref().is_err_and(|why| why.contains("screens")),
            "{bad}: {read:?}"
        );
    }
}
