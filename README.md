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

## 容器端到端测试 / Docker E2E

在仓库根目录运行以下命令。构建时下载 Rust 镜像和锁定的依赖，并解包 `cargo package` 生成的 `.crate`。测试时使用非特权用户，禁用网络，不挂载宿主目录。无需本机 Rust、外部服务或凭据。

Run from the repository root. The build downloads the Rust image and locked dependencies, then extracts the `.crate` produced by `cargo package`. Tests run as a non-root user without networking or host mounts. No local Rust installation, external services or credentials are required.

```sh
docker build -f ci/Dockerfile -t quantscript-e2e:local .
docker run --rm --network=none --cap-drop=ALL --security-opt=no-new-privileges quantscript-e2e:local
```

[GitHub Actions](.github/workflows/e2e.yml) 在拉取请求、推送到 `main` 和手动触发时运行[同一套测试](ci/test.sh)。除单元、集成和文档测试外，还会从 JSON 行情逐笔核对[双标的轮动报告](tests/e2e.rs)，验证默认示例、四个模板和自定义脚本的成交数与期末权益，并要求缺失、语法错误和非法指令脚本以错误状态退出。

[GitHub Actions](.github/workflows/e2e.yml) runs the [same suite](ci/test.sh) on pull requests, pushes to `main` and manual dispatch. Alongside unit, integration and documentation tests, it reconciles a [two-symbol rotation](tests/e2e.rs) from JSON bars through the serialized report, checks fill counts and final equity for the default example, all four templates and a custom script, and requires nonzero exits for missing files, syntax errors and invalid intents.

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

## 多组合回放 / Multi-portfolio replay

`History` 只保留最近 251 期指标输入。每期构造一个 `Day`，调用 `history.session(&day)?` 校验一次，然后为各自的 `Report` 调用 `session.settle`。可以逐期选择 `Strategy::Native(model, parameters)`、`Strategy::Script(&program)` 或 `Strategy::Paused`。最后调用一次 `session.finish()`，将当天的行情写入历史。尚未完成所有组合前不要提交。

`History` retains at most 251 sessions of indicator inputs. Build one `Day`, validate it once with `history.session(&day)?`, then call `session.settle` separately for each `Report`. Choose `Strategy::Native(model, parameters)`, `Strategy::Script(&program)` or `Strategy::Paused` per session. Call `session.finish()` once, only after all portfolios have been processed.

`Model::named` 支持 `hold`、`ma`、`rsi` 和 `momentum`。`fields()` 返回双语参数定义，`configure()` 校验完整的 JSON 参数对象。通过 `Report::new` 空仓启动，或用 `Report::resume` 恢复资金和持仓。恢复时依日期升序将截至最近估值日的 `History::WARMUP` 期行情仅用 `session.finish()` 预热，不生成交易。`metrics()` 只统计当前报告中的快照和成交，不补算历史回撤与费用。

`Model::named` supports `hold`, `ma`, `rsi` and `momentum`. Use `fields()` for bilingual metadata and `configure()` to validate a complete JSON parameter object. Start flat with `Report::new`, or restore positions and cash with `Report::resume`. For a restart, warm up with up to `History::WARMUP` sessions through the last valued close in chronological order, calling only `session.finish()` to avoid trades. `metrics()` uses the current report’s snapshots and fills, not prior drawdowns or fees.

可执行示例见[多组合与断点续跑测试 / Tested replay and restart examples](tests/replay.rs)。

## 样本外检验 / Out-of-sample checks

[study::Study](src/study.rs) 的 `run(history, &days, proceed)` 至少需要 30 根按时间排序的行情。前 70%（向下取整）为样本内，其余为留出样本；额外将留出段按时间分成三段前推检验。每段独立空仓起步，仅共享之前的指标历史。策略不自动拟合，也不会根据测试集挑选参数。返回收益率以百分数表示。`proceed` 在每根开始前可取消任务。

`study::Study::run(history, &days, proceed)` requires at least 30 chronological bars. The first 70% (rounded down) are in-sample. The rest form a holdout, also evaluated in three forward windows. Each segment starts flat with only prior observations for warm-up. The rule is fixed: no automatic fitting or selection on test returns. Returns are percentages. `proceed` can cancel before each bar.

指定 `parameter: Some("p_ma_fast")` 时，仅改变脚本开头 `let p_ma_fast = 5;` 一类参数中的一个正数字面量，测试原值与两侧各两档，步长约为原值的 10%（整数至少 1，跳过非正值）。反复根据留出样本调参会污染检验结果，应另留未查看的数据做最终验证。

Set `parameter: Some("p_ma_fast")` to vary one positive numeric literal in the initial parameter block, e.g. `let p_ma_fast = 5;`. Test the original and two steps on either side, with steps of about 10% (at least one for integers, skipping nonpositive values). Repeated tuning on holdout returns contaminates the test. Reserve unseen data for final validation.

## 策略和标的范围 / Programs and symbol selection

`Model::source(parameters)` 返回可直接编译的 QuantScript 源码。`Strategy::Native` 保留为兼容入口，每个组合只缓存最近一个模板的编译结果。模板和自定义脚本使用同一套 Rhai 求值、交易意图、撮合与事件记录。

`Model::source(parameters)` returns executable QuantScript. The `Strategy::Native` compatibility adapter caches the most recent compiled template per report. Templates and custom programs share Rhai evaluation, trade intents, execution and events.

```rust
let basket = Universe::only(["A".to_owned(), "B".to_owned()])?;
let program = Program::compile(&Model::Ma.source(Parameters::DEFAULT))?;
session.settle_on(&mut report, Strategy::Script(&program), &basket)?;
```

`Universe::default()` 表示全部标的。`Universe::only` 接受单个标的或组合，拒绝空选、重复或无效代码。始终传入完整日线，使用 `Session::settle_on` 或 `Simulation::step_on` 限制交易范围。仅选中标的参与求值、排名和开仓资金分配。移出范围的持仓继续估值，不会自动卖出。参见[测试](tests/universe.rs)。

`Universe::default()` covers the full feed. `Universe::only` selects one symbol or a basket and rejects empty, duplicate or invalid selections. Always supply the full feed to `Session::settle_on` or `Simulation::step_on`. Only selected symbols participate in evaluation, ranking and entry sizing. Excluded holdings are marked to market without forced sales. See the [tests](tests/universe.rs).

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
