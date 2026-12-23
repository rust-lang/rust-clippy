use clippy_utils::diagnostics::span_lint_and_help;
use clippy_utils::res::{MaybeDef as _, MaybeQPath as _, MaybeResPath as _, MaybeTypeckRes as _};
use clippy_utils::visitors::is_const_evaluatable;
use clippy_utils::{strip_pat_refs, sym};
use rustc_hir::def::{DefKind, Res};
use rustc_hir::{BlockCheckMode, Body, Expr, ExprKind, StmtKind};
use rustc_lint::{LateContext, LateLintPass, declare_lint_pass};
use rustc_middle::ty;

declare_clippy_lint! {
    /// ### What it does
    /// Checks for floating-point sorting comparators that use `partial_cmp`
    /// with a constant fallback for incomparable values.
    ///
    /// ### Why is this bad?
    /// `partial_cmp` returns `None` when either operand is NaN. Replacing
    /// `None` with a constant ordering can violate the consistency requirements
    /// expected of a sorting comparator.
    ///
    /// * `Ordering::Equal` violates transitivity. For example, if 1.0 and NaN
    ///   compare equal, and NaN and 2.0 compare equal, then 1.0 and 2.0 must
    ///   also compare equal. But they don't.
    /// * `Ordering::Less` and `Ordering::Greater` violate sign symmetry.
    ///   Swapping the operands should reverse the ordering, but a constant
    ///   fallback returns the same ordering in both directions.
    ///
    /// As a result, sorting may panic or produce incorrectly ordered results.
    ///
    /// ### Example
    /// ```no_run
    /// use std::cmp::Ordering;
    ///
    /// let mut values = vec![1.0_f64, f64::NAN, 2.0];
    /// values.sort_by(|a, b| a.partial_cmp(b).unwrap_or(Ordering::Equal));
    /// ```
    ///
    /// Use instead:
    /// ```no_run
    /// let mut values = vec![1.0_f64, f64::NAN, 2.0];
    /// values.sort_by(f64::total_cmp);
    /// ```
    ///
    /// Note that `total_cmp` has different semantics: it distinguishes positive
    /// and negative zero and assigns NaNs a defined ordering.
    ///
    /// If the collection is guaranteed not to contain NaNs, use `expect` instead
    /// to make that assumption explicit:
    /// ```no_run
    /// let mut values = vec![1.0_f64, 2.0];
    /// values.sort_by(|a, b| a.partial_cmp(b).expect("values must not contain NaNs"));
    /// ```
    #[clippy::version = "1.102.0"]
    pub INVALID_FLOAT_SORT_COMPARATOR,
    suspicious,
    "floating-point sorting comparator may violate total ordering"
}

declare_lint_pass!(InvalidFloatSortComparator => [INVALID_FLOAT_SORT_COMPARATOR]);

impl<'tcx> LateLintPass<'tcx> for InvalidFloatSortComparator {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        if let ExprKind::MethodCall(method, receiver, [comparator], _) = expr.kind
            && matches!(method.ident.name, sym::sort_by | sym::sort_unstable_by)
            && let ty::Slice(element) = cx.typeck_results().expr_ty_adjusted(receiver).peel_refs().kind()
            && element.is_floating_point()
            && cx.ty_based_def(expr).opt_parent(cx).is_impl(cx)
            && let Some(body) = comparator_body(cx, comparator)
            && uses_partial_cmp_with_constant_fallback(cx, body)
        {
            span_lint_and_help(
                cx,
                INVALID_FLOAT_SORT_COMPARATOR,
                comparator.span,
                "this sort comparator uses a constant fallback for incomparable values",
                None,
                "use `total_cmp` for a total order, or `expect` if the values cannot be NaN",
            );
        }
    }
}

fn comparator_body<'tcx>(cx: &LateContext<'tcx>, comparator: &Expr<'tcx>) -> Option<&'tcx Body<'tcx>> {
    match comparator.kind {
        ExprKind::Closure(closure) => Some(cx.tcx.hir_body(closure.body)),
        ExprKind::Path(_) if let Res::Def(DefKind::Fn, id) = comparator.res(cx) => {
            cx.tcx.hir_maybe_body_owned_by(id.as_local()?)
        },
        _ => None,
    }
}

fn uses_partial_cmp_with_constant_fallback<'tcx>(cx: &LateContext<'tcx>, body: &Body<'tcx>) -> bool {
    if let ExprKind::MethodCall(unwrap, comparison, [fallback], _) = comparator_result(body.value).kind
        && unwrap.ident.name == sym::unwrap_or
        && let ExprKind::MethodCall(_, lhs, [rhs], _) = comparison.kind
        && let typeck = cx.tcx.typeck_body(body.id())
        && typeck
            .ty_based_def(comparison)
            .is_diag_item(cx, sym::cmp_partialord_cmp)
        && is_const_evaluatable(cx.tcx, typeck, fallback)
        && let [first, second] = body.params
        && let Some(lhs) = lhs.peel_borrows().res_local_id()
        && let Some(rhs) = rhs.peel_borrows().res_local_id()
    {
        let inputs = (strip_pat_refs(first.pat).hir_id, strip_pat_refs(second.pat).hir_id);
        inputs == (lhs, rhs) || inputs == (rhs, lhs)
    } else {
        false
    }
}

fn comparator_result<'tcx>(mut expr: &'tcx Expr<'tcx>) -> &'tcx Expr<'tcx> {
    while let ExprKind::Block(block, _) = expr.kind
        && matches!(block.rules, BlockCheckMode::DefaultBlock)
        && block.stmts.iter().all(|stmt| matches!(stmt.kind, StmtKind::Item(_)))
        && let Some(tail) = block.expr
    {
        expr = tail;
    }
    expr
}
