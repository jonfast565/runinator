use super::*;

pub(super) enum Anchor<'a> {
    Leaf {
        start: usize,
        set: &'a mut CommentSet,
    },
    /// a `params { ... }` field group; `start` is the first field's start. its own line has no comment
    /// slot, so it only recurses into its fields.
    Params {
        start: usize,
        fields: &'a mut Vec<TypeField>,
    },
    /// a header `type <Name>` declaration, recursing into its struct fields when it declares one.
    TypeDecl(&'a mut TypeDecl),
    Stmt(&'a mut Stmt),
    Workflow(&'a mut Workflow),
}

impl Anchor<'_> {
    pub(super) fn start(&self) -> usize {
        match self {
            Anchor::Leaf { start, .. } => *start,
            Anchor::Params { start, .. } => *start,
            Anchor::TypeDecl(decl) => decl.span.start,
            Anchor::Stmt(stmt) => stmt.span.start,
            Anchor::Workflow(workflow) => workflow.span.start,
        }
    }

    pub(super) fn process(&mut self, cursor: &mut Cursor, bound: usize, src: &str) {
        match self {
            Anchor::Leaf { start, set } => {
                take_leading(&mut set.leading, cursor, *start);
                take_trailing(&mut set.trailing, cursor, bound);
            }
            Anchor::Params { fields, .. } => attach_struct_fields(fields, cursor, src),
            Anchor::TypeDecl(decl) => {
                take_leading(&mut decl.comments.leading, cursor, decl.span.start);
                if let TypeExpr::Struct { fields, .. } = &mut decl.ty {
                    attach_struct_fields(fields, cursor, src);
                }
                take_trailing(&mut decl.comments.trailing, cursor, bound);
            }
            Anchor::Stmt(stmt) => {
                take_leading(&mut stmt.comments.leading, cursor, stmt.span.start);
                attach_stmt_interior(stmt, cursor, bound, src);
                take_trailing(&mut stmt.comments.trailing, cursor, bound);
            }
            Anchor::Workflow(workflow) => {
                take_leading(&mut workflow.leading_comments, cursor, workflow.span.start);
                attach_workflow(workflow, cursor, src);
            }
        }
    }
}
