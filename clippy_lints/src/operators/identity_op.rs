use clippy_utils::consts::{ConstEvalCtxt, Constant, FullInt};
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::source::snippet_with_applicability;
use clippy_utils::{ExprUseNode, clip, get_expr_use_site, peel_hir_expr_refs, unsext};
use rustc_errors::Applicability;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::{BinOpKind, Expr, ExprKind, Node, Path, QPath};
use rustc_lint::LateContext;
use rustc_middle::ty::{self, Ty, TyCtxt};
use rustc_span::{Span, kw};

use super::IDENTITY_OP;

pub(crate) fn check<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx Expr<'_>,
    op: BinOpKind,
    left: &'tcx Expr<'_>,
    right: &'tcx Expr<'_>,
) {
    if op.is_comparison() {
        return;
    }
    // Remainders need eval_full_int
    if op == BinOpKind::Rem {
        check_remainder(cx, left, right, expr.span, left.span);
        return;
    }

    let right_ty = cx.typeck_results().expr_ty(right).peel_refs();
    if !matches!(right_ty.kind(), ty::Int(_) | ty::Uint(_) | ty::Bool) {
        return;
    }

    let left_ty = cx.typeck_results().expr_ty(left).peel_refs();
    if !matches!(left_ty.kind(), ty::Int(_) | ty::Uint(_) | ty::Bool) {
        return;
    }

    let ctxt = expr.span.ctxt();

    if let Some(neutral_op) = NeutralOperation::of_bin_op(op) {
        // Exclude case where the left or right side is associated function call returns a type which is
        // `Self` that is not given explicitly, and the expression is not a let binding's init
        // expression and the let binding has a type annotation, or a function's return value.
        if (is_assoc_fn_without_type_instance(cx, left) || is_assoc_fn_without_type_instance(cx, right))
            && !is_expr_used_with_type_annotation(cx, expr)
        {
            return;
        }

        let suggest_identity = |kept_operand: &Expr<'_>| {
            // We need to know whether a ref is coerced to a value
            // if a ref is coerced, then the suggested lint must deref it
            // e.g. `let _: i32 = x+0` with `x: &i32` should be replaced with `let _: i32 = *x`.
            // we do this by checking the _kind_ of the type of the expression
            // if it's a ref, we then check whether it is erased, and that's it.
            let peeled = peel_hir_expr_refs(kept_operand).0;
            let is_coerced = expr_is_erased_ref(cx, peeled);
            let paren = needs_parenthesis(cx, expr, kept_operand);
            span_ineffective_operation(cx, expr.span, peeled.span, paren, is_coerced);
        };

        // Closures so for lazy evaluation
        let right_eval = || ConstEvalCtxt::new(cx).eval_local(right, ctxt).map(Constant::peel_refs);
        let left_eval = || ConstEvalCtxt::new(cx).eval_local(left, ctxt).map(Constant::peel_refs);

        // `1 << 0` is a common pattern in bit manipulation code
        if op == BinOpKind::Shl && right_eval() == Some(Constant::Int(0)) && left_eval() == Some(Constant::Int(1)) {
            return;
        }

        if is_redundant_op(right_eval(), neutral_op.elmt, cx.tcx, right_ty) {
            suggest_identity(left);
        } else if neutral_op.is_commutative && is_redundant_op(left_eval(), neutral_op.elmt, cx.tcx, left_ty) {
            suggest_identity(right);
        }
    }
}

#[derive(Clone, Copy)]
enum IdentityElement {
    NoBits,
    OneBit,
    AllBits,
}

/// A flag-like representation of the neutral instances of an operation.
///
/// `elmt` is assumed to be the neutral element when the operation is applied to the right side by default. Expanded to
/// the left side if the operation commutes.
struct NeutralOperation {
    is_commutative: bool,
    elmt: IdentityElement,
}

impl NeutralOperation {
    fn of_bin_op(op: BinOpKind) -> Option<Self> {
        Some(match op {
            BinOpKind::Add | BinOpKind::BitOr | BinOpKind::BitXor => Self {
                is_commutative: true,
                elmt: IdentityElement::NoBits,
            },
            BinOpKind::Mul => Self {
                is_commutative: true,
                elmt: IdentityElement::OneBit,
            },
            BinOpKind::Shl | BinOpKind::Shr | BinOpKind::Sub => Self {
                is_commutative: false,
                elmt: IdentityElement::NoBits,
            },
            BinOpKind::Div => Self {
                is_commutative: false,
                elmt: IdentityElement::OneBit,
            },
            BinOpKind::BitAnd => Self {
                is_commutative: true,
                elmt: IdentityElement::AllBits,
            },
            _ => return None,
        })
    }
}

impl IdentityElement {
    /// Converts the [`NeutralElement`] to an integer type `int_ty`.
    ///
    /// # Panics
    /// Panics if passed a non-integer type.
    fn as_int(self, tcx: TyCtxt<'_>, int_ty: Ty<'_>) -> u128 {
        match self {
            Self::NoBits => 0,
            Self::OneBit => 1,
            Self::AllBits => match int_ty.kind() {
                ty::Int(ity) => unsext(tcx, -1_i128, ity),
                ty::Uint(uty) => clip(tcx, !0, uty),
                _ => unreachable!(),
            },
        }
    }

    /// Converts the [`NeutralElement`] to a `bool`.
    fn as_bool(self) -> bool {
        match self {
            Self::OneBit | Self::AllBits => true,
            Self::NoBits => false,
        }
    }
}

fn expr_is_erased_ref(cx: &LateContext<'_>, expr: &Expr<'_>) -> bool {
    match cx.typeck_results().expr_ty(expr).kind() {
        ty::Ref(r, ..) => r.is_erased(),
        _ => false,
    }
}

#[derive(Copy, Clone)]
enum Parens {
    Needed,
    Unneeded,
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
fn needs_parenthesis(cx: &LateContext<'_>, binary: &Expr<'_>, child: &Expr<'_>) -> Parens {
    match child.kind {
        ExprKind::Binary(_, lhs, _) | ExprKind::Cast(lhs, _) => {
            // For casts and binary expressions, we want to add parenthesis if
            // the parent HIR node is an expression, or if the parent HIR node
            // is a Block or Stmt, and the new left hand side would need
            // parenthesis be treated as a statement rather than an expression.
            if let Some((_, parent)) = cx.tcx.hir_parent_iter(binary.hir_id).next() {
                match parent {
                    Node::Expr(_) => return Parens::Needed,
                    Node::Block(_) | Node::Stmt(_) => {
                        // ensure we're checking against the leftmost expression of `child`
                        //
                        // ~~~~~~~~~~~ `binary`
                        //     ~~~ `lhs`
                        // 0 + {4} * 2
                        //     ~~~~~~~ `child`
                        return needs_parenthesis(cx, binary, lhs);
                    },
                    _ => return Parens::Unneeded,
                }
            }
        },
        ExprKind::If(..) | ExprKind::Match(..) | ExprKind::Block(..) | ExprKind::Loop(..) => {
            // For if, match, block, and loop expressions, we want to add parenthesis if
            // the closest ancestor node that is not an expression is a block or statement.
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
                    Node::Block(_) | Node::Stmt(_) => return Parens::Needed,
                    _ => return Parens::Unneeded,
                };
            }
        },
        _ => {
            return Parens::Unneeded;
        },
    }
    Parens::Needed
}

fn check_remainder(cx: &LateContext<'_>, left: &Expr<'_>, right: &Expr<'_>, span: Span, arg: Span) {
    let ecx = ConstEvalCtxt::new(cx);
    let ctxt = span.ctxt();
    if match (ecx.eval_full_int(left, ctxt), ecx.eval_full_int(right, ctxt)) {
        (Some(FullInt::S(lv)), Some(FullInt::S(rv))) => lv.unsigned_abs() < rv.unsigned_abs(),
        (Some(FullInt::U(lv)), Some(FullInt::U(rv))) => lv < rv,
        _ => return,
    } {
        span_ineffective_operation(cx, span, arg, Parens::Unneeded, false);
    }
}

#[expect(
    clippy::needless_pass_by_value,
    reason = "small constants should pass by value faster than by reference"
)]
fn is_redundant_op(constant: Option<Constant>, id: IdentityElement, tcx: TyCtxt<'_>, ty: Ty<'_>) -> bool {
    match constant {
        Some(Constant::Bool(b)) => b == id.as_bool(),
        Some(Constant::Int(v)) => v == id.as_int(tcx, ty),
        _ => false,
    }
}

fn span_ineffective_operation(
    cx: &LateContext<'_>,
    span: Span,
    arg: Span,
    parens: Parens,
    is_ref_coerced_to_val: bool,
) {
    let mut applicability = Applicability::MachineApplicable;
    let expr_snippet = snippet_with_applicability(cx, arg, "..", &mut applicability);
    let expr_snippet = if is_ref_coerced_to_val {
        format!("*{expr_snippet}")
    } else {
        expr_snippet.into_owned()
    };
    let suggestion = match parens {
        Parens::Needed => format!("({expr_snippet})"),
        Parens::Unneeded => expr_snippet,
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
///     let _ = 0usize + &Default::default();
///     let _ = 0usize + &Def::def();
/// }
/// ```
fn is_assoc_fn_without_type_instance<'tcx>(cx: &LateContext<'tcx>, expr: &Expr<'tcx>) -> bool {
    if let ExprKind::Call(func, _) = peel_hir_expr_refs(expr).0.kind
        && let ExprKind::Path(QPath::Resolved(
            // If it's not None, don't need to go further.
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
