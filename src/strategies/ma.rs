// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use super::{Prices, Holdings, Parameters, indicator_targets, period};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) fn fields() -> Value {
    json!([
        period("ma_fast", "短均线（天）", "Fast MA (days)"),
        period("ma_slow", "长均线（天）", "Slow MA (days)")
    ])
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    pub(super) ma_fast: usize,
    pub(super) ma_slow: usize,
}

fn mean(prices: &[f64]) -> f64 {
    prices.iter().sum::<f64>() / prices.len() as f64
}

impl Settings {
    pub(super) const DEFAULT: Self = Self {
        ma_fast: 5,
        ma_slow: 20,
    };

    pub(super) fn valid(self) -> bool {
        self.ma_fast > 0 && self.ma_fast < self.ma_slow && self.ma_slow <= Parameters::MAX_PERIOD
    }

    pub(super) const fn lookback(self) -> usize {
        self.ma_slow
    }

    pub(super) fn targets(
        self,
        history: &Prices,
        holdings: &Holdings,
        _started: bool,
    ) -> BTreeSet<String> {
        indicator_targets(history, holdings, self.lookback(), |series, _| {
            let end = series.len();
            mean(&series[end - self.ma_fast..]) > mean(&series[end - self.ma_slow..])
        })
    }

    pub(super) fn explain(self, buy: bool, closes: &[f64]) -> String {
        let short = mean(&closes[..self.ma_fast]);
        let long = mean(&closes[..self.ma_slow]);
        let relation = if buy { ">" } else { "≤" };
        format!(
            "MA{} {short:.4} {relation} MA{} {long:.4}",
            self.ma_fast, self.ma_slow
        )
    }
}
