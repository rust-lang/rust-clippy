use clippy_utils::diagnostics::span_lint_and_then;
use clippy_utils::source::snippet_with_applicability;
use clippy_utils::ty::has_drop;
use rustc_errors::Applicability;
use rustc_hir::Expr;
use rustc_lint::LateContext;
use rustc_middle::ty::cast::CastTy;
use rustc_middle::ty::{self, Ty, VariantDef};

use super::FN_TO_NUMERIC_CAST_ANY;

pub(super) fn check<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &Expr<'_>,
    cast_expr: &Expr<'_>,
    cast_from: Ty<'tcx>,
    cast_to: Ty<'_>,
) {
    if cast_from.is_fn() {
        let cast_from_binder = cast_from.fn_sig(cx.tcx).output();
        let cast_from_ret_ty = cx.tcx.instantiate_bound_regions_with_erased(cast_from_binder);
        let mut applicability = Applicability::MaybeIncorrect;
        let from_snippet = snippet_with_applicability(cx, cast_expr.span, "..", &mut applicability);

        span_lint_and_then(
            cx,
            FN_TO_NUMERIC_CAST_ANY,
            expr.span,
            format!("casting function pointer `{from_snippet}` to `{cast_to}`"),
            |diag| {
                if !is_ret_ty_castable(cx, cast_from_ret_ty) {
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

fn is_ret_ty_castable<'tcx>(cx: &LateContext<'tcx>, ret_ty: Ty<'tcx>) -> bool {
    if has_drop(cx, ret_ty) {
        return false;
    }

    // External enums contain `#[non_exhaustive]` attributes in variants is not castable.
    if let ty::Adt(adt, _) = ret_ty.kind()
        && adt.is_enum()
        && !adt.did().is_local()
        && adt.variants().iter().any(VariantDef::is_field_list_non_exhaustive)
    {
        return false;
    }

    match CastTy::from_ty(ret_ty) {
        // For raw ptrs like `*const str` or `*const [u8]` that cannot cast to int.
        Some(CastTy::Ptr(tm)) => tm.ty.is_sized(cx.tcx, cx.typing_env()),
        Some(_) => true,
        None => false,
    }
}
