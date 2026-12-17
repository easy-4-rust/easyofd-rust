# Superpowers 规格体系索引

> easyofd-rust 的规格事实源（对齐 liteflow `docs/superpowers` 结构）。

## 当前 Rust 兼容性要求

工作区最低支持 Rust 1.90，满足 `printpdf` 的字体布局依赖 `azul-layout` 的编译要求。版本以 [Cargo.toml](../../Cargo.toml) 为准。

CI 在 Linux、macOS、Windows 上验证 Rust 1.90 和 stable，并保留格式、基准构建、覆盖率及 PDF 保真回归检查。无锁文件的下游依赖解析也使用当前最低版本。

## 时间类型与依赖审计

OFD 文档的无时区日期时间使用 `time::PlainDateTime`。证书、CRL、电子印章和时间戳的公开 UTC 时间使用 `time::UtcDateTime`。

迁移保留 OFD 原始日期文本、已有日期格式与时区归一规则、签章的 DER UTC 时间编码和本地签章时间。生产与 Fuzz 依赖均移除 `chrono`，并在 Rust 1.90 下验证工作区回归、Fuzz 构建和无豁免依赖审计。

## 当前增量任务（2026-10-14）

依据 OFDRW `7459e350` → `84e9eb26` 的净差异补充任务；Java 项目版本仍为 2.4.0。已按用户追加授权实施并完成本地验证；跨平台CI与MSRV1.88已通过，两计划ARCHIVED。不覆盖下方历史验收记录。

| 计划 | 范围 | 状态 |
|---|---|---|
| [ofdrw-text-rendering-alignment](plans/2026-10-14-ofdrw-text-rendering-alignment.md) | 绘制元数据、CTM逐字定位、PDF、SVG/PNG描边、固定上游回归；6任务/30步骤 | ARCHIVED；30/30完成，六矩阵CI通过 |
| [bc185-interoperability](plans/2026-10-14-bc185-interoperability.md) | BC1.85双向签章/PKCS#12互操作；2任务/10步骤 | ARCHIVED；两任务及追加修复完成，整体CI门禁通过 |

增量规格：[ofdrw-upstream-alignment](specs/2026-10-14-ofdrw-upstream-alignment.md)。执行遵循关联规格与TDD，先核对当前分支和源码，再从未完成任务继续；不得将类型覆盖或旧roundtrip成绩作为新输出行为验收。

## 当前状态（2026-08-12）

**全部 7 个历史计划已归档**：76/77 任务完全达标（98.7%），唯一 🟡 项（覆盖率
93.19% vs Phase 0 记录 94.14%）经定案为分母扩大非回归（12→18 crate），非缺陷。
两项核对遗留（unsafe 门禁继承失效、lints 分散）已于 commit `d32ffdc` 修复。

## plans/（历史实施计划，全部 ✅ ARCHIVED）

| 计划 | 内容 | 验证证据 |
|---|---|---|
| [phase0-foundation](plans/2026-08-12-phase0-foundation.md) | v0.1.0~v0.5.0 基础读写/流式写入 | 18 crate workspace |
| [phase1-route1-xml-element-tree](plans/2026-08-12-phase1-route1-xml-element-tree.md) | Route 1 全元素树迁移 | xml_element.rs + 40 类，roundtrip 60/60 |
| [phase2-type-coverage](plans/2026-08-12-phase2-type-coverage.md) | 类型覆盖 99.4%（484/487） | itext_exclusions.rs 文档化 |
| [phase3-bidirectional-verification](plans/2026-08-12-phase3-bidirectional-verification.md) | 双向验证字节级对齐 | roundtrip_diff: 0 ZIP + 0 XML |
| [phase4-p0p4-gap-fill](plans/2026-08-12-phase4-p0p4-gap-fill.md) | P0-P4 缺口补齐 | SES V1/V4/V5 + 5 容器 + 布局引擎 |
| [phase5-production-readiness](plans/2026-08-12-phase5-production-readiness.md) | 生产就绪 | 4 fuzz target + 5 CI workflows |
| [phase6-branch-governance](plans/2026-08-12-phase6-branch-governance.md) | dev/main 分支治理 | 15 Dependabot PR 处理完毕 |

## specs/（活文档）

| 规格 | 内容 |
|---|---|
| [v1.0.0-version-plan-design](specs/2026-08-12-v1.0.0-version-plan-design.md) | v1.0.0 发布定义 + v1.1/v1.2/v2.0 候选方向 |
| [tech-roadmap-status-verification](specs/2026-08-12-tech-roadmap-status-verification.md) | tech-roadmap 旧条目 vs 实际状态核对 |

## 新变更的工作流

1. 变更前：先读本 README 与相关 spec
2. 新计划：`plans/YYYY-MM-DD-<主题>.md`（对齐 liteflow 命名）
3. 完成门禁：任务勾选 ≠ 完成，必须附实际命令输出（test/roundtrip/clippy）
4. 归档：全部任务实测通过后，状态行追加 `ARCHIVED` 并更新本索引

实际验证与边界：[ofdrw-upstream-alignment-verification](../ofdrw-upstream-alignment-verification.md)。

2026-10-14上游对齐两计划已ARCHIVED，六矩阵CI通过；完整证据及验收边界见上述验证报告。

## 服务端生产验收（2026-10-14）

[生产验收计划](plans/2026-10-14-production-readiness.md)：ARCHIVED；Task1–6全部完成，代码9ba5d3f的CI/Coverage/Security/Fuzz通过；事实源为[生产验收规格](specs/2026-10-14-production-readiness.md)，证据与部署约束见[服务端验收](../server-production-readiness.md)。

## 无豁免依赖治理（2026-10-14）

[计划](plans/2026-10-14-dependency-remediation.md)：ARCHIVED；PDF及字体迁移完成，代码8dd0bbf六矩阵CI/Coverage/Security/Fuzz全部通过，审计无例外。[规格](specs/2026-10-14-dependency-remediation.md)，[验证报告](../dependency-remediation-verification.md)。
