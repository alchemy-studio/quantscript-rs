// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

// Dual moving average / 双均线
let p_ma_fast = 5;
let p_ma_slow = 20;
if bars < p_ma_slow {
    hold()
} else if sma(close, p_ma_fast) > sma(close, p_ma_slow) {
    because(buy(), "MA fast > slow")
} else {
    because(sell_all(), "MA fast <= slow")
}
