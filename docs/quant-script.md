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

下一交易日开盘先卖后买，新开仓均分可用现金，再乘各自预算比例。金额和费用用 `f64` 计算并按分舍入，不适合生产清算。零成交量会拒单。模型不处理部分成交、滑点、杠杆、卖空、公司行动或换汇。

At the next open, sell first, split available cash equally among new entries, then apply each entry fraction. Money and fees use `f64` rounded to cents, not production-grade clearing arithmetic. Zero volume rejects an order. No partial fills, slippage, leverage, shorting, corporate actions or FX conversion are modeled.

- `Market::Cn`：100 股一手；佣金 0.03%，最低 5，卖出额外收取 0.05%。Lots of 100; 0.03% commission with a 5-unit minimum, plus 0.05% on sales.
- `Market::Us`：整数股，佣金 0.01%。Whole shares, 0.01% commission.
- `Market::Crypto`：交易单位 `1e-8`，费率 0.1%。Lot size `1e-8`, 0.1% fee.

`events` 是意图，`orders` 中 `reason` 为 `None` 才算成交；拒单中的数量、价格和费用是尝试值，不计入资金变动。`snapshots` 为收盘后的现金及总权益。

`events` describe intents. Only `orders` with `reason == None` are fills. Quantities, prices and fees on rejected orders are hypothetical and do not move cash. `snapshots` record closing cash and equity.

## 执行限制 / Execution limits

源码最多 4,096 个 UTF-8 字节。每个标的每次求值限制 1,200 次 Rhai 操作，表达式深度限制 24，变量数限制 48，字符串限制 256 字节。不提供文件、网络、动态求值、循环、模块或自定义函数。校验或求值错误会使本次 `step` 失败，不产生部分订单，也不推进历史。

Source is capped at 4,096 UTF-8 bytes. Limits per evaluation include 1,200 Rhai operations per symbol, expression depth 24, 48 variables and 256-byte strings. No file, network, dynamic evaluation, loop, module or user-function API is exposed. A validation or evaluation error fails the step without partial trades or history updates.

语言限制不是操作系统级隔离。处理不可信脚本时，请在受限进程中运行并由宿主限制总时间、内存、历史长度与并发数。报告会保留所有已执行期间的事件和快照。

Language restrictions are not OS isolation. Run untrusted workloads in a restricted process and enforce wall-time, memory, history and concurrency limits externally. Reports retain all events and snapshots from the run.
