use clippy_utils::diagnostics::span_lint_and_then;
use clippy_utils::res::MaybeDef as _;
use clippy_utils::sugg::Sugg;
use clippy_utils::sym;
use rustc_attr_ir::lang_items::LangItem;
use rustc_hir::{Expr, ExprKind, GenericArgs, QPath};
use rustc_lint::{Applicability, LateContext, LateLintPass, declare_lint_pass};

declare_clippy_lint! {
    /// ### What it does
    ///
    /// Detects calls to integer `from_ascii_bytes` methods when the input is a string slice,
    /// and suggests using the corresponding string parsing method instead.
    ///
    /// ### Why is this bad?
    ///
    /// `from_ascii_bytes` is intended for parsing byte slices. When the input is already a
    /// string slice, using `from_str` or `from_str_radix` expresses that intent more directly.
    ///
    /// ### Example
    /// ```no_run
    /// let decimal = u32::from_ascii_bytes("123");
    /// let hex = u32::from_ascii_bytes_radix("ff", 16);
    /// ```
    ///
    /// Use instead:
    /// ```no_run
    /// use std::str::FromStr;
    ///
    /// let decimal = u32::from_str("123");
    /// let hex = u32::from_str_radix("ff", 16);
    /// ```
    #[clippy::version = "1.102.0"]
    pub UNNECESSARY_FROM_ASCII_BYTES,
    style,
    "using `from_ascii_bytes` with a string slice"
}

declare_lint_pass!(UnnecessaryFromAsciiBytes => [UNNECESSARY_FROM_ASCII_BYTES]);

impl<'tcx> LateLintPass<'tcx> for UnnecessaryFromAsciiBytes {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        if let ExprKind::Call(func, [arg, ..]) = expr.kind
            && let ExprKind::Path(QPath::TypeRelative(ty, path_segment)) = func.kind
            && matches!(
                path_segment.ident.name,
                sym::from_ascii_bytes | sym::from_ascii_bytes_radix
            )
            && let target_ty = cx.typeck_results().node_type(ty.hir_id)
            && (target_ty.is_integral() || target_ty.is_diag_item(cx, sym::NonZero))
            && let arg_ty = cx.typeck_results().expr_ty(arg).peel_refs()
            && (arg_ty.is_str() || arg_ty.is_lang_item(cx, LangItem::String))
        {
            let (method_name, applicability, needs_from_str_import) = match path_segment.ident.name {
                sym::from_ascii_bytes_radix => ("from_str_radix", Applicability::MachineApplicable, false),
                sym::from_ascii_bytes => ("from_str", Applicability::MaybeIncorrect, true),
                _ => return,
            };

            let method_span = path_segment
                .args
                .and_then(GenericArgs::span_ext)
                .map_or(path_segment.ident.span, |args_span| {
                    path_segment.ident.span.to(args_span)
                });

            let mut edits = vec![(method_span, method_name.to_owned())];

            if !cx.typeck_results().expr_ty(arg).is_ref() {
                edits.push((arg.span, Sugg::hir(cx, arg, "..").addr().to_string()));
            }

            span_lint_and_then(
                cx,
                UNNECESSARY_FROM_ASCII_BYTES,
                path_segment.ident.span,
                format!("`{}` is used with str", path_segment.ident.name),
                |diag| {
                    diag.multipart_suggestion(format!("use `{method_name}` method instead"), edits, applicability);

                    if needs_from_str_import {
                        diag.note("you may need to import the `core::str::FromStr` trait");
                    }
                },
            );
        }
    }
}
