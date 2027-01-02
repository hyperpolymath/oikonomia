// SPDX-License-Identifier: MPL-2.0
// Copyright (c) Jonathan D.A. Jewell <j.d.a.jewell@open.ac.uk>
// SPDX-FileCopyrightText: 2026 Jonathan D.A. Jewell <j.d.a.jewell@open.ac.uk>

//! Integration tests for currency-dimension checking.

mod fixtures;

use oikos_check::{check_model, CheckError};
use oikos_syntax::{
    account::{AccountDecl, AccountKind},
    dimension::{CurrencyCode, FxRate, MoneyLiteral},
    expr::{Expr, FxConversionExpr, MoneyExpr, TransferExpr},
    sector::AccountRef,
    span::Span,
};
fn currency(code: &str) -> CurrencyCode {
    CurrencyCode {
        code: code.into(),
        span: Span::SYNTHETIC,
    }
}

fn account(name: &str, ccy: &str) -> AccountDecl {
    AccountDecl {
        name: name.into(),
        kind: AccountKind::Stock,
        currency: currency(ccy),
        description: None,
        span: Span::SYNTHETIC,
    }
}

fn aref(name: &str) -> AccountRef {
    AccountRef {
        name: name.into(),
        span: Span::SYNTHETIC,
    }
}

fn literal(amount: &str, ccy: &str) -> MoneyExpr {
    MoneyExpr::Literal(MoneyLiteral {
        amount: amount.into(),
        currency: currency(ccy),
        span: Span::SYNTHETIC,
    })
}

fn transfer(from: &str, to: &str, amount: MoneyExpr) -> Expr {
    Expr::Transfer(TransferExpr {
        from: aref(from),
        to: aref(to),
        amount,
        description: None,
        span: Span::SYNTHETIC,
    })
}

// ── Matching currencies pass ──────────────────────────────────────────────────

#[test]
fn same_currency_transfer_passes() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![account("wages", "GBP"), account("deposits", "GBP")];
    model.body = vec![transfer("wages", "deposits", literal("100.00", "GBP"))];
    assert!(check_model(&model).is_ok());
}

// ── Mismatched account currencies ────────────────────────────────────────────

#[test]
fn mismatched_account_currencies_reported() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![account("gbp_account", "GBP"), account("usd_account", "USD")];
    model.body = vec![transfer(
        "gbp_account",
        "usd_account",
        literal("100.00", "GBP"),
    )];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::TransferCurrencyMismatch {
            from_account, to_account, from_currency, to_currency, ..
        }
        if from_account == "gbp_account"
            && to_account == "usd_account"
            && from_currency == "GBP"
            && to_currency == "USD"
    )));
}

// ── Mismatched amount currency ────────────────────────────────────────────────

#[test]
fn amount_currency_mismatch_reported() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    // Both accounts are GBP but the amount is denominated in USD
    model.accounts = vec![account("wages", "GBP"), account("deposits", "GBP")];
    model.body = vec![transfer("wages", "deposits", literal("100.00", "USD"))];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::AmountCurrencyMismatch {
            account, account_currency, amount_currency, ..
        }
        if account == "wages"
            && account_currency == "GBP"
            && amount_currency == "USD"
    )));
}

// ── Both errors reported independently ───────────────────────────────────────

#[test]
fn account_mismatch_and_amount_mismatch_both_reported() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    // Different account currencies AND wrong amount currency
    model.accounts = vec![account("gbp_acc", "GBP"), account("usd_acc", "USD")];
    model.body = vec![transfer("gbp_acc", "usd_acc", literal("100.00", "EUR"))];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    // TransferCurrencyMismatch (GBP vs USD)
    assert!(errors
        .iter()
        .any(|e| matches!(e, CheckError::TransferCurrencyMismatch { .. })));
    // AmountCurrencyMismatch (EUR vs GBP)
    assert!(errors
        .iter()
        .any(|e| matches!(e, CheckError::AmountCurrencyMismatch { .. })));
}

// ── Balance and Fraction money expressions ───────────────────────────────────

#[test]
fn balance_amount_matching_currency_passes() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![account("wages", "GBP"), account("deposits", "GBP")];
    model.body = vec![transfer(
        "wages",
        "deposits",
        MoneyExpr::Balance(aref("wages")),
    )];
    assert!(check_model(&model).is_ok());
}

#[test]
fn balance_amount_mismatched_currency_reported() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![
        account("wages", "GBP"),
        account("deposits", "GBP"),
        account("usd_pool", "USD"),
    ];
    model.body = vec![transfer(
        "wages",
        "deposits",
        MoneyExpr::Balance(aref("usd_pool")),
    )];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::AmountCurrencyMismatch {
            account, account_currency, amount_currency, ..
        }
        if account == "wages"
            && account_currency == "GBP"
            && amount_currency == "USD"
    )));
}

#[test]
fn fraction_amount_matching_currency_and_valid_bounds_passes() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![account("wages", "GBP"), account("taxes", "GBP")];
    model.body = vec![
        transfer(
            "wages",
            "taxes",
            MoneyExpr::Fraction {
                ratio: "0.20".into(),
                account: aref("wages"),
                span: Span::SYNTHETIC,
            },
        ),
        transfer(
            "wages",
            "taxes",
            MoneyExpr::Fraction {
                ratio: "0".into(),
                account: aref("wages"),
                span: Span::SYNTHETIC,
            },
        ),
        transfer(
            "wages",
            "taxes",
            MoneyExpr::Fraction {
                ratio: "1.0".into(),
                account: aref("wages"),
                span: Span::SYNTHETIC,
            },
        ),
    ];
    assert!(check_model(&model).is_ok());
}

#[test]
fn fraction_amount_mismatched_currency_reported() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![
        account("wages", "GBP"),
        account("taxes", "GBP"),
        account("eur_wages", "EUR"),
    ];
    model.body = vec![transfer(
        "wages",
        "taxes",
        MoneyExpr::Fraction {
            ratio: "0.20".into(),
            account: aref("eur_wages"),
            span: Span::SYNTHETIC,
        },
    )];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::AmountCurrencyMismatch {
            account, account_currency, amount_currency, ..
        }
        if account == "wages"
            && account_currency == "GBP"
            && amount_currency == "EUR"
    )));
}

#[test]
fn fraction_ratio_out_of_bounds_reported() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![account("wages", "GBP"), account("taxes", "GBP")];
    model.body = vec![transfer(
        "wages",
        "taxes",
        MoneyExpr::Fraction {
            ratio: "1.25".into(),
            account: aref("wages"),
            span: Span::SYNTHETIC,
        },
    )];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::InvalidFraction { ratio, .. } if ratio == "1.25"
    )));
}

// ── FX conversions ────────────────────────────────────────────────────────────

fn fx_rate(name: &str, from: &str, to: &str) -> FxRate {
    FxRate {
        name: name.into(),
        from: currency(from),
        to: currency(to),
        rate: "1.2650".into(),
        on: "2025-12-31".into(),
        span: Span::SYNTHETIC,
    }
}

fn convert(amount: MoneyExpr, rate_name: &str, destination: &str) -> Expr {
    Expr::FxConversion(FxConversionExpr {
        amount,
        rate_name: rate_name.into(),
        destination: aref(destination),
        span: Span::SYNTHETIC,
    })
}

#[test]
fn fx_conversion_matching_currencies_passes() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![account("gbp_reserve", "GBP"), account("usd_reserve", "USD")];
    model.fx_rates = vec![fx_rate("GBP_USD", "GBP", "USD")];
    model.body = vec![
        convert(literal("1_000.00", "GBP"), "GBP_USD", "usd_reserve"),
        convert(
            MoneyExpr::Balance(aref("gbp_reserve")),
            "GBP_USD",
            "usd_reserve",
        ),
    ];
    assert!(check_model(&model).is_ok());
}

#[test]
fn fx_conversion_source_currency_mismatch_reported() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![account("usd_reserve", "USD")];
    model.fx_rates = vec![fx_rate("GBP_USD", "GBP", "USD")];
    model.body = vec![convert(
        literal("1_000.00", "EUR"),
        "GBP_USD",
        "usd_reserve",
    )];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::FxSourceCurrencyMismatch {
            rate, expected_currency, actual_currency, ..
        }
        if rate == "GBP_USD" && expected_currency == "GBP" && actual_currency == "EUR"
    )));
}

#[test]
fn fx_conversion_destination_currency_mismatch_reported() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![account("eur_reserve", "EUR")];
    model.fx_rates = vec![fx_rate("GBP_USD", "GBP", "USD")];
    model.body = vec![convert(
        literal("1_000.00", "GBP"),
        "GBP_USD",
        "eur_reserve",
    )];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::FxDestinationCurrencyMismatch {
            rate, destination, expected_currency, actual_currency, ..
        }
        if rate == "GBP_USD"
            && destination == "eur_reserve"
            && expected_currency == "USD"
            && actual_currency == "EUR"
    )));
}

#[test]
fn fx_conversion_source_and_destination_mismatches_both_reported() {
    use fixtures::model_godley;
    let mut model = model_godley(vec![], vec![], vec![]);
    model.accounts = vec![account("eur_reserve", "EUR")];
    model.fx_rates = vec![fx_rate("GBP_USD", "GBP", "USD")];
    model.body = vec![convert(
        literal("1_000.00", "JPY"),
        "GBP_USD",
        "eur_reserve",
    )];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors
        .iter()
        .any(|e| matches!(e, CheckError::FxSourceCurrencyMismatch { .. })));
    assert!(errors
        .iter()
        .any(|e| matches!(e, CheckError::FxDestinationCurrencyMismatch { .. })));
}
