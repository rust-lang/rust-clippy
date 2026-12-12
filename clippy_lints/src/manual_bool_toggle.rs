use clippy_config::Conf;
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::eq_expr_value;
use clippy_utils::msrvs::{self, Msrv};
use clippy_utils::sugg::Sugg;
use rustc_errors::Applicability;
use rustc_hir::{Expr, ExprKind, UnOp};
use rustc_lint::{LateContext, LateLintPass, impl_lint_pass};
use rustc_middle::ty;

declare_clippy_lint! {
    /// ### What it does
    /// Detects manual re-implementations of `std::bool::toggle`.
    ///
    /// ### Why is this bad?
    /// Because the function call specifies intent and avoids repeating
    /// the variable name on both sides of the assignment.
    ///
    /// ### Example
    /// ```no_run
    /// // some_bool = !some_bool;
    /// ```
    /// Use instead:
    /// ```no_run
    /// // some_bool.toggle();
    /// ```
    #[clippy::version = "1.102.0"]
    pub MANUAL_BOOL_TOGGLE,
    nursery,
    "manual bool::toggle implementation"
}

impl_lint_pass!(ManualBoolToggle => [MANUAL_BOOL_TOGGLE]);

pub struct ManualBoolToggle {
    msrv: Msrv,
}

impl ManualBoolToggle {
    pub fn new(conf: &'static Conf) -> Self {
        Self { msrv: conf.msrv.into() }
    }
}

impl LateLintPass<'_> for ManualBoolToggle {
    fn check_expr(&mut self, cx: &LateContext<'_>, expr: &Expr<'_>) {
        if !self.msrv.meets(cx, msrvs::BOOL_TOGGLE) {
            return;
        }

        // TODO: macro expansion handling
        if expr.span.from_expansion() {
            return;
        }

        let receiver = match &expr.kind {
            ExprKind::Assign(lhs, rhs, _) if let ExprKind::Unary(UnOp::Not, operand) = &rhs.kind => {
                // Check that left and right are the same and side-effect free
                let ctxt = expr.span.ctxt();
                if !eq_expr_value(cx, ctxt, lhs, operand) {
                    return;
                }

                if !cx.typeck_results().expr_ty(lhs).is_bool() {
                    return;
                }

                if let ExprKind::Unary(UnOp::Deref, inner) = lhs.kind
                    && let ty::Ref(..) = cx.typeck_results().expr_ty(inner).kind()
                {
                    inner
                } else {
                    lhs
                }
            },
            _ => {
                return;
            },
        };

        emit_toggle_suggestion(cx, expr, receiver);
    }
}

fn emit_toggle_suggestion(cx: &LateContext<'_>, expr: &Expr<'_>, receiver: &Expr<'_>) {
    let mut applicability = Applicability::MachineApplicable;

    let receiver_snip = Sugg::hir_with_context(cx, receiver, expr.span.ctxt(), "..", &mut applicability).maybe_paren();

    let sugg = format!("{receiver_snip}.toggle()");
    span_lint_and_sugg(
        cx,
        MANUAL_BOOL_TOGGLE,
        expr.span,
        "assigning a boolean to its negation",
        "consider using bool::toggle instead",
        sugg,
        applicability,
    );
}
