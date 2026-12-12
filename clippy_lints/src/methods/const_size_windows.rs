use super::CONST_SIZE_WINDOWS;
use clippy_utils::consts::{ConstEvalCtxt, Constant};
use clippy_utils::diagnostics::span_lint_and_then;
use clippy_utils::msrvs::Msrv;
use clippy_utils::res::{MaybeDef as _, MaybeTypeckRes as _};
use clippy_utils::source::snippet_opt;
use clippy_utils::sugg::Sugg;
use clippy_utils::ty::{deref_chain, get_adt_inherent_method, implements_trait_with_env_from_iter};
use clippy_utils::visitors::is_const_param_evaluatable;
use clippy_utils::{contains_name, msrvs, sym};
use itertools::Itertools as _;
use rustc_ast::LitKind;
use rustc_data_structures::packed::Pu128;
use rustc_errors::Applicability;
use rustc_hir::def_id::DefId;
use rustc_hir::{Expr, ExprKind, UnOp};
use rustc_lint::LateContext;
use rustc_middle::ty::{AssocTag, EarlyBinder, GenericParamDefKind, Ty, Unnormalized};
use rustc_span::{Span, Symbol, SyntaxContext};

const ARRAY_WINDOWS: Symbol = sym::array_windows;
const WINDOWS: Symbol = sym::windows;
const SLICE: Symbol = sym::slice;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Suggestion {
    span_location: SpanLocation,
    code: String,
    destructuring_example: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SpanLocation {
    MethodCall,
    EntireExpression,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct DestructuredArray {
    array_snippet: String,
    extent: DestructuringExtent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum DestructuringExtent {
    Full,
    Partial,
}

pub(super) fn check<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx Expr<'tcx>,
    recv: &'tcx Expr<'tcx>,
    size_arg: &'tcx Expr<'tcx>,
    call_span: Span,
    msrv: Msrv,
) {
    // Ignore cases where entire expression originates from a macro.
    if expr.span.from_expansion() {
        return;
    }

    // Ignore Rust versions where `slice::array_windows` has not stabilized
    if !msrv.meets(cx, msrvs::ARRAY_WINDOWS) {
        return;
    }

    if is_const_size_window(cx, expr, size_arg) {
        span_lint_and_then(
            cx,
            CONST_SIZE_WINDOWS,
            call_span,
            format!("using `{SLICE}::{WINDOWS}` with a constant size instead of `{SLICE}::{ARRAY_WINDOWS}`"),
            |diag| {
                if let Some(Suggestion {
                    span_location,
                    code,
                    destructuring_example,
                }) = compute_suggestion(cx, recv, size_arg, expr.span.ctxt())
                {
                    let span = match span_location {
                        SpanLocation::MethodCall => call_span,
                        SpanLocation::EntireExpression => expr.span,
                    };
                    diag.span_suggestion(span, "try", code, Applicability::MaybeIncorrect);

                    if let Some(example) = destructuring_example {
                        diag.note(format!("this allows array destructuring: `{example}`"));
                    }
                } else {
                    diag.span_help(call_span, format!("consider using `{SLICE}::{ARRAY_WINDOWS}` here"));
                }
            },
        );
    }
}

fn is_const_size_window<'tcx>(cx: &LateContext<'tcx>, expr: &Expr<'_>, size_arg: &'tcx Expr<'_>) -> bool {
    let is_slice_method_call = cx
        .ty_based_def(expr)
        .opt_parent(cx)
        .opt_impl_ty(cx)
        .map(EarlyBinder::instantiate_identity)
        .map(Unnormalized::skip_normalization)
        .is_some_and(Ty::is_slice);

    let is_non_zero_const_size = is_const_param_evaluatable(cx.tcx, cx.typeck_results(), size_arg)
        && ConstEvalCtxt::new(cx)
            .eval(size_arg)
            .is_none_or(|size| size != Constant::Int(0));

    is_slice_method_call && is_non_zero_const_size
}

fn compute_suggestion<'tcx>(
    cx: &LateContext<'tcx>,
    recv: &'tcx Expr<'tcx>,
    size_arg: &'tcx Expr<'tcx>,
    syntax_cx: SyntaxContext,
) -> Option<Suggestion> {
    let recv_snippet = snippet_opt(cx, recv.span.source_callsite())?;
    let size_arg_snippet = snippet_opt(cx, size_arg.span.source_callsite())?;

    let size_generic_const_arg = if is_non_macro_literal(size_arg) {
        size_arg_snippet
    } else {
        format!("{{ {size_arg_snippet} }}")
    };

    let is_ufcs_required = is_array_windows_method_call_ambiguous(cx, recv);

    let (span_location, code) = if is_ufcs_required {
        (
            SpanLocation::EntireExpression,
            format!(
                "<[_]>::{ARRAY_WINDOWS}::<{size_generic_const_arg}>({})",
                normalize_expr_to_single_ref(cx, recv, syntax_cx)?
            ),
        )
    } else {
        (
            SpanLocation::MethodCall,
            format!("{ARRAY_WINDOWS}::<{size_generic_const_arg}>()"),
        )
    };

    let destructuring_example =
        build_destructured_array(cx, size_arg).and_then(|DestructuredArray { array_snippet, extent }| {
            let iterator_expr_snippet = match extent {
                DestructuringExtent::Full if is_ufcs_required => {
                    format!(
                        "<[_]>::{ARRAY_WINDOWS}({})",
                        normalize_expr_to_single_ref(cx, recv, syntax_cx)?
                    )
                },
                DestructuringExtent::Full => format!("{recv_snippet}.{ARRAY_WINDOWS}()"),
                DestructuringExtent::Partial if is_ufcs_required => format!(
                    "<[_]>::{ARRAY_WINDOWS}::<{size_generic_const_arg}>({})",
                    normalize_expr_to_single_ref(cx, recv, syntax_cx)?
                ),
                DestructuringExtent::Partial => format!("{recv_snippet}.{ARRAY_WINDOWS}::<{size_generic_const_arg}>()"),
            };

            Some(format!("for {array_snippet} in {iterator_expr_snippet}"))
        });

    Some(Suggestion {
        span_location,
        code,
        destructuring_example,
    })
}

fn build_destructured_array(cx: &LateContext<'_>, size_arg: &Expr<'_>) -> Option<DestructuredArray> {
    const MAX_HINTED_DESTRUCTURED_ARRAY_LENGTH: u128 = 5;
    let containing_body = &cx
        .tcx
        .hir_body_owned_by(cx.tcx.hir_enclosing_body_owner(size_arg.hir_id))
        .value;
    let is_unused_name = |name: &&str| !contains_name(Symbol::intern(name), containing_body, cx);

    let destructured_array = if let ExprKind::Lit(lit) = size_arg.kind
        && let LitKind::Int(Pu128(length), _) = lit.node
        && length <= MAX_HINTED_DESTRUCTURED_ARRAY_LENGTH
        && let length = length as usize
        && !size_arg.span.from_expansion()
    {
        const EXACT_LEN_POTENTIAL_NAMES: &[&[&str]] = &[&["left", "right"], &["x", "y", "z"]];

        const ANY_LEN_POTENTIAL_NAMES: &[&[&str]] = &[
            &["item_1", "item_2", "item_3", "item_4", "item_5"],
            &["el_1", "el_2", "el_3", "el_4", "el_5"],
            &["x1", "x2", "x3", "x4", "x5"],
        ];

        let comma_separated_variables = EXACT_LEN_POTENTIAL_NAMES
            .iter()
            .filter(|names| names.len() == length)
            .chain(ANY_LEN_POTENTIAL_NAMES.iter().filter(|names| names.len() >= length))
            .map(|names| &names[..length])
            .find(|names| names.iter().all(is_unused_name))?
            .join(", ");

        DestructuredArray {
            array_snippet: format!("[{comma_separated_variables}]"),
            extent: DestructuringExtent::Full,
        }
    } else {
        const POTENTIAL_NAMES: &[&str] = &["item", "element", "el", "a", "x"];
        let name = POTENTIAL_NAMES.iter().find(|name| is_unused_name(name))?;
        DestructuredArray {
            array_snippet: format!("[{name}, ..]"),
            extent: DestructuringExtent::Partial,
        }
    };

    Some(destructured_array)
}

fn is_non_macro_literal(expr: &Expr<'_>) -> bool {
    !expr.span.from_expansion() && matches!(&expr.kind, ExprKind::Lit(_))
}

/// We are overly careful with this check: we allow FP because our goal is never allowing FN.
/// The worst-case scenario of being overly careful is that UFCS is suggested when it isn't strictly
/// necessary.
fn is_array_windows_method_call_ambiguous(cx: &LateContext<'_>, recv: &Expr<'_>) -> bool {
    let recv_type = cx.typeck_results().expr_ty(recv);
    let recv_adjustments: Vec<_> = deref_chain(cx, recv_type)
        .flat_map(|ty| {
            [
                ty,
                Ty::new_imm_ref(cx.tcx, cx.tcx.lifetimes.re_erased, ty),
                Ty::new_mut_ref(cx.tcx, cx.tcx.lifetimes.re_erased, ty),
            ]
        })
        .chain([cx.typeck_results().expr_ty_adjusted(recv)])
        .collect();

    let conflicting_traits = cx
        .tcx
        .visible_traits()
        .filter(|&trait_def_id| trait_declares_array_windows(cx, trait_def_id));

    let has_inherent_clash = recv_adjustments
        .iter()
        .any(|&ty| get_adt_inherent_method(cx, ty, ARRAY_WINDOWS).is_some());

    let has_trait_clash =
        conflicting_traits
            .cartesian_product(recv_adjustments)
            .any(|(conflicting_trait, candidate_recv_type)| {
                is_trait_potentially_implemented_by_type(cx, conflicting_trait, candidate_recv_type)
            });

    has_inherent_clash || has_trait_clash
}

/// Returns true for "maybe", biased towards FP
fn is_trait_potentially_implemented_by_type<'tcx>(cx: &LateContext<'tcx>, trait_id: DefId, ty: Ty<'tcx>) -> bool {
    let trait_generics = cx.tcx.generics_of(trait_id);
    let trait_args: Result<Vec<_>, _> = trait_generics
        .own_params
        .iter()
        .skip(trait_generics.has_self.into())
        .map(|param| match param.kind {
            // inference variable (intent: any type)
            GenericParamDefKind::Type { .. } => Ok(None),
            // erased lifetime (intent: any lifetime)
            GenericParamDefKind::Lifetime => Ok(Some(cx.tcx.lifetimes.re_erased.into())),
            // no way to express "any const", so we short-circuit, defaulting to true
            GenericParamDefKind::Const { .. } => Err(()),
        })
        .collect();

    trait_args
        .ok()
        .is_none_or(|args| implements_trait_with_env_from_iter(cx.tcx, cx.typing_env(), ty, trait_id, None, args))
}

fn trait_declares_array_windows(cx: &LateContext<'_>, trait_def_id: DefId) -> bool {
    cx.tcx
        .associated_items(trait_def_id)
        .filter_by_name_unhygienic(ARRAY_WINDOWS)
        .any(|item| item.tag() == AssocTag::Fn)
}

/// Attempt to produce a snippet that coerces to `&T`.
///
/// Attempts this by removing/adding `&` and `*` operators. Stops at macro expansion.
///
/// Examples:
/// if `expr` is of type `T` -> `&expr`
/// if `expr` is of type `&T` or `&&T` or `&&&T` -> `expr`
fn normalize_expr_to_single_ref<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &Expr<'tcx>,
    syntax_cx: SyntaxContext,
) -> Option<String> {
    let peel = |expr: &Expr<'tcx>| match expr.kind {
        _ if expr.span.from_expansion() => None,
        ExprKind::AddrOf(_, _, inner) => Some(inner),
        ExprKind::Unary(UnOp::Deref, inner) if !cx.typeck_results().expr_ty(inner).is_raw_ptr() => Some(inner),
        _ => None,
    };

    // Peel & and * until we reach macro expansion or core referent
    let mut referent = expr;
    while let Some(inner) = peel(referent) {
        referent = inner;
    }

    let referent_snippet = snippet_opt(cx, referent.span.source_callsite())?;
    let referent_sugg = Sugg::hir_with_context(
        cx,
        referent,
        syntax_cx,
        &referent_snippet,
        &mut Applicability::Unspecified,
    );
    let normalized_sugg = if cx.typeck_results().expr_ty(referent).is_ref() {
        referent_sugg.strip_paren()
    } else {
        referent_sugg.strip_paren().addr()
    };

    Some(normalized_sugg.to_string())
}
