# QuantScript v1 · 语言和成交规则 / Language and execution

## 一次决策 / One decision

每个标的在每个信号日独立求值一次。`let` 定义局部变量，`if` 分支选择指令。用 `return` 提前返回，或让最后一个表达式返回指令，不在该表达式后加分号。局部变量不会跨标的或交易日保存。

Each symbol is evaluated once per signal session. Use `let` for locals and `if` for branching. Return early with `return`, or make the final expression an action without a trailing semicolon. Locals do not persist across symbols or sessions.

```rhai
// A close-based exit is not a guaranteed stop price. / 收盘信号不保证按止损价成交。
if held && return_pct <= -5.0 {
    return because(sell_all(), "Loss limit / 亏损阈值");
}
if bars <= 20 { return hold(); }
if momentum(close, 20) > 3.0 { buy() } else { hold() }
```

`Program::compile` 只检查解析和静态限制。依赖数据的错误和错误的返回类型可能在 `step` 才出现。首日只有估值，第二次调用 `step` 才会计算第一个信号。最后一个收盘信号要等下一期才能撮合。

`Program::compile` checks parsing and static limits. Data-dependent errors and wrong return types can surface during `step`. The first session only records equity. The second `step` evaluates the first signal. The last close needs a subsequent session to trade.

## 输入 / Inputs

- `symbol`：当前标的代码。Current symbol.
- `bars`：包括信号日在内的可用日线数量，上限 251。Available bars through the signal session, capped at 251.
- `price`：信号日收盘价。Signal close.
- `close`, `volume`, `tr`：收盘价、成交量、真实波幅序列，只能传给指标函数。Opaque closing price, volume and true range series for indicator calls.
- `held`, `invested`：分别表示持有当前标的、持有交易范围内的任一标的。Whether this symbol or any symbol in the selected universe is held, respectively.
- `cash`：撮合前的可用现金，不包括尚未卖出的仓位。Cash before execution, excluding prospective sale proceeds.
- `return_pct`：以含买入费用的成本计算浮盈率，空仓为零；`-5.0` 表示 −5%。Unrealized return including entry fees, zero when flat; `-5.0` means −5%.

## 指标 / Indicators

周期 `n` 为 1–250 的整数。历史不足会报错，不自动补零。普通均线需要 `bars >= n`，滞后和价格变化类指标需要 `bars > n`。

Periods `n` are integers from 1 through 250. Insufficient history raises an error; no zero padding is applied. Averages require `bars >= n`. Lags and change-based indicators require `bars > n`.

- `sma(close, n)`、`sma(volume, n)`：最近 n 期的算术平均。Arithmetic mean of the last n samples.
- `ema(close, n)`：从可用窗口首值递推，系数为 `2/(n+1)`。Seeded at the oldest retained value with smoothing factor `2/(n+1)`.
- `macd(close, 12, 26)`：快 EMA 减慢 EMA，快周期必须更短，不含信号线。Fast EMA minus slow EMA, requiring a shorter fast period. No signal line.
- `rsi(close, n)`：最近 n 次涨幅之和占绝对变化量的百分比，全平时为 50；不使用 Wilder 平滑。Sum of positive changes divided by total absolute change over n intervals, in percent. Flat returns 50; no Wilder smoothing.
- `momentum(close, n)`：相对 n 期前的百分比变化。Percentage change since n sessions ago.
- `lag(close, n)`：n 期前的收盘价。Close n sessions ago.
- `atr(tr, n)`：真实波幅的简单平均，首期波幅为最高价减最低价。Simple mean of true range, using high minus low on the first bar.

## 指令 / Actions

- `hold()`：不改变当前持仓，空仓时不买入。Keep the position or stay flat.
- `buy()`：空仓时开仓，已持有时不加仓。Enter only if flat; never add to an existing position.
- `buy_percent(0.5)`：使用本次分配预算的 50%，参数为 `(0, 1]` 范围内的小数。Spend 50% of the allocated entry budget. Pass a float in `(0, 1]`.
- `sell_all()`：退出该标的全部仓位。Exit the entire position in this symbol.
- `top_k(momentum(close, 20), 2)`：只对返回此指令的标的排名，保留前两名，退出其余参与者。同分按标的代码降序。K 为 1–10 的整数，同一信号日必须一致。Rank participating symbols only. Keep the best two and exit the other participants. Break ties by descending symbol. Use one consistent integer K from 1 to 10 per session.
- `because(buy(), "Entry / 买入")`：附加不超过 120 个字符且不含控制字符的理由。Add a reason of at most 120 characters without control characters.

## 模拟撮合 / Paper execution

每次 `step` 传入同一天、同一组标的的完整日线，日期严格递增。每期 1–1,000 个唯一标的，代码非空且不超过 128 字节。价格在 `1e-8` 到 `1e9` 之间，开收盘价须在最低价和最高价之间，成交量必须有限且非负。初始资金为 0.01 到 10 亿，最多两位小数。调用方负责交易日历和价格调整的一致性。

Pass a complete, fixed universe of bars for one date per `step`, in strictly increasing date order. Supply 1–1,000 unique, nonempty symbols up to 128 bytes each. Prices must be in `1e-8` to `1e9`, with open and close between low and high. Volume must be finite and nonnegative. Starting cash ranges from 0.01 to one billion, with at most two decimal places. The caller owns the calendar and price adjustments.

下一交易日开盘先卖后买，新开仓均分可用现金，再乘各自预算比例。金额和费用用 `f64` 计算并按分舍入，不适合生产清算。成交日零成交量会拒单。模型不处理部分成交、杠杆、卖空、公司行动或换汇。

At the next open, sell first, split available cash equally among new entries, then apply each entry fraction. Money and fees use `f64` rounded to cents, not production-grade clearing arithmetic. Zero execution-day volume rejects an order. No partial fills, leverage, shorting, corporate actions or FX conversion are modeled.

- `Market::Cn`：100 股一手；佣金 0.03%，最低 5，卖出额外收取 0.05%。Lots of 100; 0.03% commission with a 5-unit minimum, plus 0.05% on sales.
- `Market::Us`：整数股，佣金 0.01%。Whole shares, 0.01% commission.
- `Market::Crypto`：交易单位 `1e-8`，费率 0.1%。Lot size `1e-8`, 0.1% fee.

`events` 是意图，`orders` 中 `reason` 为 `None` 才算成交。拒单记录尝试数量和参考开盘价，费税、滑点和冲击均为零，现金和持仓不变。`snapshots` 为收盘后的现金及总权益。

`events` describe intents. Only `orders` with `reason == None` are fills. Rejections show the attempted quantity and reference open, with zero fees, slippage and impact and no change to cash or positions. `snapshots` record closing cash and equity.

### 滑点与市场冲击 / Slippage and market impact

两项默认均为零。`ExecutionCosts::new` 依次接受固定滑点和最大冲击，各为 0 至 500 的有限基点数（1 基点 = 0.01%）。设置只影响后续成交，适用于三种市场、脚本和模板。

Both adjustments default to zero. `ExecutionCosts::new` takes fixed slippage and maximum impact, each a finite value from 0 through 500 basis points (1 bp = 0.01%). Settings affect future fills only, across all three markets, scripts and templates.

```rust
use quantscript::{ExecutionCosts, Market, Program, Report, Simulation};

let costs = ExecutionCosts::new(5.0, 20.0)?;
let program = Program::compile("buy()")?;
let mut sim = Simulation::new(&program, Market::Us, 10_000.0)?;
sim.set_execution_costs(costs); // Before step / 在 step 前设置

let mut report = Report::new(Market::Us, 10_000.0)?;
report.set_execution_costs(costs); // Before settle / 在 settle 前设置
```

使用同一标的上一根已收盘日线的成交量 `V`，与成交数量 `Q` 单位一致。`r = min(1, Q / V)`；若上期量为零或缺失，取 `r = 1`。偏移比例为 `(slippage_bps + impact_bps × √r) / 10000`，买入加、卖出减，基准为下一期开盘价。成交日的总量只用于判断是否停牌，不参与冲击估算。

Use the same symbol’s last completed volume `V`, in the same units as filled quantity `Q`. Set `r = min(1, Q / V)`, or `1` for zero or missing prior volume. The adjustment is `(slippage_bps + impact_bps × √r) / 10000` of the next open, added for buys and subtracted for sells. Execution-day volume is only a suspension check, never an impact estimate.

买入按交易单位试算含冲击的价格和费税，支出不超过分配预算或现金。卖出仍一次清仓；成交量不限制数量。模型不模拟订单簿，也不以当日高低价截断成交价。

Buys are sized in whole lots using the adjusted price and fees, within both the allocated budget and available cash. Sales still close the entire position. Volume does not cap quantity. The model neither simulates an order book nor clips fills to the day’s high or low.

`Order.price` 是实际成交价。`slippage`、`impact` 是已包含在价格中的非负账户货币金额，按原价、仅加滑点、再加冲击三个阶段的分位舍入成交额依次取差，不重复扣款。`fee` 和 `metrics().fees` 只含费税。`Report::resume` 时用实际买入价和原买入费税恢复 `OpenPosition`，预热至最近估值日，再重新设置成本。

`Order.price` is the fill price. `slippage` and `impact` are nonnegative amounts in account currency already included in that price. They are successive absolute differences between cent-rounded notionals at the open, after slippage and after impact. Do not deduct them again. `fee` and `metrics().fees` include only commissions and taxes. For `Report::resume`, restore `OpenPosition` with the actual entry price and original entry fee, warm up through the last valued close and reapply the settings.

序列化订单始终包含两个新字段。手写 Rust `Order` 字面量需补充 `slippage: 0.0, impact: 0.0`，或在原字段后使用 `..Order::default()`。参见[成交成本测试](../tests/execution_costs.rs)。

Serialized orders always include both new fields. In existing Rust `Order` literals, add `slippage: 0.0, impact: 0.0` or append `..Order::default()` after the original fields. See the [execution cost tests](../tests/execution_costs.rs).

## 执行限制 / Execution limits

源码最多 4,096 个 UTF-8 字节。每个标的每次求值限制 1,200 次 Rhai 操作，表达式深度限制 24，变量数限制 48，字符串限制 256 字节。不提供文件、网络、动态求值、循环、模块或自定义函数。校验或求值错误会使本次 `step` 失败，不产生部分订单，也不推进历史。

Source is capped at 4,096 UTF-8 bytes. Limits per evaluation include 1,200 Rhai operations per symbol, expression depth 24, 48 variables and 256-byte strings. No file, network, dynamic evaluation, loop, module or user-function API is exposed. A validation or evaluation error fails the step without partial trades or history updates.

语言限制不是操作系统级隔离。处理不可信脚本时，请在受限进程中运行并由宿主限制总时间、内存、历史长度与并发数。报告会保留所有已执行期间的事件和快照。

Language restrictions are not OS isolation. Run untrusted workloads in a restricted process and enforce wall-time, memory, history and concurrency limits externally. Reports retain all events and snapshots from the run.
