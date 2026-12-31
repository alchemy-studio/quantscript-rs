// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use crate::{Bar, Day, ExecutionCosts, Market, Order, Report, Snapshot};
use chrono::NaiveDate;
use std::collections::{BTreeMap, BTreeSet};
const CN_COMMISSION: f64 = 0.0003;
const CN_MINIMUM: f64 = 5.0;
const CN_SELL_TAX: f64 = 0.0005;
const US_COMMISSION: f64 = 0.0001;
const CRYPTO_COMMISSION: f64 = 0.001;
const CENT: f64 = 0.01;

enum Trade {
    Buy { budget: f64 },
    SellAll,
}

pub(crate) fn money(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn commission(market: Market, value: f64, buy: bool) -> f64 {
    money(match market {
        Market::Cn => {
            (value * CN_COMMISSION).max(CN_MINIMUM) + if buy { 0.0 } else { value * CN_SELL_TAX }
        }
        Market::Us => value * US_COMMISSION,
        Market::Crypto => value * CRYPTO_COMMISSION,
    })
}

fn affordable(
    market: Market,
    budget: f64,
    open: f64,
    costs: ExecutionCosts,
    signal_volume: f64,
) -> f64 {
    if !budget.is_finite() || budget < CENT || open <= 0.0 {
        return 0.0;
    }
    let (lot, rate) = match market {
        Market::Cn => (100.0, CN_COMMISSION),
        Market::Us => (1.0, US_COMMISSION),
        Market::Crypto => (1e-8, CRYPTO_COMMISSION),
    };
    let fits = |units: f64| {
        let quantity = units * lot;
        let price = costs.price(open, quantity, signal_volume, true);
        let value = money(quantity * price);
        money(value + commission(market, value, true)) <= budget
    };
    if costs == ExecutionCosts::default() {
        // Preserve the original sizing rule for unadjusted fills. / 默认沿用原有手数计算。
        let maximum = if market == Market::Cn {
            budget - CN_MINIMUM
        } else {
            budget
        };
        let amount = maximum.min(budget / (1.0 + rate)).max(0.0);
        let mut units = (amount / open / lot).floor();
        let value = units * lot * open;
        if money(value) + commission(market, value, true) > budget {
            units = ((amount - CENT).max(0.0) / open / lot).floor();
        }
        if fits(units) {
            return units * lot;
        }
    }

    // Rounded debit is monotone in whole lots. Stop even beyond exact f64 integers.
    // 按分舍入后的支出随整手数单调不减。超出 f64 精确整数范围时也要终止。
    let mut lower = 0.0_f64;
    let mut upper = ((budget + CENT) / open / lot).ceil();
    loop {
        let units = lower.midpoint(upper).floor();
        if units <= lower || units >= upper {
            return lower * lot;
        }
        if fits(units) {
            lower = units;
        } else {
            upper = units;
        }
    }
}

impl Report {
    pub(crate) fn execute_targets(
        &mut self,
        signal_date: NaiveDate,
        day: &Day,
        targets: &BTreeSet<String>,
        sizes: &BTreeMap<String, f64>,
    ) {
        let exits: Vec<_> = self
            .holdings
            .keys()
            .filter(|s| !targets.contains(*s))
            .cloned()
            .collect();
        for symbol in exits {
            self.execute(signal_date, &day[&symbol], Trade::SellAll);
        }
        let entries: Vec<_> = targets
            .iter()
            .filter(|s| !self.holdings.contains_key(*s))
            .collect();
        let per_entry = self.cash / entries.len().max(1) as f64;
        for symbol in entries {
            let budget = (per_entry * sizes.get(symbol).copied().unwrap_or(1.0)).min(self.cash);
            self.execute(signal_date, &day[symbol], Trade::Buy { budget });
        }
    }

    /// 按收盘价估值并推进信号日期，不下单。
    /// Record closing equity and advance the signal date without placing orders.
    pub(crate) fn mark_to_market(&mut self, date: NaiveDate, day: &Day) {
        assert!(self.previous.is_none_or(|previous| previous < date));
        let value = self
            .holdings
            .iter()
            .map(|(symbol, quantity)| quantity * day[symbol].close)
            .sum::<f64>();
        self.snapshots.push(Snapshot {
            date,
            cash: self.cash,
            equity: money(self.cash + value),
        });
        self.previous = Some(date);
    }

    fn execute(&mut self, signal_date: NaiveDate, bar: &Bar, trade: Trade) {
        let signal_volume = self
            .signal_volumes
            .as_ref()
            .and_then(|volumes| volumes.get(&bar.symbol))
            .copied()
            .unwrap_or(0.0);
        let costs = self.execution_costs;
        let buy = matches!(trade, Trade::Buy { .. });
        let quantity = match trade {
            Trade::Buy { budget } => {
                affordable(self.market, budget, bar.open, costs, signal_volume)
            }
            Trade::SellAll => self.holdings[&bar.symbol],
        };
        let price = costs.price(bar.open, quantity, signal_volume, buy);
        let value = money(quantity * price);
        let fee = commission(self.market, value, buy);
        let debit = money(value + fee);
        let remaining = if buy {
            money(self.cash - debit)
        } else {
            money(self.cash + value - fee)
        };
        let reason = if bar.open <= 0.0 || bar.volume <= 0.0 {
            Some("停牌或无开盘价 / Suspended or missing open")
        } else if !remaining.is_finite()
            || quantity <= 0.0
            || value <= 0.0
            || (buy && remaining < 0.0)
        {
            Some("资金不足或低于最小交易量 / Insufficient cash or below lot size")
        } else if remaining < 0.0 {
            Some("余额不足支付手续费 / Insufficient cash for fees")
        } else {
            None
        };
        let (slippage, impact) = if reason.is_none() {
            self.cash = remaining;
            if buy {
                self.holdings.insert(bar.symbol.clone(), quantity);
                self.costs.insert(bar.symbol.clone(), debit);
            } else {
                self.holdings.remove(&bar.symbol);
                self.costs.remove(&bar.symbol);
            }
            costs.amounts(bar.open, quantity, buy, value)
        } else {
            (0.0, 0.0)
        };
        self.orders.push(Order {
            signal_date,
            date: bar.date,
            symbol: bar.symbol.clone(),
            side: if buy { "buy" } else { "sell" },
            quantity,
            price: if reason.is_none() { price } else { bar.open },
            fee: if reason.is_none() { fee } else { 0.0 },
            slippage,
            impact,
            reason,
        });
    }
}
