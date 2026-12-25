//! `cargo axiom explain`: a plain-language walk through a circuit.
//!
//! `inspect` shows the input layout; `explain` shows what the circuit
//! *asserts*: every constraint written out as infix arithmetic over the
//! named inputs, with what the backend will enforce for it. It reads only the
//! IR, so it works in every build.

use std::fmt::Write as _;

use serde_json::{Value, json};
use tpt_axiom_ir::{Constraint, ConstraintSystem, Expr, IntType, Visibility};

/// An index into the IR expression table (`tpt_axiom_ir::circuit::ExprId`).
type ExprId = usize;

/// Renders an expression as infix text over the variable names.
///
/// Ids outside the table render as `<missing eN>` rather than panicking, so
/// `explain` stays total even on a hand-built IR; callers validate first.
#[must_use]
pub fn expr_text(ir: &ConstraintSystem, id: ExprId) -> String {
    let binary = |l: ExprId, op: &str, r: ExprId| {
        format!("({} {op} {})", expr_text(ir, l), expr_text(ir, r))
    };
    match ir.exprs.get(id) {
        None => format!("<missing e{id}>"),
        Some(Expr::Const(value)) => value.to_string(),
        Some(Expr::Var(index)) => ir
            .variables
            .get(*index)
            .map_or_else(|| format!("<missing v{index}>"), |info| info.name.clone()),
        Some(Expr::Add(l, r)) => binary(*l, "+", *r),
        Some(Expr::Sub(l, r)) => binary(*l, "-", *r),
        Some(Expr::Mul(l, r)) => binary(*l, "*", *r),
        Some(Expr::Div(l, r)) => binary(*l, "/", *r),
        Some(Expr::Neg(e)) => format!("-{}", expr_text(ir, *e)),
    }
}

/// The constraint's relation as infix text and the kind used in JSON.
fn constraint_parts(ir: &ConstraintSystem, constraint: &Constraint) -> (String, &'static str) {
    match constraint {
        Constraint::Zero(e) => (format!("{} = 0", expr_text(ir, *e)), "zero"),
        Constraint::Equal(l, r) => (
            format!("{} = {}", expr_text(ir, *l), expr_text(ir, *r)),
            "equal",
        ),
        Constraint::NonNegative(e) => (
            format!("{} >= 0", expr_text(ir, *e)),
            "non_negative",
        ),
    }
}

/// What the backend enforces for a constraint of the given kind.
const fn enforcement(kind: &str) -> &'static str {
    match kind.as_bytes() {
        b"zero" => "the expression must vanish",
        b"equal" => "both sides must be equal",
        _ => "must be non-negative (range-checked by the backend)",
    }
}

/// `"u32"` / `"i64"` for a declared integer type.
fn type_name(int_type: IntType) -> String {
    format!(
        "{}{}",
        if int_type.signed { "i" } else { "u" },
        int_type.bits
    )
}

/// The human-readable explanation of a circuit.
#[must_use]
pub fn text(ir: &ConstraintSystem) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "circuit `{}`", ir.name);
    let _ = writeln!(out, "inputs:");
    let mut any_input = false;
    for variable in &ir.variables {
        // Free (solver-supplied) witnesses are not caller inputs; they are
        // listed separately below.
        if variable.aux.is_some() {
            continue;
        }
        any_input = true;
        let role = match variable.visibility {
            Visibility::Public => "public",
            Visibility::Secret => "secret",
        };
        let _ = writeln!(
            out,
            "  {:<8} {:<6} {}",
            variable.name,
            type_name(variable.int_type),
            role
        );
    }
    if !any_input {
        let _ = writeln!(out, "  (none)");
    }
    let free = ir.variables.iter().filter(|v| v.aux.is_some()).count();
    if free > 0 {
        let _ = writeln!(
            out,
            "free witnesses: {free} (chosen by the driver, not by the caller)"
        );
    }
    let _ = writeln!(out, "constraints:");
    if ir.constraints.is_empty() {
        let _ = writeln!(out, "  (none — every input is accepted)");
    }
    for (index, constraint) in ir.constraints.iter().enumerate() {
        let (relation, kind) = constraint_parts(ir, constraint);
        let _ = writeln!(out, "  {:>3}. {relation}", index + 1);
        let _ = writeln!(out, "       {}", enforcement(kind));
    }
    out
}

/// The same explanation as JSON, for tooling.
#[must_use]
pub fn json(ir: &ConstraintSystem) -> Value {
    let inputs: Vec<Value> = ir
        .variables
        .iter()
        .filter(|v| v.aux.is_none())
        .map(|v| {
            json!({
                "name": v.name,
                "type": type_name(v.int_type),
                "visibility": match v.visibility {
                    Visibility::Public => "public",
                    Visibility::Secret => "secret",
                },
            })
        })
        .collect();
    let constraints: Vec<Value> = ir
        .constraints
        .iter()
        .map(|c| {
            let (relation, kind) = constraint_parts(ir, c);
            json!({ "kind": kind, "relation": relation, "enforces": enforcement(kind) })
        })
        .collect();
    json!({
        "circuit": ir.name,
        "inputs": inputs,
        "free_witnesses": ir.variables.iter().filter(|v| v.aux.is_some()).count(),
        "constraints": constraints,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_axiom_ir::ConstraintSystemBuilder;

    #[test]
    fn explains_a_small_circuit_in_infix() {
        let mut b = ConstraintSystemBuilder::new("transfer");
        let sender = b.public_input_typed("sender", IntType::U64);
        let amount = b.secret_input_typed("amount", IntType::U64);
        let diff = b.sub(sender, amount);
        b.constrain_non_negative(diff);
        let ir = b.build();
        let out = text(&ir);
        assert!(out.contains("circuit `transfer`"), "{out}");
        assert!(out.contains("sender"), "{out}");
        assert!(out.contains("(sender - amount) >= 0"), "{out}");
        assert!(out.contains("range-checked"), "{out}");
        let value = json(&ir);
        assert_eq!(value["constraints"][0]["kind"], "non_negative");
        assert_eq!(value["inputs"][1]["visibility"], "secret");
    }

    #[test]
    fn missing_ids_render_without_panicking() {
        let ir = ConstraintSystem::default();
        assert_eq!(expr_text(&ir, 7), "<missing e7>");
    }
}
