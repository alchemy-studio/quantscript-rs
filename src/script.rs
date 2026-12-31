// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use crate::{Bar, Day, History, Report};
use chrono::NaiveDate;

use rhai::{AST, Engine, EvalAltResult, ImmutableString, OptimizationLevel, Scope};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const MAX_PERIOD: usize = 250;
pub(crate) const WINDOW: usize = MAX_PERIOD + 1;
/// UTF-8 source limit in bytes. / UTF-8 源码字节上限。
pub const MAX_BYTES: usize = 4096;
const MAX_OPERATIONS: u64 = 1200;
const MAX_REASON: usize = 120;
type Evaluation<T> = Result<T, Box<EvalAltResult>>;

#[derive(Default)]
pub(crate) struct Tape {
    volumes: History,
    ranges: History,
}

impl Tape {
    // Append only after evaluating the previous close. / 前收盘信号计算完毕后再写入新行情。
    pub(crate) fn append(&mut self, history: &mut History, bar: &Bar) {
        let prices = history.entry(bar.symbol.clone()).or_default();
        let previous = prices.last().copied().unwrap_or(bar.close);
        let range = bar.high.max(previous) - bar.low.min(previous);
        for (values, next) in [
            (prices, bar.close),
            (
                self.volumes.entry(bar.symbol.clone()).or_default(),
                bar.volume,
            ),
            (self.ranges.entry(bar.symbol.clone()).or_default(), range),
        ] {
            values.push(next);
            if values.len() > WINDOW {
                values.remove(0);
            }
        }
    }
}

#[derive(Clone)]
struct Series(Arc<[f64]>);

fn window(series: &Series, n: i64, extra: usize) -> Evaluation<&[f64]> {
    if !(1..=MAX_PERIOD as i64).contains(&n) {
        return Err("周期须为 1–250 / Period must be 1–250".into());
    }
    let start = series
        .0
        .len()
        .checked_sub(n as usize + extra)
        .ok_or("历史不足，请用 bars 判断预热期 / Guard the warm-up with bars")?;
    Ok(&series.0[start..])
}

fn sma(series: Series, period: i64) -> Evaluation<f64> {
    Ok(window(&series, period, 0)?.iter().sum::<f64>() / period as f64)
}

fn ema(series: Series, period: i64) -> Evaluation<f64> {
    window(&series, period, 0)?;
    let alpha = 2.0 / (period + 1) as f64;
    Ok(series
        .0
        .iter()
        .skip(1)
        .fold(series.0[0], |avg, x| avg + alpha * (x - avg)))
}

#[derive(Clone)]
enum Intent {
    Keep,
    Enter(f64),
    Exit,
    Rank(f64, usize),
}

#[derive(Clone)]
struct Decision(Intent, String);

fn sandbox() -> Engine {
    // 不加载标准包、模块解析器、动态求值或宿主句柄。
    // No standard package, file/module resolver, dynamic evaluation or host handles.
    let mut engine = Engine::new_raw();
    engine
        .set_optimization_level(OptimizationLevel::None)
        .set_max_expr_depths(24)
        .set_max_variables(48)
        .set_max_string_size(256)
        .set_max_operations(MAX_OPERATIONS)
        .set_allow_looping(false)
        .set_allow_shadowing(false)
        .set_strict_variables(true);
    for name in [
        "eval", "print", "debug", "throw", "try", "catch", "Fn", "call", "curry",
    ] {
        engine.disable_symbol(name);
    }
    engine
        .register_fn("sma", sma)
        .register_fn("ema", ema)
        .register_fn("atr", sma)
        .register_fn(
            "macd",
            |s: Series, fast: i64, slow: i64| -> Evaluation<f64> {
                if fast >= slow {
                    return Err("MACD: fast < slow".into());
                }
                Ok(ema(s.clone(), fast)? - ema(s, slow)?)
            },
        )
        .register_fn("rsi", |s: Series, n: i64| -> Evaluation<f64> {
            Ok(rsi(window(&s, n, 1)?, n as usize))
        })
        .register_fn("momentum", |s: Series, n: i64| -> Evaluation<f64> {
            let values = window(&s, n, 1)?;
            if values[0] <= 0.0 {
                return Err("Zero base price".into());
            }
            Ok((values[n as usize] / values[0] - 1.0) * 100.0)
        })
        .register_fn("lag", |s: Series, n: i64| -> Evaluation<f64> {
            Ok(window(&s, n, 1)?[0])
        })
        .register_fn("hold", || Decision(Intent::Keep, String::new()))
        .register_fn("buy", || Decision(Intent::Enter(1.0), String::new()))
        .register_fn("buy_percent", |size: f64| -> Evaluation<Decision> {
            if !(size > 0.0 && size <= 1.0) {
                return Err("0 < buy_percent ≤ 1.0".into());
            }
            Ok(Decision(Intent::Enter(size), String::new()))
        })
        .register_fn("sell_all", || Decision(Intent::Exit, String::new()))
        .register_fn("top_k", |score: f64, k: i64| -> Evaluation<Decision> {
            if !score.is_finite() || !(1..=10).contains(&k) {
                return Err("top_k: finite score, 1 ≤ k ≤ 10".into());
            }
            Ok(Decision(Intent::Rank(score, k as usize), String::new()))
        })
        .register_fn(
            "because",
            |mut decision: Decision, reason: ImmutableString| -> Evaluation<Decision> {
                if reason.chars().any(char::is_control) || reason.chars().count() > MAX_REASON {
                    return Err("说明过长或含控制字符 / Invalid reason".into());
                }
                decision.1 = reason.to_string();
                Ok(decision)
            },
        );
    engine
}

/// Reusable compiled strategy without portfolio state. / 不含持仓状态的可复用编译结果。
pub struct Program {
    engine: Engine,
    ast: AST,
}

/// Intents by symbol, not fills. / 每个标的的交易意图，并非成交。
#[derive(Serialize, Debug)]
pub struct Event {
    pub signal_date: NaiveDate,
    pub date: NaiveDate,
    pub decisions: BTreeMap<String, String>,
}

impl Program {
    /// Parse source without executing a trade. / 解析源码，不执行交易。
    pub fn compile(source: &str) -> Result<Self, String> {
        if source.trim().is_empty() || source.len() > MAX_BYTES || source.contains('\0') {
            return Err("脚本须为 1–4096 字节 / Expected 1–4096 bytes".into());
        }
        let engine = sandbox();
        let mut scope = Scope::new();
        for name in [
            "symbol",
            "bars",
            "price",
            "close",
            "volume",
            "tr",
            "held",
            "invested",
            "return_pct",
            "cash",
        ] {
            scope.push_constant(name, ());
        }
        let ast = engine
            .compile_with_scope(&scope, source)
            .map_err(|e| e.to_string())?;
        Ok(Self { engine, ast })
    }

    fn decisions(
        &self,
        account: &Report,
        history: &History,
        tape: &Tape,
    ) -> Result<BTreeMap<String, Decision>, String> {
        let mut decisions = BTreeMap::new();
        let mut scores = Vec::new();
        let mut limit = None;
        for (symbol, closes) in history {
            let price = *closes.last().ok_or("Missing close")?;
            let held = account.holdings.contains_key(symbol);
            let pnl = if held {
                let cost = account
                    .costs
                    .get(symbol)
                    .filter(|cost| **cost > 0.0)
                    .ok_or("Missing entry cost")?;
                (price * account.holdings[symbol] / cost - 1.0) * 100.0
            } else {
                0.0
            };
            let mut scope = Scope::new();
            scope
                .push_constant("symbol", symbol.clone())
                .push_constant("bars", closes.len() as i64)
                .push_constant("price", price)
                .push_constant("close", Series(closes.as_slice().into()))
                .push_constant("volume", Series(tape.volumes[symbol].as_slice().into()))
                .push_constant("tr", Series(tape.ranges[symbol].as_slice().into()))
                .push_constant("held", held)
                .push_constant("invested", !account.holdings.is_empty())
                .push_constant("return_pct", pnl)
                .push_constant("cash", account.cash);
            let decision = self
                .engine
                .eval_ast_with_scope::<Decision>(&mut scope, &self.ast)
                .map_err(|e| format!("{symbol}: {e}"))?;
            if let Intent::Rank(score, k) = decision.0 {
                if limit.replace(k).is_some_and(|old| old != k) {
                    return Err("同一天须使用相同的 K / Inconsistent top_k".into());
                }
                scores.push((score, symbol));
            }
            decisions.insert(symbol.clone(), decision);
        }
        // Break ties by descending symbol. / 同分时按标的代码降序排列。
        scores.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(a.1)));
        for (rank, (score, symbol)) in scores.into_iter().enumerate() {
            let decision = decisions.get_mut(symbol).unwrap();
            decision.0 = if rank < limit.unwrap() {
                Intent::Enter(1.0)
            } else {
                Intent::Exit
            };
            decision.1 = format!("#{} · {:.4} {}", rank + 1, score, decision.1);
        }
        Ok(decisions)
    }

    pub(crate) fn settle(
        &self,
        account: &mut Report,
        date: NaiveDate,
        history: &History,
        tape: &Tape,
        day: &Day,
    ) -> Result<(), String> {
        if let Some(signal_date) = account.previous {
            // 先计算全部标的，任一错误都不改变当日资金。
            // Evaluate every symbol before changing cash. A single error cancels the batch.
            let results = self.decisions(account, history, tape)?;
            let mut targets = BTreeSet::new();
            let mut sizes = BTreeMap::new();
            let mut decisions = BTreeMap::new();
            for (symbol, Decision(intent, reason)) in results {
                let held = account.holdings.contains_key(&symbol);
                let keep = match intent {
                    Intent::Keep => held,
                    Intent::Enter(size) => {
                        sizes.insert(symbol.clone(), size);
                        true
                    }
                    Intent::Exit => false,
                    Intent::Rank(..) => unreachable!(),
                };
                if keep {
                    targets.insert(symbol.clone());
                }
                let action = match (held, keep) {
                    (false, true) => "BUY",
                    (true, false) => "SELL",
                    (true, true) => "HOLD",
                    (false, false) => "CASH",
                };
                decisions.insert(symbol, format!("{action} {reason}").trim_end().to_string());
            }
            account.execute_targets(signal_date, day, &targets, &sizes);
            account.events.push(Event {
                signal_date,
                date,
                decisions,
            });
        }
        account.mark_to_market(date, day);
        Ok(())
    }
}

fn level(gains: f64, moves: f64) -> f64 {
    if moves == 0.0 {
        50.0
    } else {
        100.0 * gains / moves
    }
}

fn rsi(series: &[f64], period: usize) -> f64 {
    let (mut gains, mut losses) = (0.0, 0.0);
    for pair in series[series.len() - period - 1..].windows(2) {
        let delta = pair[1] - pair[0];
        gains += delta.max(0.0);
        losses += (-delta).max(0.0);
    }
    level(gains, gains + losses)
}

/// Portable examples: hold, dual MA, RSI and momentum. / 示例：持有、双均线、RSI 和动量。
pub const TEMPLATES: [(&str, &str); 4] = [
    ("hold", include_str!("../strategies/hold.rhai")),
    ("ma", include_str!("../strategies/ma.rhai")),
    ("rsi", include_str!("../strategies/rsi.rhai")),
    ("momentum", include_str!("../strategies/momentum.rhai")),
];
