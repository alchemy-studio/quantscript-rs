// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use crate::{
    Day, ExecutionCosts, MAX_CAPITAL, MAX_PRICE, MAX_SYMBOLS, MIN_PRICE, Market, Model, NaiveDate,
    Parameters, Prices, Program, Report, SignalVolumes, Snapshot, cost::MAX_ENTRY_PRICE,
    execution::money, script::Tape,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

/// Execution policy for one signal. / 一个信号日的执行方式。
#[derive(Clone, Copy)]
pub enum Strategy<'a> {
    /// Compatibility adapter for a QuantScript template. / QuantScript 模板的兼容入口。
    Native(Model, Parameters),
    /// Compiled QuantScript program. / 已编译的 QuantScript 策略。
    Script(&'a Program),
    /// Mark positions to market without trading. / 仅估值，不下单。
    Paused,
}

/// Completed bars shared by multiple runs. / 多个模拟组合共享的已收盘行情。
#[derive(Default)]
pub struct History {
    closes: Prices,
    tape: Tape,
    signal_volumes: SignalVolumes,
    last: Option<NaiveDate>,
}

/// Validated bars, invisible to signal calculation until `finish`. / 已校验的日线，提交前不可用于信号。
#[must_use = "Call finish to advance history / 调用 finish 推进行情"]
pub struct Session<'a> {
    history: &'a mut History,
    day: &'a Day,
    date: NaiveDate,
}

fn valid_symbol(symbol: &str) -> bool {
    !symbol.trim().is_empty() && symbol.len() <= 128 && !symbol.chars().any(char::is_control)
}

/// Default means the entire feed. Explicit selections cannot be empty.
/// 默认使用完整行情池，显式选择不能为空。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Universe(BTreeSet<String>);

impl Universe {
    /// Build a single-symbol or basket selection. / 构建单标的或组合范围。
    pub fn only(symbols: impl IntoIterator<Item = String>) -> Result<Self, String> {
        let mut selected = BTreeSet::new();
        for symbol in symbols {
            if selected.len() >= MAX_SYMBOLS || !valid_symbol(&symbol) || !selected.insert(symbol) {
                return Err("标的无效或重复 / Invalid or duplicate symbol".into());
            }
        }
        if selected.is_empty() {
            return Err("请选择至少一个标的 / Select at least one symbol".into());
        }
        Ok(Self(selected))
    }

    /// Check eligibility for trading. / 判断标的是否在交易范围。
    pub fn contains(&self, symbol: &str) -> bool {
        self.0.is_empty() || self.0.contains(symbol)
    }
}

impl History {
    /// Include one extra close for the oldest true range. / 最早的真实波幅还需要前一天收盘价。
    pub const WARMUP: usize = crate::script::WINDOW + 1;

    /// Most recent completed session. / 最近完成的交易日。
    pub fn last_date(&self) -> Option<NaiveDate> {
        self.last
    }

    /// Validate once per day, before settling any portfolio. / 每天只需在撮合前校验一次。
    pub fn session<'a>(&'a mut self, day: &'a Day) -> Result<Session<'a>, String> {
        let date = day.values().next().ok_or("缺少日线 / Empty session")?.date;
        if day.len() > MAX_SYMBOLS || self.last.is_some_and(|last| last >= date) {
            return Err("日期或数量无效 / Invalid session date or size".into());
        }
        if !self.closes.is_empty() && !self.closes.keys().eq(day.keys()) {
            return Err("标的池发生变化 / Symbol set changed".into());
        }
        for (symbol, bar) in day {
            if bar.date != date
                || symbol != &bar.symbol
                || !valid_symbol(symbol)
                || !(MIN_PRICE..=MAX_PRICE).contains(&bar.low)
                || !(bar.low..=MAX_PRICE).contains(&bar.high)
                || !(bar.low..=bar.high).contains(&bar.open)
                || !(bar.low..=bar.high).contains(&bar.close)
                || !bar.volume.is_finite()
                || bar.volume < 0.0
            {
                return Err("日线数据无效 / Invalid daily bar".into());
            }
        }
        Ok(Session {
            history: self,
            day,
            date,
        })
    }
}

impl Session<'_> {
    /// Execution date, not the signal date. / 撮合日期，不是信号日期。
    pub fn date(&self) -> NaiveDate {
        self.date
    }

    /// Apply one decision to a portfolio. A new portfolio starts with a close only.
    /// 对单个组合执行一次决策。新组合首日只记录收盘估值。
    pub fn settle<'a>(
        &self,
        report: &'a mut Report,
        strategy: Strategy<'_>,
    ) -> Result<&'a Snapshot, String> {
        self.settle_on(report, strategy, &Universe::default())
    }

    /// Filter before evaluation and ranking. Excluded lots are valued but never traded.
    /// 先筛选标的，再计算信号和排名。范围外的持仓只估值，不交易。
    pub fn settle_on<'a>(
        &self,
        report: &'a mut Report,
        strategy: Strategy<'_>,
        universe: &Universe,
    ) -> Result<&'a Snapshot, String> {
        if universe
            .0
            .iter()
            .any(|symbol| !self.day.contains_key(symbol))
        {
            return Err("标的不在行情池 / Symbol outside feed".into());
        }
        if report.previous.is_some() && report.previous != self.history.last {
            return Err("组合日期与行情不一致 / Portfolio and history are out of sync".into());
        }
        if report
            .holdings
            .keys()
            .any(|symbol| !self.day.contains_key(symbol))
        {
            return Err("缺少持仓行情 / Missing position bar".into());
        }
        let cached;
        let program = match strategy {
            Strategy::Script(program) => Some(program),
            Strategy::Native(model, parameters) => {
                cached = match &report.template {
                    Some((key, settings, program)) if *key == model && *settings == parameters => {
                        Arc::clone(program)
                    }
                    _ => {
                        let program = Arc::new(Program::compile(&model.source(parameters))?);
                        report.template = Some((model, parameters, Arc::clone(&program)));
                        program
                    }
                };
                Some(cached.as_ref())
            }
            Strategy::Paused => None,
        };
        if let Some(program) = program {
            // Share only the last completed volumes, even on the first day after resume.
            // 即使是恢复后的首日，也只共享最近已收盘的成交量。
            report.signal_volumes = Some(Arc::clone(&self.history.signal_volumes));
            let result = program.settle(
                report,
                self.date,
                &self.history.closes,
                &self.history.tape,
                self.day,
                universe,
            );
            report.signal_volumes = None;
            result?;
        } else {
            report.mark_to_market(self.date, self.day);
        }
        Ok(report
            .snapshots
            .last()
            .expect("settlement records a snapshot"))
    }

    /// Advance once after all runs, or without trades to warm up. / 所有组合完成后推进一次，也可仅预热行情。
    pub fn finish(self) {
        let volumes = Arc::make_mut(&mut self.history.signal_volumes);
        for bar in self.day.values() {
            self.history.tape.append(&mut self.history.closes, bar);
            if let Some(volume) = volumes.get_mut(&bar.symbol) {
                *volume = bar.volume;
            } else {
                volumes.insert(bar.symbol.clone(), bar.volume);
            }
        }
        self.history.last = Some(self.date);
    }
}

/// A single unclosed lot and its original purchase fee. / 一笔未平仓头寸及其原始买入费用。
pub struct OpenPosition {
    pub symbol: String,
    pub quantity: f64,
    /// Actual purchase price including slippage and impact. / 含滑点与冲击的实际买入价。
    pub entry_price: f64,
    pub entry_fee: f64,
}

/// Return and drawdown in percent; only successful fills contribute fees.
/// 收益和回撤均为百分比，费用仅统计实际成交。
#[derive(Debug, Serialize)]
pub struct Metrics {
    pub return_pct: f64,
    pub drawdown_pct: f64,
    pub fills: usize,
    pub fees: f64,
}

impl Report {
    /// Create an empty portfolio. / 创建空仓组合。
    pub fn new(market: Market, initial: f64) -> Result<Self, String> {
        if !(0.01..=MAX_CAPITAL).contains(&initial) || money(initial) != initial {
            return Err("初始资金无效 / Invalid starting cash".into());
        }
        Ok(Self {
            market,
            previous: None,
            costs: BTreeMap::new(),
            execution_costs: ExecutionCosts::default(),
            signal_volumes: None,
            template: None,
            initial,
            cash: initial,
            holdings: BTreeMap::new(),
            orders: vec![],
            snapshots: vec![],
            events: vec![],
        })
    }

    /// Set price adjustments for subsequent fills, not existing positions.
    /// 设置后续成交的价格偏移，不改变现有持仓成本。
    pub fn set_execution_costs(&mut self, costs: ExecutionCosts) {
        self.execution_costs = costs;
    }

    /// Resume after a close. Earlier orders and snapshots are not reconstructed.
    /// 从收盘状态继续，不重建之前的订单和快照。
    pub fn resume(
        market: Market,
        initial: f64,
        cash: f64,
        date: NaiveDate,
        positions: impl IntoIterator<Item = OpenPosition>,
    ) -> Result<Self, String> {
        let mut report = Self::new(market, initial)?;
        if !cash.is_finite() || cash < 0.0 || money(cash) != cash {
            return Err("现金无效 / Invalid cash".into());
        }
        report.previous = Some(date);
        report.cash = cash;
        for position in positions {
            let cost = money(money(position.quantity * position.entry_price) + position.entry_fee);
            if report.holdings.len() >= MAX_SYMBOLS
                || !valid_symbol(&position.symbol)
                || !cost.is_finite()
                || cost <= 0.0
                || !(MIN_PRICE..=MAX_ENTRY_PRICE).contains(&position.entry_price)
                || position.quantity <= 0.0
                || position.entry_fee < 0.0
                || report.holdings.contains_key(&position.symbol)
            {
                return Err("持仓无效或重复 / Invalid or duplicate position".into());
            }
            report.costs.insert(position.symbol.clone(), cost);
            report.holdings.insert(position.symbol, position.quantity);
        }
        Ok(report)
    }

    /// Last valued close. / 最近估值日。
    pub fn last_date(&self) -> Option<NaiveDate> {
        self.previous
    }

    /// Summarize the recorded sessions relative to starting capital.
    /// 相对初始资金汇总本次记录的交易日。
    pub fn metrics(&self) -> Metrics {
        let mut peak = self.initial;
        let mut drawdown = 0.0_f64;
        let mut equity = self.initial;
        for snapshot in &self.snapshots {
            equity = snapshot.equity;
            peak = peak.max(equity);
            drawdown = drawdown.max((peak - equity) / peak);
        }
        let mut fills = 0;
        let mut fees = 0.0;
        for order in self.orders.iter().filter(|order| order.reason.is_none()) {
            fills += 1;
            fees += order.fee;
        }
        Metrics {
            return_pct: (equity - self.initial) / self.initial * 100.0,
            drawdown_pct: drawdown * 100.0,
            fills,
            fees: money(fees),
        }
    }
}
