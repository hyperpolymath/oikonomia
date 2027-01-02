// SPDX-License-Identifier: MPL-2.0
// SPDX-FileCopyrightText: 2027 Oikonomia Contributors

//! Integration tests for temporal and Stock/Flow period-boundary checking.

mod fixtures;

use oikos_check::{check_model, CheckError};
use oikos_syntax::{
    account::{AccountDecl, AccountKind},
    expr::{Expr, PeriodCloseExpr},
    period::{PeriodDecl, PeriodKind},
};

fn period(name: &str, from: &str, to: &str) -> PeriodDecl {
    PeriodDecl {
        name: name.into(),
        kind: PeriodKind::FiscalYear,
        from: from.into(),
        to: to.into(),
        parent: None,
        span: fixtures::s(),
    }
}

fn flow(name: &str) -> AccountDecl {
    AccountDecl {
        name: name.into(),
        kind: AccountKind::Flow,
        currency: fixtures::gbp(),
        description: None,
        span: fixtures::s(),
    }
}

fn close(account: &str, from_period: &str, to_period: &str) -> Expr {
    Expr::PeriodClose(PeriodCloseExpr {
        account: fixtures::account_ref(account),
        from_period: from_period.into(),
        to_period: to_period.into(),
        span: fixtures::s(),
    })
}

#[test]
fn valid_period_range_and_stock_close_passes() {
    let mut model = fixtures::model_godley(vec![], vec![], vec![]);
    model.active_period = "FY2025".into();
    model.periods = vec![
        period("FY2024", "2024-01-01", "2024-12-31"),
        period("FY2025", "2025-01-01", "2025-12-31"),
    ];
    model.accounts = vec![fixtures::stock("deposits")];
    model.body = vec![close("deposits", "FY2024", "FY2025")];

    assert!(check_model(&model).is_ok());
}

#[test]
fn reversed_period_dates_reported() {
    let mut model = fixtures::model_godley(vec![], vec![], vec![]);
    model.active_period = "FY2025".into();
    model.periods = vec![period("FY2025", "2025-12-31", "2025-01-01")];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::InvalidPeriodRange { period, from, to, .. }
        if period == "FY2025" && from == "2025-12-31" && to == "2025-01-01"
    )));
}

#[test]
fn equal_period_dates_reported() {
    let mut model = fixtures::model_godley(vec![], vec![], vec![]);
    model.active_period = "FY2025".into();
    model.periods = vec![period("FY2025", "2025-06-01", "2025-06-01")];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::InvalidPeriodRange { period, .. } if period == "FY2025"
    )));
}

#[test]
fn same_period_close_reported() {
    let mut model = fixtures::model_godley(vec![], vec![], vec![]);
    model.active_period = "FY2025".into();
    model.periods = vec![period("FY2025", "2025-01-01", "2025-12-31")];
    model.accounts = vec![fixtures::stock("deposits")];
    model.body = vec![close("deposits", "FY2025", "FY2025")];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::SamePeriodClose { account, period, .. }
        if account == "deposits" && period == "FY2025"
    )));
}

#[test]
fn closing_flow_account_reported() {
    let mut model = fixtures::model_godley(vec![], vec![], vec![]);
    model.active_period = "FY2025".into();
    model.periods = vec![
        period("FY2024", "2024-01-01", "2024-12-31"),
        period("FY2025", "2025-01-01", "2025-12-31"),
    ];
    model.accounts = vec![flow("wages")];
    model.body = vec![close("wages", "FY2024", "FY2025")];

    let Err(errors) = check_model(&model) else {
        panic!("expected Err")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::FlowAccountClosed { account, .. } if account == "wages"
    )));
}
