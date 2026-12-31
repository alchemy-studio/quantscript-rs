# SPDX-License-Identifier: MIT
# Only dependency fetching needs the network. / 仅拉取构建依赖时需要网络。
FROM rust:1.92.0-slim-bookworm AS dependencies
ENV HOME=/home/tester CARGO_HOME=/home/tester/cargo
RUN mkdir -p /home/tester/source/src && chown -R 10001:10001 /home/tester
USER 10001:10001
WORKDIR /home/tester/source
COPY --chown=10001:10001 Cargo.toml Cargo.lock ./
RUN touch src/lib.rs && cargo fetch --locked
ENV CARGO_NET_OFFLINE=true

# Test the distributable crate, not the checkout. / 测试实际分发的源码包。
FROM dependencies AS package
COPY --chown=10001:10001 LICENSE README.md THIRD_PARTY.md ./
COPY --chown=10001:10001 src/ src/
COPY --chown=10001:10001 strategies/ strategies/
COPY --chown=10001:10001 examples/ examples/
COPY --chown=10001:10001 tests/ tests/
COPY --chown=10001:10001 docs/ docs/
RUN cargo package --frozen --no-verify && mkdir ../unpacked \
    && tar -xzf target/package/*.crate --strip-components=1 -C ../unpacked

# No bind mounts, credentials or network required. / 不需要挂载、凭据或网络。
FROM dependencies AS e2e
WORKDIR /home/tester/suite
COPY --from=package --chown=10001:10001 /home/tester/unpacked/ ./
COPY ci/test.sh /home/tester/test.sh
ENV CARGO_TARGET_DIR=/home/tester/target CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
ENTRYPOINT ["sh", "/home/tester/test.sh"]
