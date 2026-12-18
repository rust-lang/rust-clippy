use clippy_utils::diagnostics::span_lint_and_then;
use clippy_utils::source::snippet_with_applicability;
use rustc_errors::Applicability;
use rustc_hir::Expr;
use rustc_lint::LateContext;
use rustc_middle::ty::Ty;
use rustc_middle::ty::cast::CastTy;

use super::FN_TO_NUMERIC_CAST_ANY;

pub(super) fn check<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &Expr<'_>,
    cast_expr: &Expr<'_>,
    cast_from: Ty<'tcx>,
    cast_to: Ty<'_>,
) {
    if cast_from.is_fn() {
        let mut applicability = Applicability::MaybeIncorrect;
        let from_snippet = snippet_with_applicability(cx, cast_expr.span, "..", &mut applicability);

        span_lint_and_then(
            cx,
            FN_TO_NUMERIC_CAST_ANY,
            expr.span,
            format!("casting function pointer `{from_snippet}` to `{cast_to}`"),
            |diag| {
                if !can_cast_to_int(cx, cast_from) {
                    return;
                }

                diag.span_suggestion_verbose(
                    expr.span,
                    "did you mean to invoke the function?",
                    format!("{from_snippet}() as {cast_to}"),
                    applicability,
                );
            },
        );
    }
}

/// Check whether function return type can be cast to int.
fn can_cast_to_int<'tcx>(cx: &LateContext<'tcx>, cast_from: Ty<'tcx>) -> bool {
    let binder = cast_from.fn_sig(cx.tcx).output();
    let ret_ty = cx.tcx.instantiate_bound_regions_with_erased(binder);
    match CastTy::from_ty(ret_ty) {
        // For raw ptrs like `*const str` or `*const [u8]` that cannot cast to int.
        Some(CastTy::Ptr(tm)) => tm.ty.is_sized(cx.tcx, cx.typing_env()),
        Some(_) => true,
        None => false,
    }
}
