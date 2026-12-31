// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

//! Execution costs through both public paths. / 两种公开模拟入口的成交成本测试。

use quantscript::{
    Bar, Day, ExecutionCosts, History, Market, Model, NaiveDate, OpenPosition, Order, Parameters,
    Program, Report, Simulation, Strategy,
};
use serde_json::json;

fn bar(day: u32, open: f64, volume: f64) -> Bar {
    Bar {
        symbol: "A".into(),
        date: NaiveDate::from_ymd_opt(2026, 1, day).unwrap(),
        open,
        high: open,
        low: open,
        close: open,
        volume,
    }
}

fn assert_rejected(order: &Order) {
    assert!(order.reason.is_some());
    assert_eq!((order.slippage, order.impact, order.fee), (0.0, 0.0, 0.0));
}

#[test]
fn validated_rates_and_zero_cost_order_defaults() -> Result<(), String> {
    assert_eq!(ExecutionCosts::new(0.0, 0.0)?, ExecutionCosts::default());
    assert!(ExecutionCosts::new(500.0, 500.0).is_ok());
    for invalid in [-0.01, 500.01, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        assert!(ExecutionCosts::new(invalid, 0.0).is_err());
        assert!(ExecutionCosts::new(0.0, invalid).is_err());
    }
    let order = Order {
        side: "buy",
        price: 1.0,
        ..Order::default()
    };
    assert_eq!(json!(order)["slippage"], 0.0);
    assert_eq!(json!(order)["impact"], 0.0);
    Ok(())
}

#[test]
fn round_trip_uses_adjusted_basis_but_only_fees_are_charged_separately() -> Result<(), String> {
    let program = Program::compile(
        "if !held { buy_percent(0.5) } else if return_pct < -2.0 { sell_all() } else { hold() }",
    )?;
    let mut sim = Simulation::new(&program, Market::Cn, 2050.0)?;
    sim.set_execution_costs(ExecutionCosts::new(100.0, 200.0)?);
    sim.step([bar(1, 9.0, 400.0)])?;
    sim.step([bar(2, 10.0, 1600.0)])?;
    let buy = &sim.report().orders[0];
    assert_eq!((buy.quantity, buy.fee), (100.0, 5.0));
    assert!((buy.price - 10.2).abs() < 1e-12);
    assert_eq!((buy.slippage, buy.impact), (10.0, 10.0));
    assert_eq!(sim.report().cash, 1025.0);

    sim.step([bar(3, 12.0, 1.0)])?;
    let report = sim.into_report();
    let sell = &report.orders[1];
    assert_eq!((sell.side, sell.quantity, sell.fee), ("sell", 100.0, 5.59));
    assert!((sell.price - 11.82).abs() < 1e-12);
    assert_eq!((sell.slippage, sell.impact), (12.0, 6.0));
    assert_eq!(report.metrics().fees, 10.59);
    assert_eq!(report.cash, 2201.41);
    assert!(report.holdings.is_empty());
    assert_eq!(json!(report)["orders"][1]["impact"], 6.0);
    assert_eq!(json!(report)["orders"][0]["slippage"], 10.0);
    Ok(())
}

#[test]
fn paused_and_resumed_portfolios_share_only_completed_volume() -> Result<(), String> {
    let program = Program::compile("buy()")?;
    let costs = ExecutionCosts::new(100.0, 200.0)?;
    let cash = 1020.10;
    for next_volume in [1.0, 1e12] {
        let mut history = History::default();
        let mut native = Report::new(Market::Us, cash)?;
        let signal = Day::from([("A".into(), bar(1, 9.0, 400.0))]);
        let session = history.session(&signal)?;
        session.settle(&mut native, Strategy::Paused)?;
        session.finish();
        let mut resumed = Report::resume(Market::Us, cash, cash, native.last_date().unwrap(), [])?;
        native.set_execution_costs(costs);
        resumed.set_execution_costs(costs);
        let next = Day::from([("A".into(), bar(2, 10.0, next_volume))]);
        let session = history.session(&next)?;
        session.settle(
            &mut native,
            Strategy::Native(Model::Hold, Parameters::DEFAULT),
        )?;
        session.settle(&mut resumed, Strategy::Script(&program))?;
        session.finish();
        assert_eq!(json!(native.orders), json!(resumed.orders));
        assert_eq!(resumed.cash, 0.0);
        assert_eq!(resumed.holdings["A"], 100.0);
        assert_eq!(resumed.orders[0].impact, 10.0);
    }
    Ok(())
}

#[test]
fn suspension_rejects_and_zero_or_small_signal_volume_means_full_impact() -> Result<(), String> {
    let program = Program::compile("buy()")?;
    let mut sim = Simulation::new(&program, Market::Cn, 1105.0)?;
    sim.set_execution_costs(ExecutionCosts::new(500.0, 500.0)?);
    sim.step([bar(1, 10.0, 1000.0)])?;
    sim.step([bar(2, 10.0, 0.0)])?;
    assert_rejected(&sim.report().orders[0]);
    assert_eq!(sim.report().cash, 1105.0);
    sim.step([bar(3, 10.01, 1.0)])?;
    assert_rejected(&sim.report().orders[1]);
    assert!(sim.report().holdings.is_empty());
    sim.step([bar(4, 10.0, 1e9)])?;
    let fill = &sim.report().orders[2];
    assert_eq!(
        (fill.quantity, fill.impact, fill.slippage),
        (100.0, 50.0, 50.0)
    );
    assert_eq!(sim.report().cash, 0.0);
    assert_eq!(sim.report().metrics().fees, 5.0);
    Ok(())
}

#[test]
fn rejected_sale_keeps_the_entire_lot_until_fees_are_covered() -> Result<(), String> {
    let program = Program::compile("if held { sell_all() } else { buy() }")?;
    let mut sim = Simulation::new(&program, Market::Cn, 1105.0)?;
    sim.set_execution_costs(ExecutionCosts::new(500.0, 500.0)?);
    sim.step([bar(1, 10.0, 0.0)])?;
    sim.step([bar(2, 10.0, 1e9)])?;
    assert_eq!(sim.report().cash, 0.0);
    sim.step([bar(3, 0.01, 10.0)])?;
    assert_rejected(&sim.report().orders[1]);
    assert_eq!(sim.report().holdings["A"], 100.0);
    assert_eq!(sim.report().cash, 0.0);
    sim.step([bar(4, 10.0, 10.0)])?;
    assert!(sim.report().holdings.is_empty());
    assert_eq!(sim.report().cash, 894.55);
    Ok(())
}

#[test]
fn crypto_lot_rounding_and_adjusted_entry_price_survive_resume() -> Result<(), String> {
    let program = Program::compile("buy()")?;
    let mut sim = Simulation::new(&program, Market::Crypto, 11.01)?;
    sim.set_execution_costs(ExecutionCosts::new(500.0, 500.0)?);
    sim.step([bar(1, 1e9, 0.0)])?;
    sim.step([bar(2, 1e9, 1.0)])?;
    let buy = &sim.report().orders[0];
    assert_eq!(buy.quantity, 1e-8);
    assert_eq!((buy.price, buy.fee), (1.1e9, 0.01));
    assert_eq!(sim.report().cash, 0.0);
    let resume = |entry_price| {
        Report::resume(
            Market::Crypto,
            11.01,
            0.0,
            buy.date,
            [OpenPosition {
                symbol: buy.symbol.clone(),
                quantity: buy.quantity,
                entry_price,
                entry_fee: buy.fee,
            }],
        )
    };
    assert_eq!(resume(buy.price)?.holdings, sim.report().holdings);
    assert!(resume(buy.price + 1.0).is_err());
    Ok(())
}

#[test]
fn fractional_cent_budgets_and_extreme_lot_counts_stay_within_cash() -> Result<(), String> {
    let program = Program::compile("buy_percent(0.5)")?;
    for (cash, open) in [(100.01, 0.01), (1e9, 1e-8)] {
        let mut sim = Simulation::new(&program, Market::Crypto, cash)?;
        sim.set_execution_costs(ExecutionCosts::new(1.5, 20.0)?);
        sim.step([bar(1, open, 1e20)])?;
        sim.step([bar(2, open, 1.0)])?;
        let order = &sim.report().orders[0];
        assert!(order.reason.is_none());
        assert!(order.slippage >= 0.0 && order.impact >= 0.0);
        assert!((cash / 2.0..cash / 2.0 + 0.01).contains(&sim.report().cash));
    }
    Ok(())
}
