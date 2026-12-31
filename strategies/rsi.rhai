// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

// RSI reversal / RSI 反转
let period = 14;
if bars <= period { return hold(); }
let strength = rsi(close, period);
if strength < 30.0 {
    because(buy(), "RSI < 30")
} else if strength > 70.0 {
    because(sell_all(), "RSI > 70")
} else {
    hold()
}
