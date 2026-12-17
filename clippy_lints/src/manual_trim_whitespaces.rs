use clippy_config::Conf;
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::msrvs::Msrv;
use clippy_utils::source::snippet_with_applicability;
use clippy_utils::{msrvs, path_to_local_with_projections, peel_blocks, sym};
use rustc_hir::{ClosureKind, Expr, ExprKind, PatKind, PathSegment};
use rustc_lint::{Applicability, LateContext, LateLintPass, impl_lint_pass};

declare_clippy_lint! {
    /// ### What it does
    /// It lints manual implementation of trim-like methods, which use
    /// `char::is_ascii_whitespace` / `char::is_whitespace` check in closures passed as a parameter.
    /// ### Why is this bad?
    /// It makes code harder to read, and implements functionality, which is already present in stdlib.
    /// ### Example
    /// ```no_run,rust
    /// let _ = "hello".trim_end_matches(|c: char| c.is_ascii_whitespace());
    /// let _ = "bye".trim_matches(|c: char| c.is_whitespace());
    /// ```
    /// Use instead:
    /// ```no_run,rust
    /// let _ = "hello".trim_ascii_end();
    /// let _ = "bye".trim();
    /// ```
    #[clippy::version = "1.102.0"]
    pub MANUAL_TRIM_WHITESPACES,
    complexity,
    "manual implementation of trim methods"
}

impl_lint_pass!(ManualTrimWhitespaces => [MANUAL_TRIM_WHITESPACES]);

pub struct ManualTrimWhitespaces {
    msrv: Msrv,
}

impl ManualTrimWhitespaces {
    pub fn new(conf: &'static Conf) -> Self {
        Self { msrv: conf.msrv.into() }
    }
}

impl<'tcx> LateLintPass<'tcx> for ManualTrimWhitespaces {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'_>) {
        if let ExprKind::MethodCall(seg, recv, [arg], _) = expr.kind
            && let Some(match_type) = extract_trim_method(seg)
            && cx.typeck_results().expr_ty_adjusted(recv).peel_refs().is_str()
            && let Some(pred_type) = extract_predicate_from_closure_expr(cx, arg)
            && meets_ascii_msrv(cx, self.msrv, pred_type)
            && let Some(method_name) = try_build_method_name(pred_type, match_type)
        {
            let mut applicability = Applicability::MachineApplicable;
            let receiver = snippet_with_applicability(cx, recv.span, "..", &mut applicability);
            let sugg = format!("{receiver}.{method_name}()");

            span_lint_and_sugg(
                cx,
                MANUAL_TRIM_WHITESPACES,
                expr.span,
                format!("manual implementation of `{method_name}` method"),
                "use",
                sugg,
                Applicability::MachineApplicable,
            );
        }
    }
}

fn meets_ascii_msrv(cx: &LateContext<'_>, msrv: Msrv, pred_type: PredicateType) -> bool {
    matches!(pred_type, PredicateType::Plain) || msrv.meets(cx, msrvs::STR_TRIM_ASCII)
}

#[derive(Copy, Clone)]
enum PredicateType {
    Plain,
    Ascii,
}

fn try_build_method_name(pred_type: PredicateType, trim_pos: TrimPosition) -> Option<&'static str> {
    let method_name = match (pred_type, trim_pos) {
        (PredicateType::Plain, TrimPosition::Start) => "trim_start",
        (PredicateType::Plain, TrimPosition::End) => "trim_end",
        (PredicateType::Plain, TrimPosition::Left) => "trim_left",
        (PredicateType::Plain, TrimPosition::Right) => "trim_right",
        (PredicateType::Plain, TrimPosition::Both) => "trim",
        (PredicateType::Ascii, TrimPosition::Start) => "trim_ascii_start",
        (PredicateType::Ascii, TrimPosition::End) => "trim_ascii_end",
        (PredicateType::Ascii, TrimPosition::Both) => "trim_ascii",
        (PredicateType::Ascii, TrimPosition::Left | TrimPosition::Right) => return None,
    };
    Some(method_name)
}

fn extract_predicate_from_closure_expr(cx: &LateContext<'_>, expr: &'_ Expr<'_>) -> Option<PredicateType> {
    if let ExprKind::Closure(closure) = expr.kind
        && closure.kind == ClosureKind::Closure
        && let body = cx.tcx.hir_body(closure.body)
        && let [param] = body.params
        && let PatKind::Binding(_, param_hir_id, _, _) = param.pat.kind
        && let body = peel_blocks(body.value)
        && let ExprKind::MethodCall(method_seg, closure_receiver, [], _) = body.kind
        && let Some(expr_receiver_hir_id) = path_to_local_with_projections(closure_receiver)
        && param_hir_id == expr_receiver_hir_id
    {
        return match method_seg.ident.name {
            sym::is_ascii_whitespace => Some(PredicateType::Ascii),
            sym::is_whitespace => Some(PredicateType::Plain),
            _ => None,
        };
    }
    None
}

#[derive(Copy, Clone)]
enum TrimPosition {
    Left,
    Right,
    Start,
    End,
    Both,
}

fn extract_trim_method(seg: &PathSegment<'_>) -> Option<TrimPosition> {
    match seg.ident.name {
        sym::trim_matches => Some(TrimPosition::Both),
        sym::trim_start_matches => Some(TrimPosition::Start),
        sym::trim_end_matches => Some(TrimPosition::End),
        sym::trim_left_matches => Some(TrimPosition::Left),
        sym::trim_right_matches => Some(TrimPosition::Right),
        _ => None,
    }
}
