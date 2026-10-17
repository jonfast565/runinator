//! import alias validation and error precedence.
use super::*;
use runinator_models::artifacts::RevisionSelector;

fn workflow() -> Workflow {
    runinator_rexrap_syntax::parser::parse_document(
        r#"namespace acme { workflow "Sample" { key sample do { return } } }"#,
    )
    .unwrap()
    .workflows
    .remove(0)
}

fn import(kind: Option<ImportKind>, alias: Option<&str>, span: Span) -> Import {
    Import {
        kind,
        path: if kind.is_none() {
            "std.strings"
        } else {
            "acme.shared"
        }
        .into(),
        revision: Some(RevisionSelector::Pinned(7)),
        alias: alias.map(str::to_string),
        span,
        comments: Default::default(),
    }
}

fn scope_error(workflow: &Workflow, modules: &ModuleRegistry) -> (Span, String) {
    let Err(RexRapError::Semantic { span, message }) =
        build_scope(workflow, HashSet::new(), modules, &[])
    else {
        panic!("expected a semantic import error");
    };
    (span, message)
}

#[test]
fn aliases_are_unique_across_all_import_kinds() {
    let kinds = [
        None,
        Some(ImportKind::Workflow),
        Some(ImportKind::Packages),
        Some(ImportKind::Settings),
        Some(ImportKind::Module),
    ];
    let modules = HashMap::from([("acme.shared".into(), HashMap::new())]);
    let span = Span::new(20, 40);
    for first in kinds {
        for second in kinds {
            let mut workflow = workflow();
            workflow.imports = vec![
                import(first, Some("shared"), Span::default()),
                import(second, Some("shared"), span),
            ];
            assert_eq!(
                scope_error(&workflow, &modules),
                (span, "duplicate import alias 'shared'".into()),
            );
        }
    }
}

#[test]
fn typed_imports_require_aliases_before_resolving_their_targets() {
    let span = Span::new(10, 20);
    for kind in [
        ImportKind::Workflow,
        ImportKind::Packages,
        ImportKind::Settings,
        ImportKind::Module,
    ] {
        let mut workflow = workflow();
        workflow.imports = vec![import(Some(kind), None, span)];
        assert_eq!(
            scope_error(&workflow, &ModuleRegistry::new()),
            (
                span,
                format!("{} import 'acme.shared' requires an alias", kind.keyword())
            ),
        );
        workflow.imports[0].alias = Some("params".into());
        assert_eq!(
            scope_error(&workflow, &ModuleRegistry::new()),
            (span, "import alias 'params' is reserved".into()),
        );
    }
}

#[test]
fn std_path_validation_precedes_alias_validation() {
    let mut workflow = workflow();
    let span = Span::new(10, 20);
    let mut invalid = import(None, Some("params"), span);
    for (path, message) in [
        (
            "acme.shared",
            "durable import 'acme.shared' must declare one of: workflow, packages, settings, module",
        ),
        (
            "std",
            "cannot alias the whole std root; import a specific module (e.g. std.strings)",
        ),
        (
            "std.strings.extra",
            "import a specific std module (e.g. std.strings), not 'std.strings.extra'",
        ),
        ("std.missing", "unknown std module 'std.missing'"),
        ("std.strings", "import alias 'params' is reserved"),
    ] {
        invalid.path = path.into();
        workflow.imports = vec![invalid.clone()];
        assert_eq!(
            scope_error(&workflow, &ModuleRegistry::new()),
            (span, message.into())
        );
    }
}

#[test]
fn valid_imports_populate_their_owned_tables() {
    let mut workflow = workflow();
    workflow.imports = vec![
        import(Some(ImportKind::Workflow), Some("child"), Span::default()),
        import(Some(ImportKind::Packages), Some("package"), Span::default()),
        import(
            Some(ImportKind::Settings),
            Some("settings"),
            Span::default(),
        ),
        import(Some(ImportKind::Module), Some("source"), Span::default()),
        import(None, Some("strings"), Span::default()),
        import(None, None, Span::default()),
    ];
    let exports = HashMap::from([("helper".into(), "embedded_helper".into())]);
    let modules = HashMap::from([("acme.shared".into(), exports.clone())]);
    let scope = build_scope(&workflow, HashSet::new(), &modules, &[]).unwrap();
    assert_eq!(scope.workflow_aliases["child"].path, "acme.shared");
    assert_eq!(
        scope.workflow_aliases["child"].revision,
        Some(RevisionSelector::Pinned(7))
    );
    assert_eq!(scope.package_aliases["package"], "acme.shared@7");
    assert_eq!(scope.settings_aliases["settings"], "acme.shared");
    assert_eq!(scope.module_aliases["source"], exports);
    assert_eq!(scope.aliases["strings"], "std.strings");
    assert_eq!(
        scope.bare_intrinsics,
        intrinsics_in_module("strings").into_iter().collect()
    );
}

#[test]
fn subflow_guard_preserves_mutation_on_failure_and_success() {
    let mut stmt = workflow().body.remove(0);
    let span = Span::new(10, 20);
    stmt.span = span;
    stmt.kind = StmtKind::Subflow(SubflowStmt {
        workflow_name: "child".into(),
        revision: Some(RevisionSelector::Pinned(1)),
        imported: true,
        detached: false,
        reuse: false,
        // this invalid namespace value must be resolved only after proving the import.
        run_name: Some(Expr::new(
            ExprKind::Path(vec![PathSeg::Key("std".into())]),
            span,
        )),
        params: Vec::new(),
    });
    let mut scope = Scope::empty();
    let Err(RexRapError::Semantic {
        span: error_span,
        message,
    }) = resolve_stmt(&mut stmt, &scope)
    else {
        panic!("expected an unresolved workflow import");
    };
    assert_eq!(error_span, span);
    assert_eq!(
        message,
        "workflow 'child' must be referenced through a typed `import workflow ... as ...` alias"
    );
    let StmtKind::Subflow(subflow) = &stmt.kind else {
        panic!("expected subflow")
    };
    assert!(!subflow.imported);
    assert_eq!(subflow.workflow_name, "child");
    assert_eq!(subflow.revision, Some(RevisionSelector::Pinned(1)));

    scope.workflow_aliases.insert(
        "child".into(),
        WorkflowImport {
            path: "acme.child".into(),
            revision: Some(RevisionSelector::Pinned(7)),
        },
    );
    let Err(RexRapError::Semantic {
        span: error_span,
        message,
    }) = resolve_stmt(&mut stmt, &scope)
    else {
        panic!("expected the invalid run name after resolving the import");
    };
    assert_eq!(error_span, span);
    assert_eq!(
        message,
        "'std' is a namespace and cannot be used as a value"
    );
    let StmtKind::Subflow(subflow) = &stmt.kind else {
        panic!("expected subflow")
    };
    assert!(subflow.imported);
    assert_eq!(subflow.workflow_name, "acme.child");
    assert_eq!(subflow.revision, Some(RevisionSelector::Pinned(7)));
}
