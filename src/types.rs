// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
/// Illustrative lot and fee rules. / 教学用交易单位及费用规则。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Market {
    Cn,
    Us,
    Crypto,
}

/// A complete daily bar. / 一根完整日线。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bar {
    pub symbol: String,
    pub date: NaiveDate,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume: f64,
}

/// Cash and equity after the close. / 收盘后现金和权益。
#[derive(Clone, Debug, Serialize)]
pub struct Snapshot {
    pub date: NaiveDate,
    pub cash: f64,
    pub equity: f64,
}

/// A simulated order; a reason indicates rejection. / 模拟订单，存在拒绝原因时未成交。
#[derive(Debug, Serialize)]
pub struct Order {
    pub signal_date: NaiveDate,
    pub date: NaiveDate,
    pub symbol: String,
    pub side: &'static str,
    pub quantity: f64,
    pub price: f64,
    pub fee: f64,
    pub reason: Option<&'static str>,
}
