// SPDX-License-Identifier: MPL-2.0
// Copyright (c) Jonathan D.A. Jewell <j.d.a.jewell@open.ac.uk>
// SPDX-FileCopyrightText: 2026 Jonathan D.A. Jewell <j.d.a.jewell@open.ac.uk>

//! Currency-dimension and FX conversion checker.
//!
//! Enforces dimensional discipline across monetary expressions:
//!
//! 1. **Transfers (`transfer A → B`):**
//!    - Source and destination accounts must be denominated in the same currency.
//!      Mixing currencies without an explicit `convert` is an error.
//!    - The transfer amount — whether a literal (`100.00 GBP`), a `balance(acc)`
//!      reference, or a `fraction(r, acc)` reference — must be denominated in
//!      the same currency as the source account.
//! 2. **FX conversions (`convert amount via rate into dest`):**
//!    - The source amount currency must match `rate.from`.
//!    - The destination account currency must match `rate.to`.
//! 3. **Fractions (`fraction(ratio, acc)`):**
//!    - `ratio` must parse as a finite decimal in `[0, 1]`.
//!
//! Accounts and FX rates that cannot be resolved (caught by `cross_ref`) are
//! silently skipped here to avoid duplicate errors.

use oikos_syntax::{
    expr::{Expr, MoneyExpr},
    span::Span,
    Model,
};

use crate::{error::CheckError, resolve::SymbolTable};

/// Run currency, FX, and fraction-bound checks on all body expressions.
pub fn check(model: &Model, symbols: &SymbolTable<'_>) -> Vec<CheckError> {
    let mut errors: Vec<CheckError> = Vec::new();

    for expr in &model.body {
        match expr {
            Expr::Transfer(t) => {
                check_fraction_bounds(&t.amount, &mut errors);

                let from_decl = symbols.account(t.from.name.as_str());
                let to_decl = symbols.account(t.to.name.as_str());

                // Rule 1: source and destination currencies must match.
                if let (Some(from), Some(to)) = (from_decl, to_decl) {
                    if from.currency.code != to.currency.code {
                        errors.push(CheckError::TransferCurrencyMismatch {
                            from_account: t.from.name.to_string(),
                            to_account: t.to.name.to_string(),
                            from_currency: from.currency.code.to_string(),
                            to_currency: to.currency.code.to_string(),
                            span: t.span,
                        });
                    }
                }

                // Rule 2: amount currency (literal, balance, or fraction) must match source account.
                if let Some(from) = from_decl {
                    if let Some((amount_ccy, amount_span)) = money_expr_currency(&t.amount, symbols)
                    {
                        if amount_ccy != from.currency.code.as_str() {
                            errors.push(CheckError::AmountCurrencyMismatch {
                                account: t.from.name.to_string(),
                                account_currency: from.currency.code.to_string(),
                                amount_currency: amount_ccy.to_owned(),
                                span: amount_span,
                            });
                        }
                    }
                }
            }

            Expr::FxConversion(fx) => {
                check_fraction_bounds(&fx.amount, &mut errors);

                let Some(rate) = symbols.fx_rate(fx.rate_name.as_str()) else {
                    continue;
                };

                // Rule 3a: source amount currency must match rate.from.
                if let Some((amount_ccy, amount_span)) = money_expr_currency(&fx.amount, symbols) {
                    if amount_ccy != rate.from.code.as_str() {
                        errors.push(CheckError::FxSourceCurrencyMismatch {
                            rate: rate.name.to_string(),
                            expected_currency: rate.from.code.to_string(),
                            actual_currency: amount_ccy.to_owned(),
                            span: amount_span,
                        });
                    }
                }

                // Rule 3b: destination account currency must match rate.to.
                if let Some(dest) = symbols.account(fx.destination.name.as_str()) {
                    if dest.currency.code != rate.to.code {
                        errors.push(CheckError::FxDestinationCurrencyMismatch {
                            rate: rate.name.to_string(),
                            destination: fx.destination.name.to_string(),
                            expected_currency: rate.to.code.to_string(),
                            actual_currency: dest.currency.code.to_string(),
                            span: fx.destination.span,
                        });
                    }
                }
            }

            Expr::PeriodClose(_) => {}
        }
    }

    errors
}

/// Resolve the ISO 4217 currency code of a [`MoneyExpr`], if known.
fn money_expr_currency<'a>(
    expr: &'a MoneyExpr,
    symbols: &'a SymbolTable<'_>,
) -> Option<(&'a str, Span)> {
    match expr {
        MoneyExpr::Literal(lit) => Some((lit.currency.code.as_str(), lit.span)),
        MoneyExpr::Balance(aref) => symbols
            .account(aref.name.as_str())
            .map(|decl| (decl.currency.code.as_str(), aref.span)),
        MoneyExpr::Fraction { account, span, .. } => symbols
            .account(account.name.as_str())
            .map(|decl| (decl.currency.code.as_str(), *span)),
    }
}

/// Verify that a `fraction(ratio, account)` ratio lies in `[0, 1]`.
fn check_fraction_bounds(expr: &MoneyExpr, errors: &mut Vec<CheckError>) {
    if let MoneyExpr::Fraction { ratio, span, .. } = expr {
        let normalised = ratio.replace('_', "");
        let valid = normalised
            .parse::<f64>()
            .map(|v| v.is_finite() && (0.0..=1.0).contains(&v))
            .unwrap_or(false);
        if !valid {
            errors.push(CheckError::InvalidFraction {
                ratio: ratio.to_string(),
                span: *span,
            });
        }
    }
}
