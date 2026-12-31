// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use crate::{Holdings, Prices};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(crate) use rsi::rsi as rsi_level;

// 注册名称、编译模块和可序列化标识，允许多模型共享一组参数。
// Each entry binds a public variant to a compiled module and its wire name.
// A backtest can override several strategies at once, so keep their settings together.
macro_rules! register {
    ($($variant:ident => $module:ident),+ $(,)?) => {
        $(mod $module;)+

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        /// Native signal generator. / 原生信号模型。
        pub enum Model {
            $($variant),+
        }

        const MODELS: &[Model] = &[$(Model::$variant),+];
        /// Stable model names. / 稳定的模型标识。
        pub const STRATEGIES: [&str; MODELS.len()] = [$(stringify!($module)),+];

        #[derive(Clone, Copy, Debug)]
        /// Validated model parameters. / 已验证的模型参数。
        pub struct Parameters {
            $($module: $module::Settings),+
        }

        impl Parameters {
            pub const DEFAULT: Self = Self {
                $($module: $module::Settings::DEFAULT),+
            };

            pub const fn lookback(self) -> usize {
                let mut window = 0;
                $(
                    let required = self.$module.lookback();
                    if required > window {
                        window = required;
                    }
                )+
                window
            }
        }

        impl Model {
            /// Resolve a stable model name. / 解析稳定的模型标识。
            pub fn named(name: &str) -> Option<Self> {
                STRATEGIES.iter().position(|candidate| *candidate == name).map(|i| MODELS[i])
            }

            /// Parameter metadata with bilingual labels. / 双语参数描述。
            pub fn fields(self) -> Value {
                match self {
                    $(Self::$variant => $module::fields()),+
                }
            }

            /// Default values for this model. / 模型默认参数。
            pub fn defaults(self) -> Value {
                match self {
                    $(Self::$variant => json!($module::Settings::DEFAULT)),+
                }
            }

            /// Validate a complete set of named fields. / 校验完整的命名参数。
            pub fn configure(self, settings: &Value) -> Option<Parameters> {
                // 只接收命名字段，拒绝位置数组。
                // Serde also accepts positional arrays for structs. Only accept named fields.
                settings.as_object()?;
                match self {
                    $(Self::$variant => {
                        let parsed = $module::Settings::deserialize(settings).ok()?;
                        parsed.valid().then_some(Parameters {
                            $module: parsed,
                            ..Parameters::DEFAULT
                        })
                    }),+
                }
            }

            /// Only closes through the signal date, newest first. / 截至信号日的收盘价，最近的在前。
            pub fn explain(self, buy: bool, closes: &[f64], params: Parameters) -> String {
                match self {
                    $(Self::$variant => {
                        let settings = params.$module;
                        if closes.len() < settings.lookback() {
                            return "历史信号数据不足".into();
                        }
                        settings.explain(buy, closes)
                    }),+
                }
            }

            pub(crate) fn targets_with(
                self,
                history: &Prices,
                holdings: &Holdings,
                started: bool,
                params: Parameters,
            ) -> BTreeSet<String> {
                match self {
                    $(Self::$variant => params.$module.targets(history, holdings, started)),+
                }
            }
        }
    };
}

register! {
    Hold => hold,
    Ma => ma,
    Rsi => rsi,
    Momentum => momentum,
}

impl Parameters {
    pub const MAX_PERIOD: usize = 250;

    pub fn new(
        ma_fast: Option<usize>,
        ma_slow: Option<usize>,
        rsi_period: Option<usize>,
        rsi_buy: Option<f64>,
        rsi_sell: Option<f64>,
        momentum: Option<usize>,
    ) -> Option<Self> {
        let mut params = Self::DEFAULT;
        params.ma.ma_fast = ma_fast.unwrap_or(params.ma.ma_fast);
        params.ma.ma_slow = ma_slow.unwrap_or(params.ma.ma_slow);
        params.rsi.rsi_period = rsi_period.unwrap_or(params.rsi.rsi_period);
        params.rsi.rsi_buy = rsi_buy.unwrap_or(params.rsi.rsi_buy);
        params.rsi.rsi_sell = rsi_sell.unwrap_or(params.rsi.rsi_sell);
        params.momentum.momentum = momentum.unwrap_or(params.momentum.momentum);
        (params.ma.valid() && params.rsi.valid() && params.momentum.valid()).then_some(params)
    }
}

fn period(key: &str, zh: &str, en: &str) -> Value {
    json!({"key":key, "zh":zh, "en":en, "min":1, "max":Parameters::MAX_PERIOD, "step":1})
}

// 历史不足时，不平掉已有仓位。
// A missing or short series gives no exit signal for an existing position.
fn indicator_targets(
    history: &Prices,
    holdings: &Holdings,
    window: usize,
    signal: impl Fn(&[f64], bool) -> bool,
) -> BTreeSet<String> {
    let mut targets = BTreeSet::new();
    for (symbol, series) in history {
        if series.len() >= window && signal(series, holdings.contains_key(symbol)) {
            targets.insert(symbol.clone());
        }
    }
    for symbol in holdings.keys() {
        if history
            .get(symbol)
            .is_none_or(|series| series.len() < window)
        {
            targets.insert(symbol.clone());
        }
    }
    targets
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registered_settings_are_complete_and_model_specific() {
        assert_eq!(STRATEGIES, ["hold", "ma", "rsi", "momentum"]);
        assert!(Model::named("unknown").is_none());
        assert_eq!(Model::Hold.defaults(), json!({}));
        for name in STRATEGIES {
            let model = Model::named(name).unwrap();
            let defaults = model.defaults();
            let fields = model.fields();
            let fields = fields.as_array().unwrap();
            assert_eq!(fields.len(), defaults.as_object().unwrap().len());
            assert!(model.configure(&defaults).is_some());
            assert!(model.configure(&json!([])).is_none());
            for field in fields {
                let key = field["key"].as_str().unwrap();
                assert!(defaults[key].is_number());
                assert!(field["zh"].is_string() && field["en"].is_string());
                let mut partial = defaults.clone();
                partial.as_object_mut().unwrap().remove(key);
                assert!(model.configure(&partial).is_none());
            }
            let mut extra = defaults;
            extra["unrelated"] = json!(1);
            assert!(model.configure(&extra).is_none());
        }
    }

    #[test]
    fn settings_enforce_periods_threshold_steps_and_ordering() {
        for invalid in [json!(0), json!(251), json!(1.5), json!("2"), json!(null)] {
            assert!(
                Model::Momentum
                    .configure(&json!({"momentum":invalid}))
                    .is_none()
            );
        }
        for fast in [0, 20, 21] {
            assert!(
                Model::Ma
                    .configure(&json!({"ma_fast":fast,"ma_slow":20}))
                    .is_none()
            );
        }
        let rsi = |buy: f64, sell: f64| {
            Model::Rsi.configure(&json!({"rsi_period":250,"rsi_buy":buy,"rsi_sell":sell}))
        };
        assert_eq!(rsi(0.01, 99.99).unwrap().lookback(), 251);
        assert!(rsi(0.29, 70.01).is_some());
        for (buy, sell) in [(0.0, 50.0), (20.001, 50.0), (50.0, 50.0), (60.0, 100.0)] {
            assert!(rsi(buy, sell).is_none());
        }
    }

    #[test]
    fn explanations_use_the_signal_window_newest_first() {
        let closes: Vec<_> = (1..=21).rev().map(f64::from).collect();
        let defaults = Parameters::DEFAULT;
        assert_eq!(
            Model::Hold.explain(true, &[], defaults),
            "首次按等权配置标的池"
        );
        assert_eq!(
            Model::Ma.explain(true, &closes, defaults),
            "MA5 19.0000 > MA20 11.5000"
        );
        assert_eq!(
            Model::Rsi.explain(false, &closes, defaults),
            "RSI14 100.00 > 70"
        );
        assert_eq!(
            Model::Momentum.explain(true, &closes, defaults),
            "20 日涨幅 +2000.00%，选为第一名"
        );
        let params =
            Parameters::new(Some(1), Some(2), Some(2), Some(30.25), None, Some(1)).unwrap();
        assert_eq!(
            Model::Ma.explain(false, &closes, params),
            "MA1 21.0000 ≤ MA2 20.5000"
        );
        assert_eq!(
            Model::Rsi.explain(true, &[1.0, 2.0, 3.0], params),
            "RSI2 0.00 < 30.25"
        );
        assert_eq!(
            Model::Momentum.explain(false, &closes, params),
            "1 日涨幅 +5.00%，不再是第一名"
        );
        for model in [Model::Ma, Model::Rsi, Model::Momentum] {
            assert_eq!(model.explain(true, &[1.0], params), "历史信号数据不足");
        }
    }
}
