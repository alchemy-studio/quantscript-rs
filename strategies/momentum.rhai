// Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
// SPDX-License-Identifier: MIT

// Momentum rotation / 动量轮动
let p_momentum = 20;
if bars <= p_momentum { hold() }
else { top_k(momentum(close, p_momentum), 1) }
