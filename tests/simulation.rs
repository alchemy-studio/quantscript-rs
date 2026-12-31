// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use quantscript::{Bar, MAX_BYTES, Market, NaiveDate, Program, Simulation, TEMPLATES};

fn bar(symbol: &str, index: i64, price: f64) -> Bar {
    Bar {
        symbol: symbol.into(),
        date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap() + chrono::Duration::days(index),
        open: price,
        high: price + 1.0,
        low: price - 1.0,
        close: price,
        volume: 1_000.0,
    }
}

#[test]
fn close_signal_trades_at_next_open_with_round_lots_and_fees() {
    let program = Program::compile("if price < 10.0 { buy() } else { sell_all() }").unwrap();
    let mut sim = Simulation::new(&program, Market::Cn, 2010.0).unwrap();
    sim.step([bar("A", 0, 9.0)]).unwrap();
    assert!(sim.report().orders.is_empty());
    sim.step([bar("A", 1, 10.0)]).unwrap();
    assert_eq!(sim.report().holdings["A"], 200.0);
    assert_eq!(sim.report().cash, 5.0);
    sim.step([bar("A", 2, 10.0)]).unwrap();
    let report = sim.into_report();
    assert_eq!(report.orders[0].signal_date, report.snapshots[0].date);
    assert_eq!(report.orders[0].price, 10.0);
    assert_eq!(report.orders[1].fee, 6.0);
    assert_eq!(report.cash, 1999.0);
    assert!(report.holdings.is_empty());
}

#[test]
fn four_examples_cross_the_history_boundary() {
    assert_eq!(TEMPLATES.len(), 4);
    for (name, code) in TEMPLATES {
        let program = Program::compile(code).unwrap();
        let mut sim = Simulation::new(&program, Market::Us, 10_000.0).unwrap();
        for day in 0..300 {
            let change = 5.0 * (day as f64 / 5.0).sin();
            sim.step([bar("A", day, 20.0 + change), bar("B", day, 20.0 - change)])
                .unwrap();
        }
        let report = sim.into_report();
        assert_eq!(report.snapshots.len(), 300);
        assert_eq!(report.events.len(), 299);
        assert!(
            report.orders.iter().any(|order| order.reason.is_none()),
            "{name}"
        );
        assert!(
            report
                .snapshots
                .iter()
                .all(|snapshot| snapshot.cash >= 0.0 && snapshot.equity.is_finite())
        );
    }
}

#[test]
fn invalid_bars_do_not_advance_history() {
    let program = Program::compile("buy()").unwrap();
    for cash in [0.0, -5.0, f64::NAN, f64::INFINITY, 1.001] {
        assert!(Simulation::new(&program, Market::Us, cash).is_err());
    }
    let mut sim = Simulation::new(&program, Market::Us, 100.0).unwrap();
    sim.step([bar("A", 0, 10.0)]).unwrap();
    let next = bar("A", 1, 11.0);
    for batch in [
        vec![],
        vec![bar("A", 0, 11.0)],
        vec![bar("B", 1, 11.0)],
        vec![next.clone(), next.clone()],
        vec![next.clone(), bar("B", 2, 10.0)],
        vec![Bar {
            close: f64::NAN,
            ..next.clone()
        }],
        vec![Bar {
            low: 12.0,
            ..next.clone()
        }],
        vec![Bar {
            volume: -1.0,
            ..next.clone()
        }],
    ] {
        assert!(sim.step(batch).is_err());
        assert_eq!(sim.report().snapshots.len(), 1);
        assert!(sim.report().orders.is_empty());
    }
    sim.step([next]).unwrap();
    assert_eq!(sim.report().events.len(), 1);
}

#[test]
fn script_errors_are_atomic_across_symbols() {
    for code in [
        "if symbol == \"B\" { buy_percent(1.5) } else { buy() }",
        "if symbol == \"B\" { top_k(price, 1) } else { top_k(price, 2) }",
        "sma(close, 20)",
        "eval(\"buy()\")",
        "while true { hold() }",
        "import \"data\" as data;",
        "cash = 0.0; buy()",
        "true",
    ] {
        let Ok(program) = Program::compile(code) else {
            continue;
        };
        let mut sim = Simulation::new(&program, Market::Us, 100.0).unwrap();
        sim.step([bar("A", 0, 10.0), bar("B", 0, 11.0)]).unwrap();
        assert!(
            sim.step([bar("A", 1, 9.0), bar("B", 1, 12.0)]).is_err(),
            "{code}"
        );
        assert_eq!(sim.report().cash, 100.0);
        assert!(sim.report().orders.is_empty());
        assert!(sim.report().events.is_empty());
        assert_eq!(sim.report().snapshots.len(), 1);
    }
    assert!(Program::compile(&"a".repeat(MAX_BYTES + 1)).is_err());
    assert!(Program::compile(" ").is_err());
}

#[test]
fn compiled_program_can_be_shared_but_positions_cannot() {
    let code = r#"if bars < 5 { return hold(); }
        if held && return_pct < 0.0 { return because(sell_all(), "Exit"); }
        if atr(tr, 3) > 0.0 && sma(volume, 3) > 0.0 && lag(close, 2) + macd(close, 3, 5) > 0.0 {
            buy_percent(0.5)
        } else { hold() }"#;
    let program = Program::compile(code).unwrap();
    let mut first = Simulation::new(&program, Market::Us, 1000.0).unwrap();
    let second = Simulation::new(&program, Market::Us, 700.0).unwrap();
    for day in 0..6 {
        first.step([bar("A", day, 10.0)]).unwrap();
    }
    assert!((500.0..510.0).contains(&first.report().cash));
    // Flat price, negative return after commission. / 价格不变，买入费用使持仓浮亏。
    first.step([bar("A", 6, 10.0)]).unwrap();
    assert_eq!(
        first.report().events.last().unwrap().decisions["A"],
        "SELL Exit"
    );
    assert!(first.report().holdings.is_empty());
    assert_eq!(second.report().cash, 700.0);
    assert!(second.report().snapshots.is_empty());
}

#[test]
fn rejected_order_is_not_a_fill() {
    let program = Program::compile("buy()").unwrap();
    let mut sim = Simulation::new(&program, Market::Crypto, 100.0).unwrap();
    sim.step([bar("A", 0, 30_000.0)]).unwrap();
    sim.step([Bar {
        volume: 0.0,
        ..bar("A", 1, 30_000.0)
    }])
    .unwrap();
    assert!(sim.report().orders[0].reason.is_some());
    assert_eq!(sim.report().cash, 100.0);
    sim.step([bar("A", 2, 30_000.0)]).unwrap();
    assert!(sim.report().orders[1].reason.is_none());
    assert!((0.0..1.0).contains(&sim.report().holdings["A"]));
}
