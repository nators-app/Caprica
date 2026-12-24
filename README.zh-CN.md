[English](README.md) | [한국어](README.ko.md) | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | [繁體中文](README.zh-TW.md) | **[免安装试玩演示](https://nators-app.github.io/Caprica/demo/)**

# Caprica

**一种开放的互动小说格式：0 次 AI 调用、0 服务器成本，也一定能玩到结局。**

一个 Caprica 故事就是一个声明式文件 `story.caprica.json`，里面包含确定性的分镜脚本、相互隔离的上下文图和一本规则账本。读者不需要账号、模型或服务器，在浏览器里离线就能玩到结局。拥有本地模型（Ollama、LM Studio、浏览器 WebGPU）或个人 API 密钥的玩家可以开启额外的场景，但故事本身从不依赖它们。本仓库中的校验器会在数据包发布之前证明这一点。

本仓库是 Caprica 中以 MIT 许可公开的部分：格式规范、安全校验器、一个五语言示例故事，以及一个可以直接游玩的网页演示。

## 10 秒开始游玩

打开[演示页面](https://nators-app.github.io/Caprica/demo/)，或者克隆仓库后双击 `demo/index.html`。它只是一个没有任何依赖的 HTML 文件，并通过内容安全策略（CSP）拦截了所有网络请求。

在演示中你可以：

- 从两个起点出发，把《深渊灯塔》玩到四种结局；
- 在游玩过程中一键切换 English、한국어、日本語、简体中文和繁體中文；
- 在游玩记录里看到 SHA-256 掷骰、OX 线索判定和规则生效的全过程；
- 预览五语言本地化表格，并下载为可直接用 Excel 打开的 CSV；
- 看到数据包的 SHA-256 内容地址在你自己的浏览器里完成校验。

## 仓库内容

| 路径 | 内容 |
| --- | --- |
| `docs/SPEC.md` | `caprica-story-v1` 与 `caprica-i18n-sheet-v1` 的规范、上限和错误码 |
| `schema/` | 故事数据包与本地化表格的 JSON Schema |
| `crates/caprica_validator` | 纯 Rust 校验器库，以及命令行工具 `caprica-validate` |
| `examples/` | 一个完整的五语言故事及其本地化表格 |
| `demo/index.html` | 免安装的网页播放器 |
| `scripts/` | CI 使用的演示交叉检查与仓库卫生检查 |

## 故事如何运作

**确定性的分镜脚本。** 故事是由分镜和结局组成的图。每个选项要么前往另一个分镜，要么触发一次判定。掷骰判定对 `种子 | 故事 | 分镜 | 选项 | 步数` 做 SHA-256 哈希，因此只要种子和选择相同，在任何运行环境中掷出的点数都相同。OX 判定只问一件事：玩家是否持有这些线索。

**隔离的上下文图。** 每个分镜都是一个节点，只点名它自己用到的字符串、属性和线索。运行环境接入模型时，只把这个分镜的数据交给模型，并用数据包声明的数据围栏包裹起来。故事文本是数据，而不是给模型的指令。

**规则账本。** 规则只需声明一次，之后每一步都会执行。`gate` 规则会在条件满足之前封锁带有指定标签的选项。`redirect` 规则会在条件成立的那一刻把玩家转到指定分镜。条件是一棵很小的 JSON 语法树，只能引用已声明的属性和线索。没有表达式字符串，没有脚本，也没有 `eval`。

## 运行同一个故事的三种方式

| 层级 | 运行位置 | 需要什么 | 增加什么 |
| --- | --- | --- | --- |
| 1. 免安装网页分镜 | 任意浏览器，一个 HTML 文件 | 什么都不需要。0 次 API 调用，0 台服务器 | 完整的故事和所有结局 |
| 2. 浏览器 WebGPU | 玩家的浏览器 | 支持 WebGPU 的设备，以及玩家自行下载的模型 | 可选的自由输入场景，计算在玩家自己的设备上完成 |
| 3. Caprica Studio 桌面端 | 玩家的电脑 | 玩家自己的 Ollama 或 LM Studio 模型，或自己的 API 密钥（BYOK） | 更丰富的可选场景和创作工具 |

第 1 层不是试用版。选项可以标记为 `tier: 2` 或 `tier: 3`，但校验器在检查“每个起点都能到达结局”时不会把这些选项计算在内。必须依靠模型才能通关的数据包会被拒绝。

本仓库提供的是第 1 层。第 2 层和第 3 层由独立的应用 Caprica Studio 提供。

## 用 Excel 翻译故事

本地化只用一张表，列为 `key, context, en, ko, ja, zh-CN, zh-TW`，保存为 CSV（UTF-8，带 BOM），所以用 Excel 打开不会乱码。如果你用 `.xlsx` 工作，请在校验前另存为“CSV UTF-8”。

这张表受术语表锁定。译者可以改写句子，但不能改动其中的机关：

- `{{user}}`、`{{stat.oil}}` 这样的属性键，以及 `{{clue.brass_key}}` 这样的线索 ID，在每种语言中都必须原样保留。
- `⟦P1⟧` 这样的保护标记也必须原样保留。
- 原文使用了锁定术语的地方，译文必须使用该语言对应的锁定写法。
- 单元格不能以 `=`、`+`、`-` 或 `@` 开头，否则电子表格会把它当作公式执行。

```sh
# 从故事导出表格
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json --export-i18n sheet.csv

# 对照故事检查翻译后的表格
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json --i18n sheet.csv

# 把表格写回故事（生成一个带有新内容地址的新文件）
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json --apply-i18n sheet.csv --out translated.caprica.json
```

## 校验数据包

```sh
cargo run -p caprica_validator -- examples/abyss_lighthouse_5lang.caprica.json
```

```
PASS  examples/abyss_lighthouse_5lang.caprica.json  (0 warnings)
  content_sha256  fc8b96bf4c904fb3d617e1c41d4c6543d191b0aafda2b32589d9d82e70bf9a70
  tier-1 proof    712 states explored, 4 endings reachable with 0 AI calls
    apprentice -> end_lost in 3 steps: shore/c_enter > hall/c_down > cave/c_voice:fail
    survivor -> end_lost in 3 steps: wreck/c_salvage > hall/c_down > cave/c_voice:fail
```

`caprica-validate` 会检查数据包是否满足以下条件：

- 不包含脚本、HTML、URL 协议载荷、控制字符或原型污染键；
- 体积、嵌套深度、节点数、选项数和条件复杂度都在固定上限之内；
- 条件只使用白名单内的语法树，并在燃料额度内求值；
- 内容与其 SHA-256 内容地址一致；
- 每种语言都完整保留了占位符和锁定术语；
- 为不可信文本声明了数据围栏，并且不要求必须使用模型；
- 每个起点仅凭第 1 层选项就能到达结局，并且不存在会让玩家卡死的状态。

最后一条不是简单的检查，而是证明。校验器会遍历 `(分镜, 属性, 线索)` 的所有可达状态，并为每个起点输出它找到的最短通关路径。

运行测试：`cargo test --workspace`。

## 创作者权利承诺

1. **故事属于作者。** 创作者保留其故事 100% 的著作权。本仓库的 MIT 许可只适用于格式、校验器和演示播放器，不适用于你的故事。以这种格式发布作品，不会让我们获得任何权利。
2. **许可由作者决定。** 每个数据包都有自己的 `license` 字段。示例故事采用 CC-BY-4.0，是因为它的作者这样选择。
3. **数据包是数据，不是程序。** `.caprica.json` 文件里不能包含代码：没有脚本，没有标记语言，没有表达式字符串。运行环境没有任何东西可以执行，所以故事无法在读者的设备上运行代码。
4. **格式始终开放。** 规范、Schema 和校验器都以 MIT 许可公开。不经过我们，你也可以校验、托管和游玩自己的故事。
5. **不绑定任何模型或服务器。** 因为每个故事都能在第 1 层通关，你的读者不需要账号、订阅或 API 密钥。

## Caprica Studio 核心创作者内测

Caprica Studio 是面向第 3 层的桌面创作与游玩环境，目前正面向小范围创作者进行内测。

- 本地模型或 API 额度由你自己提供。Studio 不转售模型使用权。
- 除非你自己发布，否则故事只保存在你的电脑上。
- 你可以自愿选择贡献匿名化的判定校准评分卡，它记录的是模型的裁决与规则账本的吻合程度。该功能默认关闭，并且不包含任何故事正文。

如需申请，请[提交一个 Issue](https://github.com/nators-app/Caprica/issues)，标题写 `Creator Beta`，并附上或描述一个已通过 `caprica-validate` 的数据包。

## 本仓库不包含的内容

Caprica Studio 及其故事服务器和判定校准引擎属于专有部分，不在这里公开。本仓库中的任何内容都不依赖它们：格式、校验器和演示本身就是完整的。

## 许可

本仓库的内容以 [MIT 许可](LICENSE)发布。Copyright (c) 2026 nators-app。示例故事《深渊灯塔》按其数据包中的声明采用 CC-BY-4.0。
