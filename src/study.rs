// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

//! Chronological holdout and one-factor diagnostics. / 按时间留出样本与单因素诊断。
use crate::{Day, ExecutionCosts, History, Market, NaiveDate, Program, Report, Strategy, Universe};
use serde::Serialize;

const FOLDS: usize = 3;
const TRAIN_PERCENT: usize = 70;
pub const MIN_BARS: usize = 30;

/// A fixed rule; no selection on the test period. / 固定规则，不按测试期表现选参。
pub struct Study<'a> {
    pub market: Market,
    pub initial: f64,
    pub universe: &'a Universe,
    pub costs: ExecutionCosts,
    pub source: &'a str,
    pub parameter: Option<&'a str>,
}

#[derive(Debug, Serialize)]
pub struct Fold {
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub bars: usize,
    pub return_pct: f64,
}

#[derive(Debug, Serialize)]
pub struct Scenario {
    pub value: f64,
    pub train_return_pct: f64,
    pub test_return_pct: f64,
}

#[derive(Debug, Serialize)]
pub struct Results {
    pub split_date: NaiveDate,
    pub train_bars: usize,
    pub test_bars: usize,
    pub train_return_pct: f64,
    pub test_return_pct: f64,
    pub folds: Vec<Fold>,
    pub sensitivity: Vec<Scenario>,
}

// Change only a numeric literal in the initial parameter block, never interpolate user code.
// 只替换开头参数块内的数值字面量，不插入用户提供的表达式。
fn variants(source: &str, name: &str) -> Result<Vec<(f64, Program)>, String> {
    let invalid = "Expected a positive numeric p_ parameter / 请选择正数 p_ 参数";
    if !name.starts_with("p_")
        || name.len() <= 2
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(invalid.into());
    }
    let mut offset = 0;
    let mut selected = None;
    for line in source.split_inclusive('\n') {
        let text = line.split("//").next().unwrap().trim();
        if !text.is_empty() {
            let Some((key, number)) = text.strip_suffix(';').and_then(|s| s.split_once('=')) else {
                break;
            };
            let mut tokens = key.split_whitespace();
            let (Some("let"), Some(key), None) = (tokens.next(), tokens.next(), tokens.next())
            else {
                break;
            };
            let literal = number.trim();
            if !key.starts_with("p_") || !literal.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                break;
            }
            if key == name {
                if selected.is_some() || literal.is_empty() {
                    return Err(invalid.into());
                }
                let start = offset + line.find('=').unwrap() + 1;
                selected = Some((start..start + number.len(), literal));
            }
        }
        offset += line.len();
    }
    let (range, literal) = selected.ok_or(invalid)?;
    let base = literal.parse::<f64>().map_err(|_| invalid)?;
    if !(0.0 < base && base <= 1e9) {
        return Err(invalid.into());
    }
    let mut programs = Vec::new();
    for step in -2..=2 {
        let value = if literal.contains('.') {
            base * f64::from(10 + step) / 10.0
        } else {
            base + f64::from(step) * (base / 10.0).round().max(1.0)
        };
        if value <= 0.0 {
            continue;
        }
        let mut variant = source.to_owned();
        if step != 0 {
            let replacement = if literal.contains('.') {
                format!("{value:?}")
            } else {
                format!("{value:.0}")
            };
            variant.replace_range(range.clone(), &replacement);
        }
        programs.push((
            if step == 0 { base } else { value },
            Program::compile(&variant)?,
        ));
    }
    Ok(programs)
}

impl Study<'_> {
    /// Each segment starts flat, sharing only past observations. `proceed` may cancel the run.
    /// 每段空仓起步，仅共享过去行情。调用方可通过 proceed 中止计算。
    pub fn run(
        &self,
        mut history: History,
        days: &[Day],
        mut proceed: impl FnMut() -> bool,
    ) -> Result<Results, String> {
        if days.len() < MIN_BARS {
            return Err("At least 30 bars required / 至少需要 30 根 K 线".into());
        }
        let train_bars = days.len() * TRAIN_PERCENT / 100;
        let test_bars = days.len() - train_bars;
        let fresh = || -> Result<Report, String> {
            let mut report = Report::new(self.market, self.initial)?;
            report.set_execution_costs(self.costs);
            Ok(report)
        };
        let original = Program::compile(self.source)?;
        let mut portfolio = fresh()?;
        let mut scenarios = Vec::new();
        if let Some(name) = self.parameter {
            for (value, program) in variants(self.source, name)? {
                scenarios.push((value, program, fresh()?, 0.0));
            }
        }
        let mut fold = fresh()?;
        let mut folds = Vec::with_capacity(FOLDS);
        let mut train_return_pct = 0.0;
        let mut split_date = None;
        let mut fold_start = None;
        for (index, day) in days.iter().enumerate() {
            if !proceed() {
                return Err("Study cancelled / 研究已中止".into());
            }
            let session = history.session(day)?;
            if index == train_bars {
                split_date = Some(session.date());
                train_return_pct = portfolio.metrics().return_pct;
                portfolio = fresh()?;
                for (_, _, account, train) in &mut scenarios {
                    *train = account.metrics().return_pct;
                    *account = fresh()?;
                }
            }
            session.settle_on(&mut portfolio, Strategy::Script(&original), self.universe)?;
            for (_, program, account, _) in &mut scenarios {
                session.settle_on(account, Strategy::Script(program), self.universe)?;
            }
            if index >= train_bars {
                let start = *fold_start.get_or_insert(session.date());
                session.settle_on(&mut fold, Strategy::Script(&original), self.universe)?;
                if index + 1 == train_bars + test_bars * (folds.len() + 1) / FOLDS {
                    folds.push(Fold {
                        start,
                        end: session.date(),
                        bars: fold.snapshots.len(),
                        return_pct: fold.metrics().return_pct,
                    });
                    fold = fresh()?;
                    fold_start = None;
                }
            }
            session.finish();
        }
        Ok(Results {
            split_date: split_date.ok_or("Missing holdout / 缺少留出样本")?,
            train_bars,
            test_bars,
            train_return_pct,
            test_return_pct: portfolio.metrics().return_pct,
            folds,
            sensitivity: scenarios
                .into_iter()
                .map(|(value, _, account, train_return_pct)| Scenario {
                    value,
                    train_return_pct,
                    test_return_pct: account.metrics().return_pct,
                })
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Bar;
    use chrono::Duration;

    #[test]
    fn holdout_starts_flat_and_future_prices_do_not_change_training() {
        let mut days: Vec<Day> = (0..41)
            .map(|i| {
                let date = NaiveDate::from_ymd_opt(2025, 1, 1).unwrap() + Duration::days(i);
                let price = 20.0 + i as f64;
                Day::from([(
                    "A".into(),
                    Bar {
                        symbol: "A".into(),
                        date,
                        open: price,
                        close: price,
                        low: price,
                        high: price,
                        volume: 5000.0,
                    },
                )])
            })
            .collect();
        let study = Study {
            market: Market::Us,
            initial: 10000.0,
            costs: ExecutionCosts::default(),
            universe: &Universe::default(),
            parameter: Some("p_period"),
            source: "// 参数 / Parameter\nlet p_period = 5;\nif bars > p_period { buy() } else { hold() }",
        };
        let run = |days: &[Day]| study.run(History::default(), days, || true).unwrap();
        let result = run(&days);
        assert_eq!((result.train_bars, result.test_bars), (28, 13));
        assert_eq!(
            result.folds.iter().map(|f| f.bars).collect::<Vec<_>>(),
            [4, 4, 5]
        );
        assert_eq!(result.folds[0].start, result.split_date);
        assert_eq!(result.folds[2].end, days[40]["A"].date);
        assert_eq!(result.sensitivity.len(), 5);
        assert_eq!(
            result.sensitivity[2].test_return_pct,
            result.test_return_pct
        );
        for day in &mut days[28..] {
            let bar = day.get_mut("A").unwrap();
            (bar.open, bar.high, bar.low, bar.close) = (10.0, 10.0, 10.0, 10.0);
        }
        let changed = run(&days);
        assert_eq!(changed.train_return_pct, result.train_return_pct);
        assert!(changed.test_return_pct.abs() < 0.1);
        assert!(study.run(History::default(), &days[..29], || true).is_err());
        assert!(study.run(History::default(), &days, || false).is_err());
        assert!(variants("let p_a = 1+2;", "p_a").is_err());
        assert!(variants("let p_a = 2;", "p_a; buy()").is_err());
        assert_eq!(variants("let p_a = 30.0;\nhold()", "p_a").unwrap().len(), 5);
    }
}
