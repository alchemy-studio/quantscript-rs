// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

use super::{Prices, Holdings};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) fn fields() -> Value {
    json!([])
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {}

impl Settings {
    pub(super) const DEFAULT: Self = Self {};

    pub(super) fn valid(self) -> bool {
        true
    }

    pub(super) const fn lookback(self) -> usize {
        0
    }

    pub(super) fn targets(
        self,
        history: &Prices,
        holdings: &Holdings,
        started: bool,
    ) -> BTreeSet<String> {
        if started {
            holdings.keys().cloned().collect()
        } else {
            history.keys().cloned().collect()
        }
    }

    pub(super) fn explain(self, _buy: bool, _closes: &[f64]) -> String {
        "首次按等权配置标的池".into()
    }
}
