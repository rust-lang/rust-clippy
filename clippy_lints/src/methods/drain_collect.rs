use crate::methods::DRAIN_COLLECT;
use clippy_utils::consts::{ConstEvalCtxt, Constant};
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::res::{MaybeDef as _, MaybeResPath as _};
use clippy_utils::source::snippet;
use clippy_utils::{expr_or_init, is_full_collection_range, sym};
use rustc_errors::Applicability;
use rustc_hir::Expr;
use rustc_lint::{LateContext, std_or_core};
use rustc_middle::ty;

pub(super) fn check(cx: &LateContext<'_>, arg: Option<&Expr<'_>>, expr: &Expr<'_>, recv: &Expr<'_>) {
    let ty = cx.typeck_results().expr_ty(recv);
    let (is_ref, ty) = match *ty.kind() {
        ty::Ref(_, ty, _) => (true, ty),
        _ => (false, ty),
    };
    if cx.typeck_results().expr_ty(expr) == ty
        && let Some(did) = ty.opt_def_id()
        && (cx.tcx.lang_items().string() == Some(did)
            || matches!(
                ty.opt_diag_name(cx),
                Some(sym::HashMap | sym::HashSet | sym::BinaryHeap | sym::Vec | sym::VecDeque)
            ))
        && arg.is_none_or(|arg| is_full_collection_range(cx, recv.res_local_id(), arg))
        && let Some(exec_context) = std_or_core(cx)
    {
        let recv = snippet(cx, recv.span, "<expr>");
        let sugg = if is_ref {
            format!("{exec_context}::mem::take({recv})")
        } else {
            format!("{exec_context}::mem::take(&mut {recv})")
        };

        span_lint_and_sugg(
            cx,
            DRAIN_COLLECT,
            expr.span,
            "draining all elements of a collection into a new collection of the same type",
            "use `mem::take` to avoid creating a new allocation",
            sugg,
            Applicability::MachineApplicable,
        );
    }
}

pub(super) fn check_split_off<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &Expr<'tcx>,
    arg: &Expr<'tcx>,
    recv: &Expr<'tcx>,
    // span: Span,
) {
    if let Some(def) = cx.typeck_results().expr_ty(recv).ty_adt_def()
        && let Some(sym::Vec) = cx.tcx.get_diagnostic_name(def.did())
        && let arg = expr_or_init(cx, arg)
        && let Some(Constant::Int(0)) = ConstEvalCtxt::new(cx).eval(arg)
    {
        let recv = snippet(cx, recv.span, "<expr>");
        let sugg = format!("std::mem::take(&mut {recv})");

        span_lint_and_sugg(
            cx,
            DRAIN_COLLECT,
            expr.span,
            "unnecessary `split_off(0)`",
            "use",
            sugg,
            Applicability::MaybeIncorrect,
        );
    }
}
