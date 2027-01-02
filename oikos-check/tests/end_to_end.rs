// SPDX-License-Identifier: MPL-2.0
// SPDX-FileCopyrightText: 2027 Oikonomia Contributors

//! End-to-end `oikos-parser` → `oikos-check` integration tests using canonical
//! Post-Keynesian Stock-Flow Consistent (SFC) models (Godley & Lavoie, 2007).

use oikos_check::{check_model, CheckError};
use oikos_parser::parse;

fn parse_and_check(src: &str) -> Result<(), Vec<CheckError>> {
    let (model, parse_errors) = parse(src, "e2e.oikos").expect("parse should not Err");
    assert!(
        parse_errors.is_empty(),
        "unexpected parse errors: {parse_errors:?}\nsource:\n{src}"
    );
    let model = model.expect("expected Some(model)");
    check_model(&model)
}

#[test]
fn model_sim_with_proportional_tax_and_consumption_passes() {
    let src = r#"
        -- Godley & Lavoie (2007), Chapter 3: Model SIM
        model ModelSIM (period: FY2025) {
            period FY2024 : FiscalYear from 2024-01-01 to 2024-12-31
            period FY2025 : FiscalYear from 2025-01-01 to 2025-12-31

            account govt_spending : Flow  GBP
            account wages         : Flow  GBP
            account taxes         : Flow  GBP
            account consumption   : Flow  GBP
            account deposits      : Stock GBP

            sector Households { asset deposits }
            sector Government { liability deposits }

            godley {
                | Account     | Households | Government |
                | wages       | +          | -          |
                | taxes       | -          | +          |
                | consumption | -          | +          |
                | deposits    | +          | -          |
            }

            close deposits from FY2024 into FY2025

            transfer govt_spending → wages { amount: 100.00 GBP }
            transfer wages → taxes {
                amount:      fraction(0.20, wages)
                description: "Income tax at rate theta = 0.20"
            }
            transfer wages → consumption {
                amount:      fraction(0.60, wages)
                description: "Consumption out of current income"
            }
            transfer wages → deposits {
                amount:      balance(wages)
                description: "Residual saving enters household money stock"
            }
        }
    "#;

    assert!(parse_and_check(src).is_ok());
}

#[test]
fn model_sim_imbalanced_godley_rejected_from_source() {
    let src = r#"
        model BrokenSIM (period: FY2025) {
            period FY2025 : FiscalYear from 2025-01-01 to 2025-12-31

            account wages    : Flow  GBP
            account taxes    : Flow  GBP
            account deposits : Stock GBP

            sector Households { asset deposits }
            sector Government { liability deposits }

            -- Missing balancing row: Households sums to +1, Government to -1.
            godley {
                | Account  | Households | Government |
                | wages    | +          | -          |
                | taxes    | -          | +          |
                | deposits | +          | -          |
            }

            transfer wages → taxes { amount: fraction(0.20, wages) }
        }
    "#;

    let Err(errors) = parse_and_check(src) else {
        panic!("expected Godley imbalance error")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::GodleyImbalance { sector, net, .. }
        if sector == "Households" && *net == 1
    )));
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::GodleyImbalance { sector, net, .. }
        if sector == "Government" && *net == -1
    )));
}

#[test]
fn model_pc_three_sector_portfolio_choice_passes() {
    let src = r#"
        -- Godley & Lavoie (2007), Chapter 4: Model PC (Government money + Treasury bills)
        model ModelPC (period: FY2025) {
            period FY2024 : FiscalYear from 2024-01-01 to 2024-12-31
            period FY2025 : FiscalYear from 2025-01-01 to 2025-12-31

            account wages       : Flow  GBP
            account taxes       : Flow  GBP
            account bills       : Stock GBP
            account interest    : Flow  GBP
            account cb_advances : Stock GBP
            account cb_profits  : Flow  GBP
            account cash        : Stock GBP

            sector Households  { asset cash; asset bills }
            sector Government  { liability bills; liability cb_advances }
            sector CentralBank { asset cb_advances; liability cash }

            instrument TBill : GBP {
                states  Draft, Issued, Settled, Void
                initial Draft
                transitions {
                    Draft  → Issued
                    Draft  → Void
                    Issued → Settled
                    Issued → Void
                }
                description: "Short-term Treasury bill"
            }

            godley {
                | Account     | Households | Government | CentralBank |
                | wages       | +          | -          |             |
                | taxes       | -          | +          |             |
                | bills       | -          | +          |             |
                | interest    | +          | -          |             |
                | cb_advances |            | +          | -           |
                | cb_profits  |            | -          | +           |
            }

            close cash  from FY2024 into FY2025
            close bills from FY2024 into FY2025

            transfer wages → taxes { amount: fraction(0.20, wages) }
            transfer cash  → bills { amount: fraction(0.50, cash) }
        }
    "#;

    assert!(parse_and_check(src).is_ok());
}

#[test]
fn open_economy_fx_conversion_checked_from_source() {
    let valid_src = r#"
        model OpenEconomy (period: FY2025) {
            period FY2025 : FiscalYear from 2025-01-01 to 2025-12-31

            account gbp_reserve : Stock GBP
            account usd_reserve : Stock USD

            sector CentralBank { asset gbp_reserve; asset usd_reserve }

            rate GBP_USD : GBP → USD 1.2650 on 2025-12-31

            godley {
                | Account     | CentralBank |
                | gbp_reserve | -           |
                | usd_reserve | +           |
            }

            convert fraction(0.25, gbp_reserve) via GBP_USD into usd_reserve
        }
    "#;
    assert!(parse_and_check(valid_src).is_ok());

    let invalid_dest_src = r#"
        model BrokenOpenEconomy (period: FY2025) {
            period FY2025 : FiscalYear from 2025-01-01 to 2025-12-31

            account gbp_reserve : Stock GBP
            account eur_reserve : Stock EUR

            sector CentralBank { asset gbp_reserve; asset eur_reserve }

            rate GBP_USD : GBP → USD 1.2650 on 2025-12-31

            godley {
                | Account     | CentralBank |
                | gbp_reserve | -           |
                | eur_reserve | +           |
            }

            convert balance(gbp_reserve) via GBP_USD into eur_reserve
        }
    "#;
    let Err(errors) = parse_and_check(invalid_dest_src) else {
        panic!("expected FX destination currency mismatch")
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
fn closing_flow_account_rejected_from_source() {
    let src = r#"
        model BadClose (period: FY2025) {
            period FY2024 : FiscalYear from 2024-01-01 to 2024-12-31
            period FY2025 : FiscalYear from 2025-01-01 to 2025-12-31

            account wages : Flow GBP

            godley { | Account | }

            close wages from FY2024 into FY2025
        }
    "#;
    let Err(errors) = parse_and_check(src) else {
        panic!("expected FlowAccountClosed error")
    };
    assert!(errors.iter().any(|e| matches!(e,
        CheckError::FlowAccountClosed { account, .. } if account == "wages"
    )));
}
