// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use quantscript::{
    Bar, Day, History, Market, Model, NaiveDate, OpenPosition, Parameters, Program, Report,
    STRATEGIES, Strategy, TEMPLATES,
};

fn day(index: i64) -> Day {
    ["A", "B", "C"]
        .into_iter()
        .enumerate()
        .map(|(offset, symbol)| {
            let open = 30.0 + (index as f64 / 8.0 + offset as f64).sin() * 10.0;
            (
                symbol.into(),
                Bar {
                    symbol: symbol.into(),
                    date: NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()
                        + chrono::Duration::days(index),
                    open,
                    high: open + 2.0,
                    low: open - 2.0,
                    close: open + 1.0,
                    volume: 100.0,
                },
            )
        })
        .collect()
}

#[test]
fn native_models_match_script_orders_and_equity() {
    for name in STRATEGIES {
        let model = Model::named(name).unwrap();
        let source = TEMPLATES.iter().find(|(key, _)| *key == name).unwrap().1;
        let program = Program::compile(source).unwrap();
        let mut history = History::default();
        let mut native = Report::new(Market::Us, 1050.0).unwrap();
        let mut script = Report::new(Market::Us, 1050.0).unwrap();
        for index in 0..300 {
            let bars = day(index);
            let session = history.session(&bars).unwrap();
            session
                .settle(&mut native, Strategy::Native(model, Parameters::DEFAULT))
                .unwrap();
            session
                .settle(&mut script, Strategy::Script(&program))
                .unwrap();
            assert_eq!(native.holdings, script.holdings, "{name}: {index}");
            assert_eq!(native.cash, script.cash);
            session.finish();
        }
        assert!(native.metrics().fills > 0);
        assert_eq!(
            serde_json::to_value(native.orders).unwrap(),
            serde_json::to_value(script.orders).unwrap()
        );
        assert_eq!(
            serde_json::to_value(native.snapshots).unwrap(),
            serde_json::to_value(script.snapshots).unwrap()
        );
    }
}

#[test]
fn restoring_a_run_retains_fee_basis_and_history_but_not_earlier_orders() {
    let mut history = History::default();
    for index in 0..History::WARMUP as i64 {
        history.session(&day(index)).unwrap().finish();
    }
    let mut report = Report::resume(
        Market::Us,
        100.0,
        49.0,
        history.last_date().unwrap(),
        [OpenPosition {
            symbol: "A".into(),
            quantity: 1.0,
            entry_price: 50.0,
            entry_fee: 1.0,
        }],
    )
    .unwrap();
    let program = Program::compile(
        "if held && bars == 251 && return_pct == (price / 51.0 - 1.0) * 100.0 { sell_all() } else { hold() }",
    ).unwrap();
    let bars = day(History::WARMUP as i64);
    let session = history.session(&bars).unwrap();
    session.settle(&mut report, Strategy::Paused).unwrap();
    assert!(session.settle(&mut report, Strategy::Paused).is_err());
    assert!(report.orders.is_empty());
    session.finish();
    let bars = day(History::WARMUP as i64 + 1);
    let session = history.session(&bars).unwrap();
    session
        .settle(&mut report, Strategy::Script(&program))
        .unwrap();
    assert_eq!(report.orders[0].side, "sell");
    assert_eq!(report.orders[0].signal_date, report.snapshots[0].date);
    assert!(report.holdings.is_empty());
    session.finish();
}

#[test]
fn longer_lookback_preserves_lots_and_invalid_positions_are_rejected() {
    let date = day(0)["A"].date;
    let position = |quantity| OpenPosition {
        symbol: "A".into(),
        quantity,
        entry_price: 10.0,
        entry_fee: 0.01,
    };
    for lots in [
        vec![position(0.0)],
        vec![position(f64::NAN)],
        vec![position(1.0), position(1.0)],
    ] {
        assert!(Report::resume(Market::Us, 50.0, 20.0, date, lots).is_err());
    }
    let mut report = Report::resume(Market::Us, 50.0, 20.0, date, [position(2.0)]).unwrap();
    let mut history = History::default();
    history.session(&day(0)).unwrap().finish();
    let params = Model::Momentum
        .configure(&serde_json::json!({"momentum":250}))
        .unwrap();
    for index in 1..=250 {
        let bars = day(index);
        let session = history.session(&bars).unwrap();
        session
            .settle(&mut report, Strategy::Native(Model::Momentum, params))
            .unwrap();
        session.finish();
    }
    assert!(report.orders.is_empty());
    assert_eq!(report.holdings["A"], 2.0);
}
