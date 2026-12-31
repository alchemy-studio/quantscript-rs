// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

// RSI reversal / RSI 反转
let p_rsi_period = 14;
let p_rsi_buy = 30.0;
let p_rsi_sell = 70.0;
if bars <= p_rsi_period { return hold(); }
let strength = rsi(close, p_rsi_period);
if strength < p_rsi_buy {
    because(buy(), "RSI below buy threshold / RSI 低于买入阈值")
} else if strength > p_rsi_sell {
    because(sell_all(), "RSI above sell threshold / RSI 高于卖出阈值")
} else {
    hold()
}
