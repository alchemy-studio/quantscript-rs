// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

// Momentum rotation / 动量轮动
let days = 20;
if bars <= days { hold() }
else { top_k(momentum(close, days), 1) }
