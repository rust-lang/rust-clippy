use super::SUSPICIOUS_SLICE_COPIES;
use crate::clippy_utils::source::SpanExt as _;
use clippy_utils::diagnostics::span_lint_and_then;
use clippy_utils::msrvs::Msrv;
use clippy_utils::source::{IntoSpan as _, snippet_with_context};
use clippy_utils::ty::implements_trait;
use clippy_utils::{msrvs, sym};
use rustc_ast::{BindingMode, BorrowKind, Mutability, UnOp};
use rustc_errors::Applicability;
use rustc_hir::def::Res;
use rustc_hir::{Expr, ExprKind, Node, Param, PatKind, Path, QPath};
use rustc_lint::LateContext;
use rustc_middle::ty;
use rustc_middle::ty::adjustment::{Adjust, DerefAdjustKind};
use rustc_middle::ty::{GenericArgKind, Ty};
use rustc_span::Span;

enum TryIntoReceiver {
    Slice,
    SliceMutRef,
}

impl TryIntoReceiver {
    fn from_ty(ty: Ty<'_>) -> Option<Self> {
        match ty.kind() {
            ty::Slice(_) => Some(TryIntoReceiver::Slice),
            ty::Ref(_, ref_ty, Mutability::Mut) if let ty::Slice(_) = ref_ty.kind() => {
                Some(TryIntoReceiver::SliceMutRef)
            },
            _ => None,
        }
    }
}

pub(super) fn check(
    cx: &LateContext<'_>,
    try_into_expr: &Expr<'_>,
    recv_expr: &Expr<'_>,
    try_into_span: Span,
    msrv: Msrv,
) {
    if let Some(receiver) = TryIntoReceiver::from_ty(cx.typeck_results().expr_ty(recv_expr))

        // try_into was instantiated with [T; N]
        && let Some(dst_ty) = cx.typeck_results().node_args(try_into_expr.hir_id).get(1)
        && let GenericArgKind::Type(arg_ty) = dst_ty.kind()
        && let ty::Array(..) = arg_ty.kind()

        && let mut parent_iter = cx.tcx.hir_parent_iter(try_into_expr.hir_id)

        // calls unwrap() or expect()
        && let Some((_, Node::Expr(unwrap_expr))) = parent_iter.next()
        && let ExprKind::MethodCall(path, .., unwrap_span) = unwrap_expr.kind
        && let sym::unwrap | sym::expect = path.ident.name

        // use mut ref
        && let Some((_, Node::Expr(mut_ref_expr))) = parent_iter.next()
        && let ExprKind::AddrOf(BorrowKind::Ref, Mutability::Mut, inner_expr) = mut_ref_expr.kind

        // check mutable borrow is possible
        && (matches!(receiver, TryIntoReceiver::SliceMutRef) || slice_can_be_borrowed_mutably(cx, recv_expr))
    {
        let span = mut_ref_expr.span.with_hi(inner_expr.span.hi());

        span_lint_and_then(
            cx,
            SUSPICIOUS_SLICE_COPIES,
            span,
            "using a mutable reference to temporary array",
            |diag| {
                let mut applicability = Applicability::MaybeIncorrect;

                let (recv_snippet, _) =
                    snippet_with_context(cx, recv_expr.span, try_into_span.ctxt(), "..", &mut applicability);
                let (unwrap_snippet, _) =
                    snippet_with_context(cx, unwrap_span, try_into_span.ctxt(), "..", &mut applicability);
                let (mut_ref_snippet, _) = snippet_with_context(
                    cx,
                    mut_ref_expr
                        .span
                        .until(inner_expr.span.with_leading_whitespace(cx).into_span()),
                    try_into_span.ctxt(),
                    "..",
                    &mut applicability,
                );

                let borrow_sugg = if msrv.meets(cx, msrvs::SLICE_AS_MUT_ARRAY) {
                    format!("{recv_snippet}.as_mut_array().{unwrap_snippet}")
                } else {
                    match receiver {
                        TryIntoReceiver::Slice => {
                            format!("({mut_ref_snippet} {recv_snippet}).try_into().{unwrap_snippet}")
                        },
                        TryIntoReceiver::SliceMutRef => format!("{recv_snippet}.try_into().{unwrap_snippet}"),
                    }
                };

                let copy_sugg = match receiver {
                    TryIntoReceiver::Slice => {
                        format!("{mut_ref_snippet} <[_; _]>::try_from(&{recv_snippet}).{unwrap_snippet}")
                    },
                    TryIntoReceiver::SliceMutRef => {
                        format!("{mut_ref_snippet} <[_; _]>::try_from({recv_snippet}).{unwrap_snippet}")
                    },
                };

                diag.span_suggestion(span, "borrow the slice as an array", borrow_sugg, applicability);
                diag.span_suggestion(
                    span,
                    "explicitly create a new array using `TryFrom`",
                    copy_sugg,
                    applicability,
                );
            },
        );
    }
}

fn slice_can_be_borrowed_mutably(cx: &LateContext<'_>, recv_expr: &Expr<'_>) -> bool {
    let deref_mut_trait = cx.tcx.lang_items().deref_mut_trait();
    let index_mut_trait = cx.tcx.lang_items().index_mut_trait();

    let impls_deref_mut_trait = |ty| deref_mut_trait.is_some_and(|trait_id| implements_trait(cx, ty, trait_id, &[]));
    let impls_index_mut = |ty, idx| index_mut_trait.is_some_and(|trait_id| implements_trait(cx, ty, trait_id, &[idx]));

    let mut cur_expr = recv_expr;

    loop {
        if cx
            .typeck_results()
            .expr_adjustments(cur_expr)
            .iter()
            .map_while(|adj| match adj.kind {
                Adjust::Deref(k) => Some((adj.target, k)),
                _ => None,
            })
            .try_fold(
                cx.typeck_results().expr_ty(cur_expr),
                |ty, (target, deref)| match deref {
                    DerefAdjustKind::Builtin => (ty.ref_mutability() != Some(Mutability::Not)).then_some(target),
                    DerefAdjustKind::Overloaded(_) => impls_deref_mut_trait(ty).then_some(target),
                    DerefAdjustKind::Pin => None,
                },
            )
            .is_none()
        {
            return false;
        }

        match cur_expr.kind {
            ExprKind::Unary(UnOp::Deref, base) => {
                if !impls_deref_mut_trait(cx.typeck_results().expr_ty_adjusted(base)) {
                    return false;
                }

                cur_expr = base;
            },

            ExprKind::Index(base, idx, _) => {
                let base_ty = cx.typeck_results().expr_ty(base);

                cur_expr = if impls_index_mut(base_ty, cx.typeck_results().expr_ty(idx).into())
                    || base_ty.ref_mutability() == Some(Mutability::Mut)
                {
                    base
                } else {
                    return false;
                }
            },

            ExprKind::Field(base, _) => cur_expr = base,

            ExprKind::Path(QPath::Resolved(
                _,
                Path {
                    res: Res::Local(local), ..
                },
            )) => {
                let node = cx.tcx.hir_node(*local);

                return match node {
                    Node::Pat(pat) | Node::Param(&Param { pat, .. }) => {
                        matches!(pat.kind, PatKind::Binding(BindingMode::MUT, _, _, _))
                            || cx.typeck_results().node_type(*local).ref_mutability() == Some(Mutability::Mut)
                    },
                    _ => false,
                };
            },

            _ => {
                return false;
            },
        }
    }
}
