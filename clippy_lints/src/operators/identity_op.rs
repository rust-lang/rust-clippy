use clippy_utils::consts::{ConstEvalCtxt, Constant, FullInt};
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::source::snippet_with_applicability;
use clippy_utils::{ExprUseNode, clip, get_expr_use_site, peel_hir_expr_refs, unsext};
use rustc_errors::Applicability;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::{BinOpKind, Expr, ExprKind, Node, Path, QPath};
use rustc_lint::LateContext;
use rustc_middle::ty::{self, Ty};
use rustc_span::kw;

use super::IDENTITY_OP;

pub(crate) fn check<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx Expr<'_>,
    op: BinOpKind,
    left: &'tcx Expr<'_>,
    right: &'tcx Expr<'_>,
) {
    let ctxt = expr.span.ctxt();
    let eval_ctxt = ConstEvalCtxt::new(cx);

    let (is_commutative, identity_bit_repr) = match op {
        BinOpKind::Add | BinOpKind::BitOr | BinOpKind::BitXor => (true, Identity::Zero),
        BinOpKind::Mul => (true, Identity::One),
        BinOpKind::BitAnd => (true, Identity::BitwiseAllOnes),
        BinOpKind::Shl | BinOpKind::Shr | BinOpKind::Sub => (false, Identity::Zero),
        BinOpKind::Div => (false, Identity::One),
        BinOpKind::Rem => {
            // Shares almost nothing with the other cases, so we deal with it and early return.
            match (
                eval_ctxt.eval_full_int(left, ctxt),
                eval_ctxt.eval_full_int(right, ctxt),
            ) {
                (Some(FullInt::S(lv)), Some(FullInt::S(rv))) if lv.unsigned_abs() < rv.unsigned_abs() => {
                    suggest_simplification(cx, expr, left);
                },
                (Some(FullInt::U(lv)), Some(FullInt::U(rv))) if lv < rv => suggest_simplification(cx, expr, left),
                _ => {},
            }
            return;
        },
        _ => return,
    };

    let right_ty = cx.typeck_results().expr_ty(right).peel_refs();
    if matches!(right_ty.kind(), ty::Int(_) | ty::Uint(_) | ty::Bool)
        && let left_ty = cx.typeck_results().expr_ty(left).peel_refs()
        && matches!(left_ty.kind(), ty::Int(_) | ty::Uint(_) | ty::Bool)
        // Exclude case where the left or right side is associated function call whose return type is only determined by
        // the other side.
        && (!is_assoc_fn_without_type_instance(cx, left) && !is_assoc_fn_without_type_instance(cx, right)
            || is_expr_used_with_type_annotation(cx, expr))
    {
        if let Some(right_eval) = eval_ctxt.eval_local(right, ctxt)
            && is_redundant(cx, right_eval, identity_bit_repr, right_ty)
        {
            // `1 << 0` is a common pattern in bit manipulation code.
            //
            // Because `Shl` is not commutative, we assume here that `neutral_candidate`
            // comes from the right side.
            if op == BinOpKind::Shl
                && matches!(
                    eval_ctxt.eval_local(left, ctxt).map(Constant::peel_refs),
                    Some(Constant::Int(1))
                )
            {
                return;
            }
            suggest_simplification(cx, expr, left);
        } else if is_commutative
            && let Some(left_eval) = eval_ctxt.eval_local(left, ctxt)
            && is_redundant(cx, left_eval, identity_bit_repr, left_ty)
        {
            suggest_simplification(cx, expr, right);
        }
    }
}

/// The bit representation of a constant that is an identity of a [`BinOpKind`].
#[derive(Copy, Clone)]
enum Identity {
    /// `0` for integers, `false` for bools.
    Zero,
    /// `1` for integers, `true` for bools.
    One,
    /// `0b11...1` for integers, `true` for bools.
    BitwiseAllOnes,
}
fn suggest_simplification<'tcx>(cx: &LateContext<'tcx>, expr: &'tcx Expr<'_>, side: &Expr<'_>) {
    // We need to know whether a ref is coerced to a value
    // if a ref is coerced, then the suggested lint must deref it
    // e.g. `let _: i32 = x+0` with `x: &i32` should be replaced with `let _: i32 = *x`.
    // we do this by checking the _kind_ of the type of the expression
    // if it's a ref, we then check whether it is erased, and that's it.
    let peeled = peel_hir_expr_refs(side).0;
    let is_coerced = match cx.typeck_results().expr_ty(peeled).kind() {
        ty::Ref(r, ..) => r.is_erased(),
        _ => false,
    };
    let needs_paren = needs_parenthesis(cx, expr, side);
    let span = expr.span;
    let arg = peeled.span;
    let mut applicability = Applicability::MachineApplicable;
    let expr_snippet = snippet_with_applicability(cx, arg, "..", &mut applicability);
    let expr_snippet = if is_coerced {
        format!("*{expr_snippet}")
    } else {
        expr_snippet.into_owned()
    };
    let suggestion = if needs_paren {
        format!("({expr_snippet})")
    } else {
        expr_snippet
    };
    span_lint_and_sugg(
        cx,
        IDENTITY_OP,
        span,
        "this operation has no effect",
        "consider reducing it to",
        suggestion,
        applicability,
    );
}

/// Checks if a [`Constant`] matches the [`IdentityBitRepr`].
fn is_redundant(cx: &LateContext<'_>, candidate: Constant, identity_bit_repr: Identity, ty: Ty<'_>) -> bool {
    let candidate = candidate.peel_refs();
    match identity_bit_repr {
        Identity::Zero => matches!(candidate, Constant::Int(0) | Constant::Bool(false)),
        Identity::One => matches!(candidate, Constant::Int(1) | Constant::Bool(true)),
        Identity::BitwiseAllOnes => match (candidate, ty.kind()) {
            (Constant::Bool(true), _) => true,
            (Constant::Int(value), ty::Int(signed)) => value == unsext(cx.tcx, -1_i128, signed),
            (Constant::Int(value), ty::Uint(unsigned)) => value == clip(cx.tcx, !0, unsigned),
            _ => false,
        },
    }
}

/// Checks if a binary expression needs parenthesis when reduced to just its
/// right or left child.
///
/// e.g. `-(x + y + 0)` cannot be reduced to `-x + y`, as the behavior changes silently.
/// e.g. `1u64 + ((x + y + 0i32) as u64)` cannot be reduced to `1u64 + x + y as u64`, since
/// the cast expression will not apply to the same expression.
/// e.g. `0 + if b { 1 } else { 2 } + if b { 3 } else { 4 }` cannot be reduced
/// to `if b { 1 } else { 2 } + if b { 3 } else { 4 }` where the `if` could be
/// interpreted as a statement. The same behavior happens for `match`, `loop`,
/// and blocks.
/// e.g. `2 * (0 + { a })` can be reduced to `2 * { a }` without the need for parenthesis,
/// but `1 * ({ a } + 4)` cannot be reduced to `{ a } + 4`, as a block at the start of a line
/// will be interpreted as a statement instead of an expression.
///
/// See #8724, #13470
fn needs_parenthesis(cx: &LateContext<'_>, binary: &Expr<'_>, child: &Expr<'_>) -> bool {
    match child.kind {
        ExprKind::Binary(_, lhs, _) | ExprKind::Cast(lhs, _) => {
            if let Some((_, parent)) = cx.tcx.hir_parent_iter(binary.hir_id).next() {
                match parent {
                    Node::Expr(_) => return true,
                    Node::Block(_) | Node::Stmt(_) => {
                        // ensure we're checking against the leftmost expression of `child`
                        //
                        // ~~~~~~~~~~~ `binary`
                        //     ~~~ `lhs`
                        // 0 + {4} * 2
                        //     ~~~~~~~ `child`
                        return needs_parenthesis(cx, binary, lhs);
                    },
                    _ => return false,
                }
            }
        },
        ExprKind::If(..) | ExprKind::Match(..) | ExprKind::Block(..) | ExprKind::Loop(..) => {
            // Add parenthesis if the closest ancestor node that is not an expression is a block or statement.
            // This would mean that the rustfix suggestion will appear at the start of a line, which causes
            // these expressions to be interpreted as statements if they do not have parenthesis.
            let mut prev_id = binary.hir_id;
            for (_, parent) in cx.tcx.hir_parent_iter(binary.hir_id) {
                if let Node::Expr(expr) = parent
                    && let ExprKind::Binary(_, lhs, _) | ExprKind::Cast(lhs, _) | ExprKind::Unary(_, lhs) = expr.kind
                    && lhs.hir_id == prev_id
                {
                    // Keep going until we find a node that encompasses left of `binary`
                    prev_id = expr.hir_id;
                    continue;
                }

                match parent {
                    Node::Block(_) | Node::Stmt(_) => return true,
                    _ => return false,
                };
            }
        },
        _ => {
            return false;
        },
    }
    true
}

fn is_expr_used_with_type_annotation<'tcx>(cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) -> bool {
    match get_expr_use_site(cx.tcx, cx.typeck_results(), expr.span.ctxt(), expr).use_node(cx) {
        ExprUseNode::LetStmt(letstmt) => letstmt.ty.is_some(),
        ExprUseNode::Return(_) => true,
        _ => false,
    }
}

/// Check if the expression is an associated function without a type instance.
/// Example:
/// ```
/// trait Def {
///     fn def() -> Self;
/// }
/// impl Def for usize {
///     fn def() -> Self {
///         0
///     }
/// }
/// fn test() {
///     // Both calls can only have their kind deduced from the lhs.
///     let _ = 0usize + &Def::def();
///     let _ = 0usize + &Default::default();
/// }
/// ```
fn is_assoc_fn_without_type_instance<'tcx>(cx: &LateContext<'tcx>, expr: &Expr<'tcx>) -> bool {
    if let ExprKind::Call(func, _) = peel_hir_expr_refs(expr).0.kind
        && let ExprKind::Path(QPath::Resolved(
            None,
            Path {
                res: Res::Def(DefKind::AssocFn, def_id),
                ..
            },
        )) = func.kind
        && let output_ty = cx
            .tcx
            .fn_sig(*def_id)
            .instantiate_identity()
            .skip_norm_wip()
            .skip_binder()
            .output()
        && let ty::Param(ty::ParamTy {
            name: kw::SelfUpper, ..
        }) = output_ty.kind()
    {
        return true;
    }
    false
}
