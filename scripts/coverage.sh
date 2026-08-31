#!/usr/bin/env bash

set -euo pipefail

cargo llvm-cov \
    --workspace \
    --ignore-filename-regex '(^|/)src/main\.rs$' \
    --fail-under-lines 100

cargo llvm-cov report --lcov --output-path coverage.lcov
