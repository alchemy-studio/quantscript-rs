// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use super::{Parameters, period};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub(super) fn fields() -> Value {
    json!([period(
        "momentum",
        "动量周期（天）",
        "Momentum lookback (days)"
    )])
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq)]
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
