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

mod cost;
mod execution;
mod replay;
mod script;
mod strategies;
pub mod study;
mod types;

pub use chrono::NaiveDate;
pub use cost::ExecutionCosts;
pub use replay::{History, Metrics, OpenPosition, Session, Strategy, Universe};
pub use script::{Event, MAX_BYTES, Program};
pub use strategies::{Model, Parameters, STRATEGIES, TEMPLATES};
pub use types::{Bar, Market, Order, Snapshot};

use serde::Serialize;
use std::{collections::BTreeMap, sync::Arc};

/// One bar per symbol, all on the same date. / 同一日期每个标的一根日线。
pub type Day = BTreeMap<String, Bar>;
type Prices = BTreeMap<String, Vec<f64>>;
type SignalVolumes = Arc<BTreeMap<String, f64>>;

/// Paper portfolio and audit trail. / 模拟组合与决策、订单、估值记录。
#[derive(Debug, Serialize)]
pub struct Report {
    #[serde(skip)]
    market: Market,
    #[serde(skip)]
    previous: Option<NaiveDate>,
    #[serde(skip)]
    costs: BTreeMap<String, f64>,
    #[serde(skip)]
    execution_costs: ExecutionCosts,
    #[serde(skip)]
    signal_volumes: Option<SignalVolumes>,
    #[serde(skip)]
    template: Option<(Model, Parameters, Arc<Program>)>,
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
}

// Bound arithmetic before sizing lots or rounding money. / 在计算手数和金额舍入前限定数值范围。
const MAX_CAPITAL: f64 = 1_000_000_000.0;
const MAX_PRICE: f64 = 1_000_000_000.0;
const MIN_PRICE: f64 = 1e-8;
const MAX_SYMBOLS: usize = 1_000;

impl<'a> Simulation<'a> {
    /// Start flat with positive, cent-denominated cash. / 从空仓开始，初始现金为正，精确到分。
    pub fn new(program: &'a Program, market: Market, initial: f64) -> Result<Self, String> {
        Ok(Self {
            program,
            report: Report::new(market, initial)?,
            history: History::default(),
        })
    }

    /// Apply to future fills only. / 仅影响后续成交。
    pub fn set_execution_costs(&mut self, costs: ExecutionCosts) {
        self.report.set_execution_costs(costs);
    }

    /// Process a complete session in date order. A rejected step changes no state.
    /// 按日期推进一个完整交易日。校验或求值失败时状态不变。
    pub fn step(&mut self, bars: impl IntoIterator<Item = Bar>) -> Result<&Snapshot, String> {
        self.step_on(bars, &Universe::default())
    }

    /// Supply the full feed; trade only selected symbols. / 输入完整行情，仅交易选中标的。
    pub fn step_on(
        &mut self,
        bars: impl IntoIterator<Item = Bar>,
        universe: &Universe,
    ) -> Result<&Snapshot, String> {
        let mut day = Day::new();
        for bar in bars {
            if day.len() >= MAX_SYMBOLS {
                return Err("标的数量超限 / Too many symbols".into());
            }
            if day.insert(bar.symbol.clone(), bar).is_some() {
                return Err("标的重复 / Duplicate symbol".into());
            }
        }
        let session = self.history.session(&day)?;
        let snapshot =
            session.settle_on(&mut self.report, Strategy::Script(self.program), universe)?;
        session.finish();
        Ok(snapshot)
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
