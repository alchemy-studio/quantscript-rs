#!/bin/sh
# Copyright (c) 2026 liweinan and QuantScript contributors / liweinan 和 QuantScript 贡献者
# SPDX-License-Identifier: MIT
set -eu

# Fail if packaging silently drops an integration suite or the license.
# 若打包遗漏集成测试或许可证，直接失败。
for item in LICENSE THIRD_PARTY.md tests/e2e.rs tests/replay.rs tests/simulation.rs tests/universe.rs; do
    test -s "$item" || { echo "Missing / 缺失: $item" >&2; exit 1; }
done
cargo test --frozen
cargo build --frozen --example backtest
binary="${CARGO_TARGET_DIR:-target}/debug/examples/backtest"

# Assert both the number of fills and cent-rounded equity, not just exit status.
# 除进程状态外，还要核对成交数和精确到分的期末权益。
check_run() {
    fills=$1
    equity=$2
    shift 2
    output=$("$binary" "$@")
    printf '%s\n' "$output"
    printf '%s\n' "$output" | grep -Fxq '合成行情 / Synthetic bars · 120 sessions / 交易日'
    printf '%s\n' "$output" | grep -Fxq "成交 / Fills: $fills · 期末权益 / Final equity: $equity"
}

check_run 9 17134.96
check_run 2 10041.91 strategies/hold.rhai
check_run 9 17134.96 strategies/ma.rhai
check_run 11 7881.48 strategies/rsi.rhai
check_run 11 11153.75 strategies/momentum.rhai

# Verify user files and process-level failures. / 验证自定义文件以及进程级失败状态。
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
printf '%s\n' 'hold()' > "$scratch/flat.rhai"
check_run 0 10000.00 "$scratch/flat.rhai"
printf '%s\n' 'if {' > "$scratch/syntax.rhai"
printf '%s\n' 'buy_percent(1.5)' > "$scratch/invalid.rhai"
for case_name in syntax invalid missing; do
    if "$binary" "$scratch/$case_name.rhai" > "$scratch/out" 2> "$scratch/err"; then
        echo "Unexpected success / 非预期成功: $case_name" >&2
        exit 1
    fi
    test ! -s "$scratch/out"
    grep -q '^Error:' "$scratch/err"
done
echo 'All checks passed / 全部验证通过'
