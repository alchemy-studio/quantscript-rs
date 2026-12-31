// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use super::{Prices, Holdings, Parameters, indicator_targets, period};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const SCALE: f64 = 100.0;
const STEP: f64 = 1.0 / SCALE;
const MAX_THRESHOLD: f64 = 100.0 - STEP;

fn threshold(key: &str, zh: &str, en: &str) -> Value {
    json!({"key":key, "zh":zh, "en":en, "min":STEP, "max":MAX_THRESHOLD, "step":STEP})
}

pub(super) fn fields() -> Value {
    json!([
        period("rsi_period", "RSI 周期（天）", "RSI period (days)"),
        threshold("rsi_buy", "买入阈值", "Buy threshold"),
        threshold("rsi_sell", "卖出阈值", "Sell threshold")
    ])
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    pub(super) rsi_period: usize,
    pub(super) rsi_buy: f64,
    pub(super) rsi_sell: f64,
}

fn valid_threshold(value: f64) -> bool {
    // 按步长缩放并舍入，以处理浮点误差。
    // Compare after rescaling: e.g. 0.29 * 100 is not exactly 29 in binary.
    (STEP..=MAX_THRESHOLD).contains(&value) && (value * SCALE).round() / SCALE == value
}

fn level(gains: f64, moves: f64) -> f64 {
    if moves == 0.0 {
        50.0
    } else {
        100.0 * gains / moves
    }
}

pub(crate) fn rsi(series: &[f64], period: usize) -> f64 {
    let (mut gains, mut losses) = (0.0, 0.0);
    for pair in series[series.len() - period - 1..].windows(2) {
        let delta = pair[1] - pair[0];
        gains += delta.max(0.0);
        losses += (-delta).max(0.0);
    }
    level(gains, gains + losses)
}

impl Settings {
    pub(super) const DEFAULT: Self = Self {
        rsi_period: 14,
        rsi_buy: 30.0,
        rsi_sell: 70.0,
    };

    pub(super) fn valid(self) -> bool {
        (1..=Parameters::MAX_PERIOD).contains(&self.rsi_period)
            && valid_threshold(self.rsi_buy)
            && valid_threshold(self.rsi_sell)
            && self.rsi_buy < self.rsi_sell
    }

    pub(super) const fn lookback(self) -> usize {
        self.rsi_period + 1
    }

    pub(super) fn targets(
        self,
        history: &Prices,
        holdings: &Holdings,
        _started: bool,
    ) -> BTreeSet<String> {
        indicator_targets(history, holdings, self.lookback(), |series, held| {
            let value = rsi(series, self.rsi_period);
            if held {
                value <= self.rsi_sell
            } else {
                value < self.rsi_buy
            }
        })
    }

    pub(super) fn explain(self, buy: bool, closes: &[f64]) -> String {
        let (mut gains, mut moves) = (0.0, 0.0);
        for pair in closes[..self.lookback()].windows(2) {
            let change = pair[0] - pair[1];
            gains += change.max(0.0);
            moves += change.abs();
        }
        let value = level(gains, moves);
        let (relation, threshold) = if buy {
            ("<", self.rsi_buy)
        } else {
            (">", self.rsi_sell)
        };
        format!("RSI{} {value:.2} {relation} {threshold}", self.rsi_period)
    }
}
