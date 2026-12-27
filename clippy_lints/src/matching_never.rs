use clippy_config::Conf;
use clippy_utils::diagnostics::span_lint_and_then;
use clippy_utils::msrvs::{self, Msrv};
use rustc_hir::{Expr, ExprKind, MatchSource};
use rustc_lint::{Applicability, LateContext, LateLintPass, impl_lint_pass};

declare_clippy_lint! {
    /// ### What it does
    ///
    /// Detects matches on value of type `!`.
    ///
    /// ### Why is this bad?
    ///
    /// `!` can be coerced to any type, thus the match is useless.
    ///
    /// ### Example
    /// ```no_run
    /// fn never_to_any<T>(never: !) -> T {
    ///     match never {}
    /// }
    /// ```
    /// Use instead:
    /// ```no_run
    /// fn never_to_any<T>(never: !) -> T {
    ///     never
    /// }
    /// ```
    #[clippy::version = "1.102.0"]
    pub MATCHING_NEVER,
    style,
    "matching on an expression of type `!`, instead of using never-to-any coercion"
}

impl_lint_pass!(MatchingNever => [MATCHING_NEVER]);

pub struct MatchingNever {
    msrv: Msrv,
}

impl MatchingNever {
    pub fn new(conf: &'static Conf) -> Self {
        Self { msrv: conf.msrv.into() }
    }
}

impl LateLintPass<'_> for MatchingNever {
    fn check_expr(&mut self, cx: &LateContext<'_>, expr: &Expr<'_>) {
        if let ExprKind::Match(scrutinee, _, MatchSource::Normal | MatchSource::Postfix) = expr.kind
            && cx
                .typeck_results
                .is_some_and(|t| t.expr_ty_adjusted(scrutinee) == cx.tcx.types.never)
            && self.msrv.meets(cx, msrvs::NEVER_TYPE)
        {
            span_lint_and_then(cx, MATCHING_NEVER, expr.span, "useless match on `!`", |diag| {
                diag.multipart_suggestion(
                    "use never-to-any coercion",
                    vec![
                        (expr.span.until(scrutinee.span), String::new()),
                        (scrutinee.span.between(expr.span.shrink_to_hi()), String::new()),
                    ],
                    Applicability::MachineApplicable,
                );
            });
        }
    }
}
