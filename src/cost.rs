// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use crate::{MAX_PRICE, execution::money};

const BPS_PER_UNIT: f64 = 10_000.0;
const MAX_BPS: f64 = 500.0;
pub(crate) const MAX_ENTRY_PRICE: f64 = MAX_PRICE * (1.0 + 2.0 * MAX_BPS / BPS_PER_UNIT);

/// Adverse price adjustments in basis points, both zero by default.
/// 以基点表示的不利价格偏移，默认两项均为零。
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct ExecutionCosts {
    slippage_bps: f64,
    impact_bps: f64,
}

impl ExecutionCosts {
    /// Fixed slippage and maximum square-root impact, each in 0..=500 bps.
    /// 固定滑点和平方根冲击上限，各为 0 至 500 基点（含端点）。
    pub fn new(slippage_bps: f64, impact_bps: f64) -> Result<Self, String> {
        if !(0.0..=MAX_BPS).contains(&slippage_bps) || !(0.0..=MAX_BPS).contains(&impact_bps) {
            return Err("滑点和冲击须各为 0–500 基点 / Expected 0–500 bps per cost".into());
        }
        Ok(Self {
            slippage_bps,
            impact_bps,
        })
    }

    fn adjusted(open: f64, buy: bool, bps: f64) -> f64 {
        let shift = bps / BPS_PER_UNIT;
        open * if buy { 1.0 + shift } else { 1.0 - shift }
    }

    pub(crate) fn price(self, open: f64, quantity: f64, signal_volume: f64, buy: bool) -> f64 {
        let impact = if self.impact_bps == 0.0 || signal_volume <= 0.0 {
            self.impact_bps
        } else {
            self.impact_bps * (quantity / signal_volume).min(1.0).sqrt()
        };
        Self::adjusted(open, buy, self.slippage_bps + impact)
    }

    // Attribute rounded notional differences so the two costs reconcile to the fill.
    // 按舍入后的成交额差值分摊，使两项成本之和与成交额偏移一致。
    pub(crate) fn amounts(self, open: f64, quantity: f64, buy: bool, value: f64) -> (f64, f64) {
        let unadjusted = money(quantity * open);
        let fixed = money(quantity * Self::adjusted(open, buy, self.slippage_bps));
        (
            money((fixed - unadjusted).abs()),
            money((value - fixed).abs()),
        )
    }
}
