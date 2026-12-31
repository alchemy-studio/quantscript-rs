// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

//! Run synthetic bars through a template or a local file. / 用合成日线回测模板或本地脚本。

use quantscript::{Bar, Market, NaiveDate, Program, Simulation, TEMPLATES};

fn main() -> Result<(), String> {
    // Only the host reads files; the strategy receives no file handle.
    // 只有宿主程序读取文件，不向策略传递文件句柄。
    let source = match std::env::args().nth(1) {
        Some(path) => std::fs::read_to_string(path).map_err(|err| err.to_string())?,
        None => TEMPLATES
            .iter()
            .find(|(name, _)| *name == "ma")
            .unwrap()
            .1
            .into(),
    };
    let program = Program::compile(&source)?;
    let mut run = Simulation::new(&program, Market::Us, 10_000.0)?;
    let start = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
    // Every generated day is a session. These are not exchange prices or calendars.
    // 每个生成日视为一个交易日，不使用交易所行情或日历。
    for index in 0..120 {
        let date = start + chrono::Duration::days(index);
        let cycle = (index as f64 / 7.0).sin();
        let bars = [("ALPHA", 1.0), ("BETA", -1.0)].map(|(symbol, direction)| {
            let open = 50.0 + direction * 8.0 * cycle;
            Bar {
                symbol: symbol.into(),
                date,
                open,
                high: open + 1.0,
                low: open - 1.0,
                close: open + direction * 0.25,
                volume: 1_000.0,
            }
        });
        run.step(bars)?;
    }
    let report = run.into_report();
    let fills = report
        .orders
        .iter()
        .filter(|order| order.reason.is_none())
        .count();
    let equity = report.snapshots.last().unwrap().equity;
    println!(
        "合成行情 / Synthetic bars · {} sessions / 交易日",
        report.snapshots.len()
    );
    println!("成交 / Fills: {fills} · 期末权益 / Final equity: {equity:.2}");
    Ok(())
}
