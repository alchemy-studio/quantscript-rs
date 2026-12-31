# QuantScript for Rust

用 [Rhai](https://rhai.rs/) 写策略，用 QuantScript API 表达交易意图，用 Rust 模拟撮合。传入已收盘的日线，就能逐日查看信号、订单、持仓和权益。无需数据库、行情账号或网络服务。

Write strategies in [Rhai](https://rhai.rs/), express trade intents through the QuantScript API, and simulate fills in Rust. Feed in completed daily bars to inspect signals, orders, positions and equity. No database, data subscription or running service required.

```rhai
// Wait for 20 closes. / 等待 20 个收盘价。
if bars < 20 { return hold(); }
if sma(close, 5) > sma(close, 20) {
    because(buy_percent(0.5), "Trend entry / 趋势入场")
} else {
    sell_all()
}
```

`buy_percent(0.5)` 表示用本次新开仓预算的一半买入，不是把持仓持续调至总权益的 50%。信号来自前一交易日收盘，最早在下一交易日开盘模拟成交。

`buy_percent(0.5)` spends half of the new entry budget. It does not rebalance to 50% of total equity. A signal uses the previous close and can first fill at the next open.

## 开始使用 / Quick start

需要 Rust 1.88+ 和 Cargo。示例使用两个虚构标的、120 期合成行情。默认运行双均线，也可以传入自己的 UTF-8 脚本路径。

Use Rust 1.88+ and Cargo. The example generates 120 synthetic sessions for two fictional symbols. It defaults to dual moving averages or accepts a path to your own UTF-8 script.

```sh
gh repo clone alchemy-studio/quantscript-rs
cd quantscript-rs
cargo run --locked --example backtest
cargo run --locked --example backtest -- strategies/momentum.rhai
cargo test --locked
```

模板 / Templates: [买入持有 / Buy and hold](strategies/hold.rhai) · [双均线 / Dual MA](strategies/ma.rhai) · [RSI 反转 / RSI reversal](strategies/rsi.rhai) · [动量轮动 / Momentum rotation](strategies/momentum.rhai)

## 作为库使用 / Embed the library

在宿主项目中添加 Git 依赖，提交生成的 `Cargo.lock` 固定解析到的版本。库名为 `quantscript`。完整调用见[示例](examples/backtest.rs)和[可执行文档测试](src/lib.rs)。

Add a Git dependency to the host project and commit the resulting `Cargo.lock` to pin the resolved revision. Import the library as `quantscript`. See the [example](examples/backtest.rs) and [tested Rust snippet](src/lib.rs).

```toml
[dependencies]
quantscript = { package = "quantscript-rs", git = "https://github.com/alchemy-studio/quantscript-rs.git" }
```

1. `Program::compile(source)` 解析并复用策略，不共享仓位。Parse a reusable strategy without sharing portfolio state.
2. `Simulation::new(&program, Market::Us, 10_000.0)` 创建独立的空仓模拟。Start a separate simulation with cash and no holdings.
3. `sim.step(bars)` 每次输入一个完整交易日。校验或脚本求值失败时返回错误，不推进日期。Supply one complete session. Invalid input or a script error leaves the simulation unchanged.
4. `sim.report()` 查看结果，`sim.into_report()` 取走可序列化报告。Inspect the run or take ownership of the serializable report.

详见 [QuantScript 语言、指标与撮合规则 / Language, indicators and execution](docs/quant-script.md)。

## 开源边界 / Scope

这个库只处理内存中的日线、策略与模拟交易。行情授权及采集、交易日历、用户身份、持久化、调度和展示由调用方负责。没有券商连接、实盘下单、密钥或真实行情。请仅使用获准使用的数据，不要在贡献中提交个人交易记录、私有策略或服务配置。

This library handles in-memory bars, strategies and simulated trades only. Data rights and ingestion, calendars, identity, persistence, scheduling and presentation belong to the caller. No broker connection, live orders, credentials or real market data are included. Use only data you are authorized to process. Do not contribute personal trade records, proprietary strategies or service configurations.

本项目用于学习与研究，不构成投资建议。费用及成交规则为教学假设，示例结果不代表真实或未来收益。

For education and research, not investment advice. Fees and fills are illustrative assumptions. Example results do not represent real or future returns.

## 版权与许可 / Copyright and license

Copyright (c) 2026 liweinan and QuantScript contributors.

原创代码、模板与文档采用 [MIT](LICENSE)。允许使用、修改、再分发与商用，须保留版权和许可声明。软件按原样提供，不作担保。英文许可原文为准。依赖保留各自的[第三方许可](THIRD_PARTY.md)。

Original code, templates and documentation are licensed under [MIT](LICENSE). Use, modification, redistribution and commercial use are permitted subject to preserving the copyright and permission notices. Provided as is, without warranty. The English license text governs. Dependencies retain their [own licenses](THIRD_PARTY.md).
