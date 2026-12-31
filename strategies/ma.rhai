// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

// Dual moving average / 双均线
let fast = 5;
let slow = 20;
if bars < slow {
    hold()
} else if sma(close, fast) > sma(close, slow) {
    because(buy(), "MA fast > slow")
} else {
    because(sell_all(), "MA fast <= slow")
}
