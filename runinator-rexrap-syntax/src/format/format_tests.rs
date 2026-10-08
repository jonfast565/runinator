//! stable call and catchup rendering.
use super::*;

#[test]
fn calls_share_empty_and_multiline_argument_rendering() {
    let formatter = Formatter {
        out: String::new(),
        indent: 1,
    };
    let mut action = ActionStmt {
        provider: "provider".into(),
        function: "run".into(),
        args: vec![],
        modifiers: Modifiers::default(),
    };
    let mut task = TaskCallStmt {
        name: "run".into(),
        args: vec![],
        modifiers: Modifiers::default(),
    };
    assert_eq!(formatter.action(&action), "provider.run()");
    assert_eq!(formatter.task_call(&task), "run()");
    let args = vec![(
        "value".into(),
        Expr::new(ExprKind::Int(1), crate::Span::default()),
    )];
    action.args = args.clone();
    task.args = args;
    assert_eq!(
        formatter.action(&action),
        "provider.run(\n        value: 1\n    )"
    );
    assert_eq!(formatter.task_call(&task), "run(\n        value: 1\n    )");
    assert_eq!(formatter.indent, 1);
}

#[test]
fn cron_and_schedule_share_catchup_suffixes() {
    for (option, suffix) in [
        ("", ""),
        (" catchup skip grace 60s", " catchup skip grace 1m"),
        (" catchup fire_all max 4", " catchup fire_all max 4"),
    ] {
        for schedule in ["cron \"* * * * *\"", "schedule {}"] {
            let src = format!("workflow \"test\" {{ trigger {schedule}{option} do {{}} }}");
            let document = crate::parse_document(&src).unwrap();
            let rendered = format_document(&document);
            assert!(
                rendered.contains(&format!("trigger {schedule}{suffix}\n")),
                "{rendered}"
            );
            assert_eq!(
                format_document(&crate::parse_document(&rendered).unwrap()),
                rendered
            );
        }
    }
}
