use clippy_utils::diagnostics::{span_lint_and_sugg, span_lint_and_then};
use clippy_utils::res::MaybeDef as _;
use clippy_utils::source::SpanExt as _;
use clippy_utils::sugg::Sugg;
use clippy_utils::{is_receiver_of_method_call, sym};

use rustc_errors::Applicability;
use rustc_hir::{Expr, ExprKind};
use rustc_lint::LateContext;
use rustc_span::Span;

use super::UNNECESSARY_GET_THEN_CHECK;

pub(super) fn check(
    cx: &LateContext<'_>,
    expr: &Expr<'_>,
    call_span: Span,
    get_call: &Expr<'_>,
    get_caller: &Expr<'_>,
    arg: &Expr<'_>,
    is_some: bool,
) {
    if let ExprKind::MethodCall(path, _, _, get_call_span) = get_call.kind
        && let Some(method) = match cx.typeck_results().expr_ty(get_caller).opt_diag_name(cx) {
            Some(sym::HashSet | sym::BTreeSet) => Some("contains"),
            Some(sym::HashMap | sym::BTreeMap) => Some("contains_key"),
            _ => None,
        }
        && let both_calls_span = get_call_span.with_hi(call_span.hi())
        && let Some(snippet) = both_calls_span.get_text(cx)
        && let Some(arg_snippet) = arg.span.get_text(cx)
    {
        let generics_snippet = if let Some(generics) = path.args
            && let Some(generics_snippet) = generics.span_ext.get_text(cx)
        {
            format!("::{generics_snippet}")
        } else {
            String::new()
        };
        let suggestion = format!("{method}{generics_snippet}({arg_snippet})");
        if is_some {
            span_lint_and_sugg(
                cx,
                UNNECESSARY_GET_THEN_CHECK,
                both_calls_span,
                format!("unnecessary use of `{snippet}`"),
                "replace it with",
                suggestion,
                Applicability::MachineApplicable,
            );
        } else if let Some(caller_snippet) = get_caller.span.get_text(cx) {
            let full_span = get_caller.span.with_hi(call_span.hi());
            let mut sugg = !Sugg::NonParen(format!("{caller_snippet}.{suggestion}").into());
            // `!` binds looser than a method call, so `!a.b().c()` != `(!a.b()).c()`
            if is_receiver_of_method_call(cx, expr) {
                sugg = sugg.maybe_paren();
            }

            span_lint_and_then(
                cx,
                UNNECESSARY_GET_THEN_CHECK,
                both_calls_span,
                format!("unnecessary use of `{snippet}`"),
                |diag| {
                    diag.span_suggestion(
                        full_span,
                        "replace it with",
                        sugg.to_string(),
                        Applicability::MachineApplicable,
                    );
                },
            );
        }
    }
}
