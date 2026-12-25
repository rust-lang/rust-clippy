use super::UNNECESSARY_SPLIT_OFF;
use crate::methods::LateContext;
use clippy_utils::consts::{ConstEvalCtxt, Constant};
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::{expr_or_init, sym};
use rustc_errors::Applicability;
use rustc_hir::Expr;
use rustc_span::Span;

pub(super) fn check<'tcx>(cx: &LateContext<'tcx>, recv: &Expr<'tcx>, arg: &Expr<'tcx>, span: Span) {
    if let Some(def) = cx.typeck_results().expr_ty(recv).ty_adt_def()
        && let Some(sym::Vec) = cx.tcx.get_diagnostic_name(def.did())
        && let arg = expr_or_init(cx, arg)
        && let Some(Constant::Int(0)) = ConstEvalCtxt::new(cx).eval(arg)
    {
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
