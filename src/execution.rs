// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use crate::{Bar, Day, Market, Order, Report, Snapshot};
use chrono::NaiveDate;
use std::collections::{BTreeMap, BTreeSet};
const CN_COMMISSION: f64 = 0.0003;
const CN_MINIMUM: f64 = 5.0;
const CN_SELL_TAX: f64 = 0.0005;
const US_COMMISSION: f64 = 0.0001;
const CRYPTO_COMMISSION: f64 = 0.001;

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

fn affordable(market: Market, budget: f64, price: f64) -> f64 {
    let (lot, rate) = match market {
        Market::Cn => (100.0, CN_COMMISSION),
        Market::Us => (1.0, US_COMMISSION),
        Market::Crypto => (1e-8, CRYPTO_COMMISSION),
    };
    let maximum = if market == Market::Cn {
        budget - CN_MINIMUM
    } else {
        budget
    };
    let amount = maximum.min(budget / (1.0 + rate)).max(0.0);
    let mut units = (amount / price / lot).floor();
    // 费用按分舍入后可能略超预算。
    // A rounded fee can exceed the unrounded allowance by a fraction of a cent.
    let value = units * lot * price;
    if money(value) + commission(market, value, true) > budget {
        units = ((amount - 0.01).max(0.0) / price / lot).floor();
    }
    units * lot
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
            self.execute(signal_date, &day[&symbol], false, self.holdings[&symbol]);
        }
        let entries: Vec<_> = targets
            .iter()
            .filter(|s| !self.holdings.contains_key(*s))
            .collect();
        let per_entry = self.cash / entries.len().max(1) as f64;
        for symbol in entries {
            let bar = &day[symbol];
            let budget = per_entry * sizes.get(symbol).copied().unwrap_or(1.0);
            let quantity = if bar.open > 0.0 {
                affordable(self.market, budget.min(self.cash), bar.open)
            } else {
                0.0
            };
            self.execute(signal_date, bar, true, quantity);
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

    fn execute(&mut self, signal_date: NaiveDate, bar: &Bar, buy: bool, quantity: f64) {
        let value = money(quantity * bar.open);
        let fee = commission(self.market, value, buy);
        let reason = if bar.open <= 0.0 || bar.volume <= 0.0 {
            Some("停牌或无开盘价 / Suspended or missing open")
        } else if quantity <= 0.0 || value <= 0.0 || (buy && money(value + fee) > self.cash) {
            Some("资金不足或低于最小交易量 / Insufficient cash or below lot size")
        } else if !buy && money(self.cash + value - fee) < 0.0 {
            Some("余额不足支付手续费 / Insufficient cash for fees")
        } else {
            None
        };
        if reason.is_none() {
            if buy {
                self.cash = money(self.cash - value - fee);
                self.holdings.insert(bar.symbol.clone(), quantity);
                self.costs.insert(bar.symbol.clone(), money(value + fee));
            } else {
                self.cash = money(self.cash + value - fee);
                self.holdings.remove(&bar.symbol);
                self.costs.remove(&bar.symbol);
            }
        }
        self.orders.push(Order {
            signal_date,
            date: bar.date,
            symbol: bar.symbol.clone(),
            side: if buy { "buy" } else { "sell" },
            quantity,
            price: bar.open,
            fee,
            reason,
        });
    }
}
