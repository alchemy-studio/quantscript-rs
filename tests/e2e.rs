// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

//! Exercise the public API from JSON bars to a serialized report.
//! 从 JSON 日线输入到报告序列化，全程只使用公开接口。

use quantscript::{Bar, Market, Program, Simulation};
use serde_json::{Value, json};

#[test]
fn rotation_sells_before_buying_and_reconciles_every_close() -> Result<(), String> {
    let program = Program::compile(
        r#"
        if bars >= 3 { return because(sell_all(), "Exit / 退出"); }
        top_k(price, 1)
    "#,
    )?;
    let mut simulation = Simulation::new(&program, Market::Us, 1_000.0)?;
    // The winner changes at the second close. / 第二次收盘时，排名第一的标的发生变化。
    let sessions = [
        ("2026-06-01", [(10, 10), (20, 20)]),
        ("2026-06-02", [(10, 12), (10, 8)]),
        ("2026-06-03", [(9, 12), (9, 8)]),
        ("2026-06-04", [(10, 11), (10, 9)]),
    ];
    for (date, quotes) in sessions {
        let input: Vec<Value> = ["A", "B"]
            .into_iter()
            .zip(quotes)
            .map(|(symbol, (open, close))| {
                json!({"date":date, "symbol":symbol, "open":open, "close":close,
                   "high":open.max(close), "low":open.min(close), "volume":1000})
            })
            .collect();
        let bars: Vec<Bar> = serde_json::from_value(Value::Array(input)).unwrap();
        simulation.step(bars)?;
    }
    let report = simulation.into_report();
    let metrics = report.metrics();
    assert_eq!(metrics.fills, 4);
    assert_eq!(metrics.fees, 0.38);
    assert!((metrics.drawdown_pct - 19.81).abs() < 1e-9);
    assert!((metrics.return_pct - 0.062).abs() < 1e-9);
    let output = serde_json::to_value(report).unwrap();
    assert_eq!(output["holdings"], json!({}));
    assert_eq!(output["cash"], 1000.62);
    assert_eq!(output["events"].as_array().unwrap().len(), 3);
    assert_eq!(output["events"][2]["decisions"]["A"], "SELL Exit / 退出");
    let orders = output["orders"].as_array().unwrap();
    let expected = [
        ("B", "buy", 99.0, 1),
        ("B", "sell", 99.0, 2),
        ("A", "buy", 100.0, 2),
        ("A", "sell", 100.0, 3),
    ];
    assert_eq!(orders.len(), expected.len());
    for (order, (symbol, side, quantity, day)) in orders.iter().zip(expected) {
        assert_eq!(order["symbol"], symbol);
        assert_eq!(order["side"], side);
        assert_eq!(order["quantity"], quantity);
        assert_eq!(order["signal_date"], sessions[day - 1].0);
        assert_eq!(order["date"], sessions[day].0);
        assert!(order["reason"].is_null());
    }
    assert_eq!(output["snapshots"].as_array().unwrap().len(), 4);
    for (index, (cash, equity)) in [
        (1000.0, 1000.0),
        (9.90, 801.90),
        (0.72, 1200.72),
        (1000.62, 1000.62),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(
            output["snapshots"][index],
            json!({"date":sessions[index].0,"cash":cash,"equity":equity})
        );
    }
    Ok(())
}
