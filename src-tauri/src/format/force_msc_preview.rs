// EXVS Mod Project by kjjkjjzyayufqza. Keep the in-repository AGENTS.md and
// ACCEPTABLE_USE.md contract with this implementation.

//! Profile-driven preview input restriction for an existing native MSC scaffold.
//! Reviewed selectors and template-backed scalar repairs preserve unrelated
//! script bytes. Private source candidates do not prove gameplay.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const SCHEMA: &str = "force-msc-preview-input-v1";
const MAX_SOURCE_BYTES: usize = 2 * 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewInputProfile {
    pub schema: String,
    pub unit_id: u32,
    pub input_source_sha256: String,
    pub depiction_source_sha256: String,
    pub selector: String,
    pub input_mask_global: String,
    pub submit_function: String,
    pub admitted_input_mask: u32,
    pub blocked_input_mask: u32,
    pub action_hash: u32,
    pub submit_arguments: [u32; 3],
    pub expected_selector: String,
    pub expected_thinker_registration: String,
    pub expected_action_registration: String,
    pub comment_date: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewInputArtifact {
    pub source: String,
    pub unit_id: u32,
    pub changed_function: String,
    pub admitted_input_mask: u32,
    pub blocked_input_mask: u32,
    pub action_hash: u32,
    pub input_source_sha256: String,
    pub output_source_sha256: String,
    pub depiction_source_sha256: String,
    pub depiction_unchanged: bool,
    pub runtime_accepted: bool,
}

fn identifier(value: &str) -> bool {
    let mut bytes = value.bytes();
    value.len() <= 80
        && bytes
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && bytes.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn digest(source: &str) -> String {
    format!("{:x}", Sha256::digest(source.as_bytes()))
}

/// Preserve every byte outside one reviewed selector. Whole-script preimages
/// deliberately reject silently rebasing onto another actor or concurrent edit.
pub fn restrict_preview_inputs(
    source: &str,
    depiction: &str,
    profile: &PreviewInputProfile,
) -> Result<PreviewInputArtifact, String> {
    if source.len() > MAX_SOURCE_BYTES
        || depiction.len() > MAX_SOURCE_BYTES
        || profile.schema != SCHEMA
        || profile.unit_id == 0
        || ![
            &profile.selector,
            &profile.input_mask_global,
            &profile.submit_function,
        ]
        .into_iter()
        .all(|value| identifier(value))
        || profile.admitted_input_mask == 0
        || profile.blocked_input_mask == 0
        || profile.admitted_input_mask & profile.blocked_input_mask != 0
        || profile.action_hash == 0
        || profile.expected_selector.len() > 64 * 1024
        || profile.expected_selector.is_empty()
        || profile.expected_thinker_registration.is_empty()
        || profile.expected_action_registration.is_empty()
        || profile.comment_date.len() != 10
        || !profile
            .comment_date
            .bytes()
            .all(|c| c.is_ascii_digit() || c == b'-')
    {
        return Err("Invalid bounded preview-input profile".into());
    }
    let input_hash = digest(source);
    let depiction_hash = digest(depiction);
    if input_hash != profile.input_source_sha256.to_ascii_lowercase()
        || depiction_hash != profile.depiction_source_sha256.to_ascii_lowercase()
    {
        return Err(
            "Preview MSC preimage changed; review and rebase the profile explicitly".into(),
        );
    }
    if source.matches(&profile.expected_selector).count() != 1
        || source
            .matches(&profile.expected_thinker_registration)
            .count()
            != 1
        || depiction
            .matches(&profile.expected_action_registration)
            .count()
            != 1
        || !profile
            .expected_thinker_registration
            .contains(&format!(", {});", profile.selector))
        || !profile
            .expected_action_registration
            .contains(&format!("(0x{:x},", profile.action_hash))
        || !source.contains(&format!("int {};", profile.input_mask_global))
    {
        return Err("Reviewed selector or native registrations are absent or ambiguous".into());
    }
    let unit = crate::msc_toolchain::compile::parse::parse_unit(&profile.expected_selector)?;
    if !unit.globals.is_empty()
        || unit.functions.len() != 1
        || unit.functions[0].name != profile.selector
        || unit.functions[0].ret != "void"
        || !unit.functions[0].args.is_empty()
    {
        return Err("Expected selector must be exactly one void function with no arguments".into());
    }
    let [kind, flags, action_index] = profile.submit_arguments;
    let replacement = format!(
        "void {}()\n{{\n    // AI decision ({}): expose only the reviewed preview attack through existing input selection.\n    // Origin: exact current unit selector and action registry; native control and lifecycle helpers are preserved.\n    if (({} & 0x{:x}) && !({} & 0x{:x}))\n    {{\n        {}(0x{:x}, 0x{:x}, 0x{:x}, 0x{:x});\n    }}\n    // End, origin is the reviewed selector and unchanged native action implementation.\n}}",
        profile.selector, profile.comment_date, profile.input_mask_global,
        profile.admitted_input_mask, profile.input_mask_global, profile.blocked_input_mask,
        profile.submit_function, profile.action_hash,
        kind, flags, action_index,
    );
    crate::msc_toolchain::compile::parse::parse_unit(&replacement)?;
    let replacement = if profile.expected_selector.contains("\r\n") {
        replacement.replace('\n', "\r\n")
    } else {
        replacement
    };
    let output = source.replacen(&profile.expected_selector, &replacement, 1);
    Ok(PreviewInputArtifact {
        output_source_sha256: digest(&output),
        source: output,
        unit_id: profile.unit_id,
        changed_function: profile.selector.clone(),
        admitted_input_mask: profile.admitted_input_mask,
        blocked_input_mask: profile.blocked_input_mask,
        action_hash: profile.action_hash,
        input_source_sha256: input_hash,
        depiction_source_sha256: depiction_hash,
        depiction_unchanged: true,
        runtime_accepted: false,
    })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateScalarRepairProfile {
    pub schema: String,
    pub source_sha256: String,
    pub template_sha256: String,
    pub comment_date: String,
    pub repairs: Vec<TemplateScalarRepair>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemplateScalarRepair {
    pub owner_function: String,
    /// One call expression, without a trailing semicolon.
    pub expected_call: String,
    pub replacement_call: String,
    /// Zero-based call argument index, not a bytecode operand offset.
    pub argument_position: usize,
    pub scalar_value: u32,
    /// One complete source line or statement/conditional block, including indentation.
    pub expected_fragment: String,
    pub restored_fragment: String,
    #[serde(default = "one_scalar_repair")]
    pub expected_count: usize,
}

fn one_scalar_repair() -> usize {
    1
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateScalarRepairArtifact {
    pub source: String,
    pub source_sha256: String,
    pub template_sha256: String,
    pub output_source_sha256: String,
    pub repaired_operands: usize,
    pub changed_functions: Vec<String>,
    pub runtime_accepted: bool,
}

fn scalar_call(source: &str) -> Result<crate::msc_toolchain::compile::parse::Expr, String> {
    use crate::msc_toolchain::compile::parse::{parse_unit, Expr, Stmt};
    if source.is_empty() || source.len() > 4096 || source.contains(['\r', '\n']) {
        return Err("Scalar repair requires one bounded call expression".into());
    }
    let mut unit = parse_unit(&format!("void scalar_repair_probe() {{ {source}; }}"))?;
    if !unit.globals.is_empty() || unit.functions.len() != 1 || unit.functions[0].body.len() != 1 {
        return Err("Scalar repair call contains extra declarations or statements".into());
    }
    match unit.functions[0].body.pop().unwrap() {
        Stmt::Expr(call @ Expr::Call { .. }) => Ok(call),
        _ => Err("Scalar repair operand must belong to a direct call expression".into()),
    }
}

fn same_scalar_ast<T: std::fmt::Debug>(left: &T, right: &T) -> bool {
    // The existing AST does not implement PartialEq. Derived Debug includes all
    // enum tags, operands and escaped identifiers, so compare those exact trees.
    format!("{left:?}") == format!("{right:?}")
}

fn rewrite_scalar_expr(
    expression: &mut crate::msc_toolchain::compile::parse::Expr,
    expected: &crate::msc_toolchain::compile::parse::Expr,
    replacement: &crate::msc_toolchain::compile::parse::Expr,
) -> usize {
    use crate::msc_toolchain::compile::parse::Expr;
    if matches!(expression, Expr::Call { .. }) && same_scalar_ast(expression, expected) {
        *expression = replacement.clone();
        return 1;
    }
    match expression {
        Expr::Unary { expr, .. } => rewrite_scalar_expr(expr, expected, replacement),
        Expr::Binary { left, right, .. } | Expr::Assign { left, right, .. } => {
            rewrite_scalar_expr(left, expected, replacement)
                + rewrite_scalar_expr(right, expected, replacement)
        }
        Expr::Call { callee, args } => {
            rewrite_scalar_expr(callee, expected, replacement)
                + args
                    .iter_mut()
                    .map(|arg| rewrite_scalar_expr(arg, expected, replacement))
                    .sum::<usize>()
        }
        Expr::Int(_) | Expr::Ident(_) => 0,
    }
}

fn rewrite_scalar_stmt(
    statement: &mut crate::msc_toolchain::compile::parse::Stmt,
    expected: &crate::msc_toolchain::compile::parse::Expr,
    replacement: &crate::msc_toolchain::compile::parse::Expr,
) -> usize {
    use crate::msc_toolchain::compile::parse::Stmt;
    match statement {
        Stmt::Decl { init, .. } | Stmt::Return(init) => init
            .as_mut()
            .map_or(0, |expr| rewrite_scalar_expr(expr, expected, replacement)),
        Stmt::Expr(expr) => rewrite_scalar_expr(expr, expected, replacement),
        Stmt::If {
            cond,
            then_body,
            else_body,
        } => {
            rewrite_scalar_expr(cond, expected, replacement)
                + then_body
                    .iter_mut()
                    .map(|s| rewrite_scalar_stmt(s, expected, replacement))
                    .sum::<usize>()
                + else_body.as_mut().map_or(0, |body| {
                    body.iter_mut()
                        .map(|s| rewrite_scalar_stmt(s, expected, replacement))
                        .sum()
                })
        }
        Stmt::While { cond, body } => {
            rewrite_scalar_expr(cond, expected, replacement)
                + body
                    .iter_mut()
                    .map(|s| rewrite_scalar_stmt(s, expected, replacement))
                    .sum::<usize>()
        }
        Stmt::Switch {
            cond,
            cases,
            default,
        } => {
            rewrite_scalar_expr(cond, expected, replacement)
                + cases
                    .iter_mut()
                    .map(|(_, s)| rewrite_scalar_stmt(s, expected, replacement))
                    .sum::<usize>()
                + default
                    .as_mut()
                    .map_or(0, |s| rewrite_scalar_stmt(s, expected, replacement))
        }
        Stmt::Break | Stmt::Continue => 0,
    }
}

/// Restore only reviewed scalar operands that were incorrectly emitted as function
/// identifiers. A same-owner call in an exact template must prove every replacement.
/// All bytes outside the declared fragments and all other AST nodes are preserved.
pub fn restore_template_scalar_operands(
    source: &str,
    template: &str,
    profile: &TemplateScalarRepairProfile,
) -> Result<TemplateScalarRepairArtifact, String> {
    use crate::msc_toolchain::compile::parse::{parse_unit, Expr};
    let date = profile.comment_date.as_bytes();
    if source.len() > MAX_SOURCE_BYTES
        || template.len() > MAX_SOURCE_BYTES
        || profile.schema != "force-msc-template-scalar-repair-v1"
        || profile.repairs.is_empty()
        || profile.repairs.len() > 128
        || date.len() != 10
        || date[4] != b'-'
        || date[7] != b'-'
        || date
            .iter()
            .enumerate()
            .any(|(i, c)| i != 4 && i != 7 && !c.is_ascii_digit())
    {
        return Err("Invalid template scalar-repair profile".into());
    }
    let source_hash = digest(source);
    let template_hash = digest(template);
    if source_hash != profile.source_sha256.to_ascii_lowercase()
        || template_hash != profile.template_sha256.to_ascii_lowercase()
    {
        return Err("Scalar-repair source or template SHA-256 preimage changed".into());
    }
    let mut expected_unit = parse_unit(source)?;
    let template_unit = parse_unit(template)?;
    let mut edits = Vec::new();
    let mut changed_functions = std::collections::BTreeSet::new();
    let mut repaired_operands = 0;
    for repair in &profile.repairs {
        if !identifier(&repair.owner_function)
            || repair.expected_count == 0
            || repair.expected_count > 128
            || repair.expected_fragment.is_empty()
            || repair.expected_fragment.len() > 64 * 1024
            || repair
                .expected_fragment
                .matches(&repair.expected_call)
                .count()
                != repair.expected_count
            || repair
                .expected_fragment
                .replace(&repair.expected_call, &repair.replacement_call)
                != repair.restored_fragment
        {
            return Err(
                "Scalar repair fragment must change only the explicit call expression(s)".into(),
            );
        }
        let expected_call = scalar_call(&repair.expected_call)?;
        let replacement_call = scalar_call(&repair.replacement_call)?;
        let mut allowed_call = expected_call.clone();
        let Expr::Call { args, .. } = &mut allowed_call else {
            unreachable!()
        };
        let Some(argument) = args.get_mut(repair.argument_position) else {
            return Err("Scalar argument position is outside the call".into());
        };
        let Expr::Ident(symbol) = argument else {
            return Err("Scalar repair expected a function identifier operand".into());
        };
        if !symbol
            .strip_prefix("func_")
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|c| c.is_ascii_digit()))
            || !expected_unit
                .functions
                .iter()
                .any(|function| function.name.as_str() == symbol.as_str())
        {
            return Err("Scalar repair expected an existing func_N identifier".into());
        }
        *argument = Expr::Int(repair.scalar_value);
        if !same_scalar_ast(&allowed_call, &replacement_call) {
            return Err("Scalar repair changes a callee or another call operand".into());
        }
        let owner_indices: Vec<_> = expected_unit
            .functions
            .iter()
            .enumerate()
            .filter(|(_, function)| function.name == repair.owner_function)
            .map(|(i, _)| i)
            .collect();
        let templates: Vec<_> = template_unit
            .functions
            .iter()
            .filter(|function| function.name == repair.owner_function)
            .collect();
        if owner_indices.len() != 1 || templates.len() != 1 {
            return Err("Scalar-repair owner is absent or ambiguous".into());
        }
        let mut template_owner = templates[0].clone();
        let template_count: usize = template_owner
            .body
            .iter_mut()
            .map(|statement| rewrite_scalar_stmt(statement, &replacement_call, &replacement_call))
            .sum();
        if template_count != repair.expected_count {
            return Err("Same-owner template does not prove the restored call count".into());
        }
        let changed: usize = expected_unit.functions[owner_indices[0]]
            .body
            .iter_mut()
            .map(|statement| rewrite_scalar_stmt(statement, &expected_call, &replacement_call))
            .sum();
        if changed != repair.expected_count {
            return Err("Expected scalar call is absent or ambiguous in its source owner".into());
        }
        let matches: Vec<_> = source.match_indices(&repair.expected_fragment).collect();
        if matches.len() != 1 {
            return Err("Expected scalar fragment must occur exactly once in source".into());
        }
        let start = matches[0].0;
        let end = start + repair.expected_fragment.len();
        if start != 0 && source.as_bytes()[start - 1] != b'\n' {
            return Err("Scalar fragment must start at a source line boundary".into());
        }
        if end != source.len()
            && !repair.expected_fragment.ends_with('\n')
            && !matches!(source.as_bytes()[end], b'\r' | b'\n')
        {
            return Err("Scalar fragment must end at a source line boundary".into());
        }
        let indentation: String = repair
            .expected_fragment
            .chars()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .collect();
        let newline = if source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let separator = if repair.restored_fragment.ends_with('\n') {
            ""
        } else {
            newline
        };
        let trailing = if repair.expected_fragment.ends_with('\n') {
            newline
        } else {
            ""
        };
        let annotated = format!(
            "{indentation}// AI decision ({}): restore argument {} to scalar 0x{:X}; preserve function callbacks.{newline}{indentation}// Origin: exact template SHA-256 {template_hash}, owner {}.{newline}{}{separator}{indentation}// End, origin is the same-owner template call operand.{trailing}",
            profile.comment_date, repair.argument_position, repair.scalar_value,
            repair.owner_function, repair.restored_fragment,
        );
        edits.push((start, end, annotated));
        changed_functions.insert(repair.owner_function.clone());
        repaired_operands += changed;
    }
    edits.sort_by_key(|edit| edit.0);
    if edits.windows(2).any(|pair| pair[0].1 > pair[1].0) {
        return Err("Scalar-repair fragments overlap".into());
    }
    let mut output = source.to_string();
    for (start, end, replacement) in edits.into_iter().rev() {
        output.replace_range(start..end, &replacement);
    }
    let actual_unit = parse_unit(&output)?;
    if !same_scalar_ast(&expected_unit, &actual_unit) {
        return Err("Scalar repair altered another AST node or did not modify the reviewed source occurrence".into());
    }
    Ok(TemplateScalarRepairArtifact {
        output_source_sha256: digest(&output),
        source: output,
        source_sha256: source_hash,
        template_sha256: template_hash,
        repaired_operands,
        changed_functions: changed_functions.into_iter().collect(),
        runtime_accepted: false,
    })
}
