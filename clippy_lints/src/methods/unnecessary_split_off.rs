use super::UNNECESSARY_SPLIT_OFF;
use crate::methods::LateContext;
use clippy_utils::consts::{ConstEvalCtxt, Constant};
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::{expr_or_init, sym};
use rustc_errors::Applicability;
use rustc_hir::Expr;
use rustc_span::Span;

pub(super) fn check<'tcx>(cx: &LateContext<'tcx>, recv: &Expr<'tcx>, arg: &Expr<'tcx>, span: Span) {
    let ty = cx.typeck_results().expr_ty(recv);

    let diag_name = ty.ty_adt_def().and_then(|def| cx.tcx.get_diagnostic_name(def.did()));

    if diag_name == Some(sym::Vec) {
        let arg = expr_or_init(cx, arg);

        if matches!(ConstEvalCtxt::new(cx).eval(arg), Some(Constant::Int(0))) {
            span_lint_and_sugg(
                cx,
                UNNECESSARY_SPLIT_OFF,
                span,
                "unnecessary `split_off(0)`",
                "use",
                "drain(..).collect::<Vec<_>>()".to_string(),
                Applicability::MachineApplicable,
            );
        }
    }
}
