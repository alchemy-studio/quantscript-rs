// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use super::{Prices, Holdings, Parameters, period};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) fn fields() -> Value {
    json!([period(
        "momentum",
        "动量周期（天）",
        "Momentum lookback (days)"
    )])
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    pub(super) momentum: usize,
}

impl Settings {
    pub(super) const DEFAULT: Self = Self { momentum: 20 };

    pub(super) fn valid(self) -> bool {
        (1..=Parameters::MAX_PERIOD).contains(&self.momentum)
    }

    pub(super) const fn lookback(self) -> usize {
        self.momentum + 1
    }

    pub(super) fn targets(
        self,
        history: &Prices,
        holdings: &Holdings,
        _started: bool,
    ) -> BTreeSet<String> {
        // 已持有标的尚不能排名时不换仓。
        // Don't switch to a different winner while the incumbent cannot be ranked.
        let ready = |series: &Vec<f64>| series.len() >= self.lookback();
        if holdings
            .keys()
            .any(|symbol| !history.get(symbol).is_some_and(ready))
        {
            return holdings.keys().cloned().collect();
        }
        history
            .iter()
            .filter(|(_, series)| ready(series))
            .map(|(symbol, series)| {
                let last = series.len() - 1;
                (symbol, series[last] / series[last - self.momentum])
            })
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(symbol, _)| symbol.clone())
            .into_iter()
            .collect()
    }

    pub(super) fn explain(self, buy: bool, closes: &[f64]) -> String {
        let change = (closes[0] / closes[self.momentum] - 1.0) * 100.0;
        let rank = if buy {
            "选为第一名"
        } else {
            "不再是第一名"
        };
        format!("{} 日涨幅 {change:+.2}%，{rank}", self.momentum)
    }
}
