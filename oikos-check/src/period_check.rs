// SPDX-License-Identifier: MPL-2.0
// SPDX-FileCopyrightText: 2027 Oikonomia Contributors

//! Temporal and stock-flow period-boundary checker.
//!
//! Enforces three SFC period-scoping rules:
//!
//! 1. Every declared `period` must have a start date (`from`) strictly
//!    preceding its end date (`to`).  ISO 8601 `YYYY-MM-DD` strings compare
//!    chronologically in lexicographical order.
//! 2. Every `close account from P1 into P2` expression must cross a genuine
//!    period boundary (`P1 != P2`).
//! 3. Only `Stock` accounts may be carried across period boundaries via
//!    `close`; `Flow` accounts measure quantities *within* a period and reset
//!    at period end.

use oikos_syntax::{account::AccountKind, expr::Expr, Model};

use crate::{error::CheckError, resolve::SymbolTable};

/// Run temporal and stock-flow period checks on a model.
pub fn check(model: &Model, symbols: &SymbolTable<'_>) -> Vec<CheckError> {
    let mut errors: Vec<CheckError> = Vec::new();

    // Rule 1: `from` date must strictly precede `to` date.
    for period in &model.periods {
        if period.from.as_str() >= period.to.as_str() {
            errors.push(CheckError::InvalidPeriodRange {
                period: period.name.to_string(),
                from: period.from.to_string(),
                to: period.to.to_string(),
                span: period.span,
            });
        }
    }

    // Rules 2 & 3: period close semantics.
    for expr in &model.body {
        let Expr::PeriodClose(c) = expr else {
            continue;
        };

        if c.from_period == c.to_period {
            errors.push(CheckError::SamePeriodClose {
                account: c.account.name.to_string(),
                period: c.from_period.to_string(),
                span: c.span,
            });
        }

        if let Some(decl) = symbols.account(c.account.name.as_str()) {
            if decl.kind == AccountKind::Flow {
                errors.push(CheckError::FlowAccountClosed {
                    account: c.account.name.to_string(),
                    span: c.account.span,
                });
            }
        }
    }

    errors
}
