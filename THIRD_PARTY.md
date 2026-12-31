# 第三方软件与许可 / Third-party software and licenses

本仓库只发布项目源码、示例、测试和文档，不附带第三方库源码、编译产物或行情数据。根目录 [MIT 许可](LICENSE) 不改变第三方组件的版权或许可。QuantScript 是在 Rhai 上定义的策略接口，不是 Rhai 本身。

This repository distributes project source, examples, tests and documentation. It does not vendor third-party source, binaries or market data. The root [MIT license](LICENSE) does not change the copyright or licensing of any dependency. QuantScript is a strategy API built on Rhai, not Rhai itself.

## 直接依赖 / Direct dependencies

以下版本对应本次发布的 [Cargo.lock](Cargo.lock)。每个包均由其原作者及贡献者保留版权，原始声明和许可文本见对应版本的源码包。

Versions below refer to this revision of [Cargo.lock](Cargo.lock). The respective authors and contributors retain copyright. See the linked versioned source packages for their original notices and license texts.

- [Rhai 1.28.0](https://docs.rs/crate/rhai/1.28.0/source/) — 脚本解析与求值 / parsing and evaluation — `MIT OR Apache-2.0`.
- [Chrono 0.4.46](https://docs.rs/crate/chrono/0.4.46/source/) — 无时区交易日期 / timezone-free session dates — `MIT OR Apache-2.0`.
- [Serde 1.0.230](https://docs.rs/crate/serde/1.0.230/source/) — 日线和报告序列化 / bar and report serialization — `MIT OR Apache-2.0`.
- [Serde JSON 1.0.157](https://docs.rs/crate/serde_json/1.0.157/source/) — 模型参数与字段元数据 / model settings and field metadata — `MIT OR Apache-2.0`.

## 间接依赖与再分发 / Transitive dependencies and redistribution

不要把整个依赖树标记为 MIT。锁文件包含可选平台和构建依赖，并非每个目标都包含所有包。以下声明值得单独注意：

Do not label the entire dependency tree as MIT. The lockfile includes target-specific and build dependencies; not all packages ship on every target. In particular:

- Rhai → [smartstring 1.0.1](https://docs.rs/crate/smartstring/1.0.1/source/) — `MPL-2.0+`。分发包含该组件的可执行文件时，应告知接收方如何获得对应的 MPL 覆盖源码，包括对这些文件的修改。When distributing executables containing this component, tell recipients how to obtain the corresponding MPL-covered source, including changes to covered files. [MPL 2.0 §3](https://www.mozilla.org/en-US/MPL/2.0/).
- [unicode-ident 1.0.27](https://docs.rs/crate/unicode-ident/1.0.27/source/) — `(MIT OR Apache-2.0) AND Unicode-3.0`。另需考虑 Unicode 数据许可声明。The Unicode data notice is additional to the code license.
- [tiny-keccak 2.0.2](https://docs.rs/crate/tiny-keccak/2.0.2/source/) — `CC0-1.0`。构建链依赖。Build-chain dependency.
- [r-efi 7.2.0](https://docs.rs/crate/r-efi/7.2.0/source/) — `MIT OR Apache-2.0 OR LGPL-2.1-or-later`。目标相关，可选择声明允许的许可之一。Target-specific, with a choice of licenses.

用以下命令核对当前平台的依赖树和锁定的许可元数据。若再分发编译产物，请针对实际目标、特性和版本收集上游版权声明、许可文本和必要的源码信息；本页不是二进制发行版的完整声明包。

Use these commands to inspect the current target's tree and locked license metadata. If redistributing binaries, collect upstream notices, license texts and required source information for your exact target, features and versions. This page is not a complete binary distribution notice bundle.

```sh
cargo tree --locked
cargo metadata --locked --format-version 1 |
  jq -r '.packages[] | select(.source != null) | [.name, .version, .license, .repository] | @tsv'
```
