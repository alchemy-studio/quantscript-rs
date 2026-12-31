// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

//! QuantScript: close-to-next-open simulation. / QuantScript：收盘决策、下一期开盘模拟撮合。
//!
//! ```
//! use quantscript::{Bar, Market, NaiveDate, Program, Simulation};
//! let strategy = Program::compile("if held { hold() } else { buy() }")?;
//! let mut sim = Simulation::new(&strategy, Market::Us, 1_000.0)?;
//! for day in 1..=2 {
//!     sim.step([Bar {
//!         symbol: "DEMO".into(), date: NaiveDate::from_ymd_opt(2026, 6, day).unwrap(),
//!         open: 10.0, high: 11.0, low: 9.5, close: 10.5, volume: 500.0,
//!     }])?;
//! }
//! assert_eq!(sim.report().orders.len(), 1);
//! # Ok::<(), String>(())
//! ```

#![forbid(unsafe_code)]

mod execution;
mod script;
mod types;

pub use chrono::NaiveDate;
pub use script::{Event, MAX_BYTES, Program, TEMPLATES};
pub use types::{Bar, Market, Order, Snapshot};

use script::Tape;
use serde::Serialize;
use std::collections::BTreeMap;

type Day = BTreeMap<String, Bar>;
type History = BTreeMap<String, Vec<f64>>;

/// Paper portfolio and audit trail. / 模拟组合与决策、订单、估值记录。
#[derive(Debug, Serialize)]
pub struct Report {
    #[serde(skip)]
    market: Market,
    #[serde(skip)]
    previous: Option<NaiveDate>,
    #[serde(skip)]
    costs: BTreeMap<String, f64>,
    pub initial: f64,
    pub cash: f64,
    pub holdings: BTreeMap<String, f64>,
    pub orders: Vec<Order>,
    pub snapshots: Vec<Snapshot>,
    pub events: Vec<Event>,
}

/// One independent run. The caller supplies the calendar and bars.
/// 独立模拟实例，交易日历与日线由调用方提供。
pub struct Simulation<'a> {
    program: &'a Program,
    report: Report,
    history: History,
    tape: Tape,
}

// Bound arithmetic before sizing lots or rounding money. / 在计算手数和金额舍入前限定数值范围。
const MAX_CAPITAL: f64 = 1_000_000_000.0;
const MAX_PRICE: f64 = 1_000_000_000.0;
const MIN_PRICE: f64 = 1e-8;
const MAX_SYMBOLS: usize = 1_000;

impl<'a> Simulation<'a> {
    /// Start flat with positive, cent-denominated cash. / 从空仓开始，初始现金为正，精确到分。
    pub fn new(program: &'a Program, market: Market, initial: f64) -> Result<Self, String> {
        if !(0.01..=MAX_CAPITAL).contains(&initial) || (initial * 100.0).round() / 100.0 != initial
        {
            return Err("初始资金无效 / Invalid starting cash".into());
        }
        Ok(Self {
            program,
            report: Report {
                market,
                previous: None,
                costs: BTreeMap::new(),
                initial,
                cash: initial,
                holdings: BTreeMap::new(),
                orders: vec![],
                snapshots: vec![],
                events: vec![],
            },
            history: History::new(),
            tape: Tape::default(),
        })
    }

    /// Process a complete session in date order. A rejected step changes no state.
    /// 按日期推进一个完整交易日。校验或求值失败时状态不变。
    pub fn step(&mut self, bars: impl IntoIterator<Item = Bar>) -> Result<&Snapshot, String> {
        let mut day = Day::new();
        for bar in bars {
            if day.len() >= MAX_SYMBOLS {
                return Err("标的数量超限 / Too many symbols".into());
            }
            if bar.symbol.trim().is_empty()
                || bar.symbol.len() > 128
                || bar.symbol.chars().any(char::is_control)
                || !(MIN_PRICE..=MAX_PRICE).contains(&bar.low)
                || !(bar.low..=MAX_PRICE).contains(&bar.high)
                || !(bar.low..=bar.high).contains(&bar.open)
                || !(bar.low..=bar.high).contains(&bar.close)
                || !bar.volume.is_finite()
                || bar.volume < 0.0
            {
                return Err("日线数据无效 / Invalid daily bar".into());
            }
            if day.insert(bar.symbol.clone(), bar).is_some() {
                return Err("标的重复 / Duplicate symbol".into());
            }
        }
        let date = day.values().next().ok_or("缺少日线 / Empty session")?.date;
        if self.report.previous.is_some_and(|last| last >= date)
            || day.values().any(|bar| bar.date != date)
        {
            return Err("交易日期不一致或未递增 / Mixed or non-increasing dates".into());
        }
        if !self.history.is_empty() && !self.history.keys().eq(day.keys()) {
            return Err("标的池发生变化 / Symbol set changed".into());
        }
        self.program
            .settle(&mut self.report, date, &self.history, &self.tape, &day)?;
        for bar in day.values() {
            self.tape.append(&mut self.history, bar);
        }
        Ok(self
            .report
            .snapshots
            .last()
            .expect("settlement records a snapshot"))
    }

    /// Inspect a running simulation. / 查看运行中的模拟结果。
    pub fn report(&self) -> &Report {
        &self.report
    }

    /// Take the final report without copying. / 取出最终报告，不复制数据。
    pub fn into_report(self) -> Report {
        self.report
    }
}
