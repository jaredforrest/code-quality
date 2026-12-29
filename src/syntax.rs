//! Tree-sitter node families shared across all supported grammars.
pub fn functions(kind: &str) -> bool {
    matches!(
        kind,
        "constructor_declaration"
            | "function_declaration"
            | "function_definition"
            | "function_expression"
            | "function_item"
            | "generator_function"
            | "generator_function_declaration"
            | "local_function_statement"
            | "method"
            | "method_declaration"
            | "method_definition"
            | "singleton_method"
    )
}
pub fn closures(kind: &str) -> bool {
    matches!(
        kind,
        "anonymous_function"
            | "arrow_function"
            | "closure_expression"
            | "func_literal"
            | "lambda"
            | "lambda_expression"
            | "lambda_literal"
    )
}
pub fn blocks(kind: &str) -> bool {
    matches!(
        kind,
        "catch_clause"
            | "conditional_expression"
            | "do_statement"
            | "do_while_statement"
            | "elif_clause"
            | "enhanced_for_statement"
            | "except_clause"
            | "for_each_statement"
            | "for_expression"
            | "for_in_statement"
            | "for_statement"
            | "foreach_statement"
            | "if_expression"
            | "if_modifier"
            | "if_statement"
            | "loop_expression"
            | "ternary_expression"
            | "until_statement"
            | "while_expression"
            | "while_modifier"
            | "while_statement"
    )
}
pub fn branches(kind: &str) -> bool {
    matches!(
        kind,
        "case_clause"
            | "case_item"
            | "case_statement"
            | "match_arm"
            | "switch_case"
            | "switch_default"
            | "switch_entry"
            | "switch_expression_arm"
            | "switch_label"
            | "switch_section"
            | "try_expression"
            | "when_entry"
    )
}
pub fn multi(kind: &str) -> bool {
    matches!(
        kind,
        "case"
            | "case_expression"
            | "match_expression"
            | "match_statement"
            | "switch_expression"
            | "switch_statement"
            | "when_expression"
    )
}
