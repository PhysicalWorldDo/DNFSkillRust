<a name="readme-top"></a>
<h1 align="center">DNFSkillRust</h1>

<p align="center"><strong>用 Rust 复刻《地下城与勇士》的技能逻辑与战斗表现</strong></p>

<p align="center">
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square">
  <a href="Cargo.toml"><img alt="Rust 1.96+" src="https://img.shields.io/badge/Rust-1.96%2B-B24A28?style=flat-square&amp;logo=rust"></a>
  <a href="LICENSE"><img alt="GPL-3.0-only" src="https://img.shields.io/badge/License-GPL--3.0--only-287A59?style=flat-square"></a>
</p>

<p align="center">
  <a href="https://github.com/PhysicalWorldDo/DNFSkillRust/releases/latest/download/DNFSkillRust.exe"><strong>下载 Windows x64</strong></a> ·
  <a href="https://github.com/PhysicalWorldDo/DNFSkillRust/releases">版本记录</a> ·
  <a href="#快速开始">快速开始</a> ·
  <a href="#练习血气之刃">试一招</a> ·
  <a href="#操作指南">操作指南</a> ·
  <a href="#常见问题">常见问题</a> ·
  <a href="#从源码构建">源码构建</a> ·
  <a href="#技能实现">技能实现</a>
</p>

**DNFSkillRust** 是一个非官方的 DNF 技能复刻项目。从输入指令到收招，**Rust** 负责技能施放、动作衔接、命中判定和伤害结算。**DNFScript** 是项目自定义的技能脚本语言，用来描述逐帧动作、判定框、特效和音效。

在 Windows 本地训练房里，你可以练习技能指令、对比 VP 形态、编排连招，也可以[无窗口回放](#无窗口验证)。程序内嵌技能脚本，只读加载本地图片和音效 NPK，无需启动游戏客户端。

**试一招**　普通形态的[血气之刃](#练习血气之刃)刺中沙袋时会提前爆炸，空挥时却要等到突刺末端。换成 VP2，还能在爆炸前把附近的活动靶吸过来。想知道这几种结果是怎么实现的？可以直接看[对应的脚本和 Rust 代码](#技能实现)。

| 职业范围 | 可试炼或观察联动 | 仅供查阅 |
| :--- | ---: | ---: |
| 16 个大职业 · 69 个职业分支 | 2,344 条 | 1,160 条 |

共 **3,504 条技能记录**，按大职业、转职和技能编号区分。多个转职可以共用同一招。另有 67 条「技能连招」预设记录，单独统计。

## 快速开始

> [!IMPORTANT]
> **进入训练房需要 115us 版本的图片和音效 NPK。** 仓库不附带游戏资源，请自行合法取得。没有资源包也能[从源码构建](#从源码构建)、[查询技能和运行回放测试](#无窗口验证)。

1. **准备程序。** 下载 [DNFSkillRust.exe](https://github.com/PhysicalWorldDo/DNFSkillRust/releases/latest/download/DNFSkillRust.exe)，放在可写的文件夹里。可用 PowerShell 执行 `Get-FileHash .\DNFSkillRust.exe -Algorithm SHA256`，与[同版发布页](https://github.com/PhysicalWorldDo/DNFSkillRust/releases/latest)的 `SHA256SUMS.txt` 核对。也可以[从源码构建](#从源码构建)。
2. **下载资源包。** 从[百度网盘下载 resources.7z](https://pan.baidu.com/s/1yvzorKDBZKjIZQVZHK3dOA?pwd=wquq)（提取码 `wquq`），解压到与 `DNFSkillRust.exe` 同级的 `resources` 文件夹中。解压后应能看到 `resources/115us/`。已有 115us 图片和音效 NPK 可跳过此步。
3. **启动程序。** 双击 EXE。若出现「资源目录」，为「图片 NPK」和「音效 NPK」分别选择**直接存放 NPK 文件**的文件夹，点击「保存并进入试炼」。两个文件夹可以放在不同磁盘上。
4. **试放技能。** 首次使用默认配栏时，角色为狂战士。按 <kbd>A</kbd> 施放血气之刃，按 <kbd>K</kbd> 打开技能页。想换职业，点顶部的「切换职业」。

**从 v0.1.0 升级后要试用女蓝拳？** 请先更新资源包，或在原目录补齐新增的 52 个图片 NPK 和 3 个声音 NPK。觉醒演出使用图片包内的动画帧，无需另装 BK2 视频。

<details>
<summary><strong>默认目录、换电脑和保留配栏</strong></summary>

按下面的结构放置资源即可自动识别。保留 NPK 原文件名。使用自选目录时，文件夹名称不限。

```text
DNFSkillRust.exe
resources/
└── 115us/
    ├── ImagePacks2/    图片 NPK
    └── SoundPacks/     音效 NPK
```

进入试炼后可按 <kbd>F1</kbd> →「资源目录…」，点「浏览…」选择文件夹，再点「保存并应用」。点击「恢复默认目录」可恢复两项默认路径。加载或保存失败时，当前试炼会保留。

程序把个人设置保存在 EXE 旁边。升级时可只替换 EXE。

| 文件 | 换电脑时怎么处理 |
| --- | --- |
| `DNFSkillRust.skills.json` | 想保留每个职业的技能栏、形态、连招顺序和上次选择的职业，就一起复制。 |
| `DNFSkillRust.keys.json` | 保存自定义键位后生成。所有职业共用，换电脑时可一起复制。 |
| `DNFSkillRust.paths.json` | 同盘优先保存相对路径，基准是 EXE 目录。跨盘保存绝对路径，盘符变化后重新选择即可。 |

</details>

## 练习血气之刃

按 <kbd>K</kbd> →「切换职业」，在男鬼剑士一行点「狂战士」。在主动技能列表中选「血气之刃」，也可以直接点击默认配栏下排第一格。选择右侧的形态，点「播放演示」看一遍。已装入技能栏的招式会同步切换形态。

按 <kbd>F5</kbd> 回到自由试炼。用默认键位按 <kbd>A</kbd>，收招后按 <kbd>Backspace</kbd> 刷新冷却，再依次点按 <kbd>←</kbd> <kbd>←</kbd> <kbd>→</kbd> + <kbd>Z</kbd>。每次按键间隔不超过 350 毫秒。两种输入共用技能形态和冷却。

| 形态 | 在训练房里试什么 | 观察重点 |
| --- | --- | --- |
| 普通 | 对着沙袋施放，再点右上角「切换空场」试一次 | 命中时提前爆炸，空挥时到突刺末端才爆炸 |
| VP1 | 留在空场，观察出刺和爆炸的先后 | 出刺即爆炸，范围扩大 50%，空爆后剩余冷却为 3 秒 |
| VP2 | 按 <kbd>F1</kbd> 选「活动靶」，调整目标距离 | 范围内的活动靶先被吸附，随后爆炸。换成固定沙袋对比，沙袋不会移动 |

> [!TIP]
> 想看原地刺击？先按 <kbd>A</kbd>，在凝剑时按住角色朝向的反方向，保持到出刺。下一次不按方向键，对比两次停下的位置。

## 操作指南

在职业试炼或技能页按 <kbd>F2</kbd> 打开「键位设置」。点击要改的操作或技能格，按下新键，再点「保存并应用」。如果新键已占用，两个操作会交换按键。例如把「向左」改成 <kbd>A</kbd>，原来用 <kbd>A</kbd> 的下排第一个技能格就改用 <kbd>←</kbd>。蓝色标出待保存的改动。

可修改四个方向、普攻、跳跃、关联动作、技能指令、手动演练、受击 / 柔化和两排共 14 个技能格。每项绑定一个键，左右 <kbd>Shift</kbd>、<kbd>Ctrl</kbd>、<kbd>Alt</kbd> 均可独立使用。技能格上的 L 和 R 分别表示左、右，悬停可看全名。默认两侧 Shift 都可以模拟受击或柔化。改动任一侧后，以键位页的分配为准。

录入时按 <kbd>Esc</kbd> 取消本次录入，再按一次放弃本页修改。「恢复默认键位」也要保存才生效，所有职业的配栏、形态和连招保持不变。

下表和指令示例使用默认键位。改键后请以试炼界面和技能页的提示为准。

| 默认按键 | 作用 |
| --- | --- |
| <kbd>K</kbd> | 打开或关闭技能页，切换职业、查指令、调整技能栏 |
| <kbd>F1</kbd> | 设置沙袋、活动靶、锁血靶、双靶或空场，调整距离、初始 HP 和职业增益 |
| <kbd>F2</kbd> | 修改所有职业共用的键位，或恢复默认键位 |
| <kbd>F3</kbd> / <kbd>F4</kbd> / <kbd>F5</kbd> | 演示当前技能 / 暂停或继续 / 重置场地并回到自由试炼 |
| <kbd>Backspace</kbd> | 自由试炼中刷新全部技能冷却，保留动作、增益和靶场状态 |
| 方向键 | 移动。在 250 毫秒内双击 <kbd>←</kbd> 或 <kbd>→</kbd>，第二次按住可奔跑 |
| <kbd>X</kbd> / <kbd>C</kbd> / <kbd>Z</kbd> | 普攻 / 跳跃 / 关联动作。奔跑时按 <kbd>X</kbd> 发动冲刺攻击 |
| 空格 | 技能指令的动作键，例如 ↑ ↓ + 空格施放嗜血 |
| `Q W E R T Y U` · `A S D F G H J` | 上下两排共 14 个技能格，也可以用鼠标点击或按住图标 |
| <kbd>V</kbd> / <kbd>Shift</kbd> | 手动演练中触发主招 / 按技能提示模拟受击或柔化 |

自由试炼默认提供无限 MP 和无色小晶块。演示使用各自的预设条件。按 <kbd>F1</kbd> 调整训练条件时会重新开始自由试炼。

<details>
<summary><strong>换职业、选择技能与配置快捷键</strong></summary>

- **找职业**　点击顶部「切换职业」，按大职业所在行点选转职。职业旁的招数只统计可配栏的主动技能。
- **找技能**　点击「主动」「被动」或「全部」，用滚轮浏览按需求等级排列的技能。点击「仅可试炼」缩小范围。悬停在右侧技能名称上可查看来源和参数。
- **放入技能栏**　拖动主动技能到下方格子，或选中技能后点「选择技能格」，再点目标格。也可以直接按目标快捷键。
- **调整顺序**　拖动栏内图标换位，右键移除。每个职业单独保存配栏，二次确认「恢复默认配栏」只重置当前职业。

</details>

<details>
<summary><strong>用方向指令、蓄力和空中动作施放技能</strong></summary>

能独立试炼且有指令的主动技能，即使没有装入快捷栏也可以施放。先按顺序点按方向键，最后按动作键。相邻按键间隔最多 350 毫秒。「按住」表示保持方向键按下，再按动作键。

| 狂战士招式 | 输入 |
| --- | --- |
| 嗜血 | ↑ ↓ + 空格，按住空格蓄力，松开施放 |
| 魔狱血刹 | ↑ ↑ ↓ ↓ + Z 召剑，持续期间再次输入发动终结 |
| 格挡 | ↓ ↓ + X |
| 后跳 | 按住 ↓ + C |
| 空中连斩 | C 起跳，空中连按 X。每按一次挥一刀，长按只挥一刀 |
| 银光落刃 | C 起跳，空中按 Z。高度足够时会产生落地冲击波 |

左右方向可以镜像。多条指令同时匹配时优先取最长的一条，长度相同则优先原方向。未配栏时，当前选中的技能使用所选形态，其他技能使用默认形态。切出窗口、打开技能页或键位设置、暂停或重置会清空未完成的方向输入。

</details>

<details>
<summary><strong>编排连招、追加输入与被动演练</strong></summary>

在技能页选中「技能连招」。如果当前职业支持编排，点击「编辑连招」，将 1 至 4 个可用招式拖入编号格。点击「完成编排」→「选择技能格」，把整套连招放到一个格子上。回到自由试炼，连续按这个键依次施放。

每招仍需满足前置条件和冷却，回切间隔为 1.5 秒。「原版演示」使用固定顺序。要练习动作中的追加输入，可把前后两招分别配到不同按键，再按右侧提示练习衔接时机。

被动和标有「联动」的技能不占用快捷键。若右侧显示「手动演练」，点入后按 <kbd>V</kbd> 施放对应主招，观察它触发的效果。

</details>

## 常见问题

**启动后一直停在「资源目录」？**

检查所选文件夹内能否直接看到 NPK 文件。使用默认布局时，图片选 `ImagePacks2`，音效选 `SoundPacks`，两项都不要选它们的上级目录 `115us`。同时确认包版本、文件名和 EXE 所在目录的写入权限。

**为什么能看到技能，却不能把它拖到技能栏？**

先看右侧说明。「仅供查阅」会列出原因，例如试玩预设未学习该技能、缺少独立施放入口或尚未核实触发条件。标注「查阅」的职业可以浏览目录，当前试炼会保留。指令输入同样受这些条件限制。

**为什么看得到动作，却听不到语音或看不到伤害？**

先检查 <kbd>F1</kbd> 的「静音」和音效目录。当前回放基线仍有 296 次语音事件找不到对应声音。若目标没有受到攻击，试试调整沙袋距离。部分职业目前只记录模拟接触，最终伤害仍待核实。

## 从源码构建

需要 Windows x64、Rust 稳定版 MSVC 工具链（[最低版本 1.96](Cargo.toml)）、Visual Studio C++ 生成工具和 Windows SDK。构建只依赖仓库源码和 [Cargo.lock](Cargo.lock) 锁定的依赖，无需游戏客户端、PVF、NPK、Node.js 或 Python。

在仓库根目录打开 PowerShell。第一次构建需要联网获取依赖，缓存齐全后可以跳过 `cargo fetch` 及其错误检查。

```powershell
$target = 'x86_64-pc-windows-msvc'
$env:RUSTUP_TOOLCHAIN = "stable-$target"
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'

$work = Join-Path $PWD "out/build-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory -Path $work | Out-Null
$env:TEMP = $env:TMP = $env:TMPDIR = $work
$env:CARGO_TARGET_DIR = Join-Path $work 'target'

cargo fetch --locked --target $target
if ($LASTEXITCODE) { throw '获取依赖失败' }

cargo build --locked --offline --target $target --release -p dnf-lab -p dnf-parity
if ($LASTEXITCODE) { throw '构建失败' }

$bin = Join-Path $env:CARGO_TARGET_DIR "$target/release"
Copy-Item -LiteralPath "$bin/dnf-skill-lab.exe" -Destination "$work/DNFSkillRust.exe" -ErrorAction Stop
Get-Item -LiteralPath "$work/DNFSkillRust.exe" | Select-Object FullName, Length
```

最后一行会显示程序位置。把生成的 `DNFSkillRust.exe` 放到常用目录，按[快速开始](#快速开始)选择资源即可。脚本包、索引和资源映射已嵌入程序，无需复制构建目录。

### 无窗口验证

在同一个 PowerShell 会话中执行。下面的查询和回放都能在没有游戏资源的环境中运行。

```powershell
# 查询狂战士的血气之刃，查看技能编号、冷却、消耗与关联对象
& "$bin/dnf-parity.exe" skill --key 0:3:103

# 检查内嵌脚本、技能目录和全部试炼
& "$bin/dnf-parity.exe" scripts
& "$bin/dnf-parity.exe" verify-skills
& "$bin/dnf-parity.exe" verify-trials
```

看到 `SKILLS CATALOG OK` 和 `TRIALS OK` 表示对应检查通过。当前基线覆盖 **2,350 个试炼入口**（2,344 条技能记录和 6 个连招预设）、**2,870 个形态**和 **29 次空场检查**。回放用于发现程序行为变化。与游戏客户端的逐帧差异、未覆盖的手动分支和实际音效仍需单独核实。

<details>
<summary><strong>运行回归测试与检查本地资源</strong></summary>

```powershell
# 只跑血气之刃相关的会话测试
cargo test --locked --offline --target $target --release -p dnf-runtime --test session blood_sword_

# 检查技能规则和内嵌数据
cargo test --locked --offline --target $target --release -p dnf-runtime --test skills
cargo test --locked --offline --target $target --release -p dnf-runtime --test embedded_equivalence
```

[Windows x64 工作流](.github/workflows/windows.yml) 使用 Git 归档独立构建，检查脚本、资源映射、职业绑定、命令行工具和试炼回放。手动运行只生成构建产物。推送与工作区版本一致的标签（如 `v0.2.0`）后，工作流会在所有检查通过后自动发布 GitHub Release，附上 EXE、使用说明、许可证、第三方声明和 SHA-256 校验清单。

若有旧版脚本快照，可将 `DNF_LEGACY_SCRIPTS_ROOT` 指向旧版 `115us` 目录，额外比对脚本定义、动作帧、事件与报告。

本地有两套 NPK 时，可用 `DNF_RESOURCE_ROOT` 指定包含 `ImagePacks2` 和 `SoundPacks` 的**父目录**。以下示例假定资源放在仓库的默认位置。

```powershell
$env:DNF_RESOURCE_ROOT = Join-Path $PWD 'resources/115us'
& "$bin/dnf-parity.exe" packs --root $env:DNF_RESOURCE_ROOT --filter character/swordman/effect/bloodsword/ --img
cargo test --locked --offline --target $target --release -p dnf-lab --lib -- --test-threads=1
```

`packs` 按图片路径筛选 IMG。`--img` 检查头部，`--decode` 还会解码匹配的每一帧。没有匹配项或检查失败时返回非零退出码。缺少 NPK 时，部分界面和画面测试会跳过。

</details>

## 技能实现

**血气之刃为什么空挥也会爆炸？** 看普通形态的突刺，脚本和 Rust 各负责一部分。

1. [DNFScript 动作脚本](scripts/jobs/00_swordman/03_berserker/skills/103_blood_sword/motions/actor.dnfscript)在突刺的 `frame 13` 写入 `create no hit explosion` 事件，标出空挥时的引爆时机。
2. [Rust 技能逻辑](crates/dnf-skills/src/swordman/berserker/s103_blood_sword.rs)处理命中事件 `Signal::Contact` 和动画帧事件 `Signal::Frame`。刺中目标时走提前引爆的分支，一直没刺中就等到脚本标记的那一帧。

查找其他技能时，先记下它的完整技能键。以血气之刃的 `0:3:103` 为例，三个数字依次是大职业（男鬼剑士）、转职（狂战士）和技能编号（103）。这个键用于命令行查询、脚本绑定和 Rust 规则分派。

在[狂战士的职业绑定](scripts/jobs/00_swordman/03_berserker/profession.dnfscript)里，可以看到两种写法。

```text
bind "0:3:103" "0:3:103" 3
bind "0:3:17"  "0:1:17"  2
```

`bind` 后的三个参数依次是当前转职的技能键、脚本定义键和登记的形态数。血气之刃有自己的三种形态。[空中连斩](scripts/jobs/00_swordman/common/skills/017_air_slash/skill.dnfscript)由五个转职共用一份定义，其中的 `for` 块保留了剑影等转职的语音差异。

| 想了解什么 | 从这里读起 |
| --- | --- |
| 这招用了哪些动作？ | [技能定义](scripts/jobs/00_swordman/03_berserker/skills/103_blood_sword/skill.dnfscript)把 `motion` 编号 `103`、`104`、`180` 分别映射到凝剑、突刺和爆炸。 |
| 爆炸为何可以单独命中？ | [对象 20066](scripts/jobs/00_swordman/03_berserker/skills/103_blood_sword/objects.dnfscript)有自己的动作和攻击定义。[VP2 专属特效](scripts/jobs/00_swordman/03_berserker/skills/103_blood_sword/vp2/)单独存放。 |
| 何时爆炸，哪些目标会被吸附？ | [Rust 技能规则](crates/dnf-skills/src/swordman/berserker/s103_blood_sword.rs)中的 `plan` 组织动作阶段，`explosion` 处理目标位置和对象创建。 |
| 怎样确认改动没有影响其他形态？ | 在[会话测试](crates/dnf-runtime/tests/session.rs)中搜索 `blood_sword_`，对照三种形态的命中、空挥和原地刺击。 |

VP2 会把距吸附点横向不超过 300、纵向不超过 150 的[可抓取目标](crates/dnf-sim/src/world/target.rs)拉到吸附点，保留目标原有的高度。训练房的「双靶」使用两个固定沙袋，所以即使都在范围内，也看不到吸附位移。

<details>
<summary><strong>DNFScript 目录与构建规则</strong></summary>

[正式脚本](scripts/)使用 UTF-8 和 LF。每个顶层定义从行首开始。修改后重新构建 EXE，运行时按索引解压并缓存用到的动作。

| 目录或文件 | 用途 |
| --- | --- |
| [jobs](scripts/jobs/) · [common](scripts/common/) | 按大职业、转职和技能组织定义。跨职业共用内容保留一份，未明确归属的定义按原路径放在 `by_source`。 |
| [system](scripts/system/) · [rooms](scripts/rooms/) · [monsters](scripts/monsters/) | 兼容预览、训练房和沙袋使用 `namespace scene`。职业试炼使用 `legacy` 和 `extension` 两个来源。 |
| [assets](scripts/assets/) | 基础包清单和图片、声音的索引，记录文件路径、包名、偏移及长度。 |
| [slot-owners.tsv](scripts/slot-owners.tsv) | 指定扩展转职可复用的角色槽位来源。 |
| [layer-exceptions.tsv](scripts/layer-exceptions.tsv) · [unresolved.tsv](scripts/unresolved.tsv) | 记录已有的 62 条图层起点越界和历史缺失引用。声音 ID 的首尾空格有意义。 |

[脚本构建器](crates/dnf-script/build.rs)会检查重复键、形态数、来源、角色槽位、引用和图层范围。保留完整动作路径、对象 ID 和来源字段。修复已登记的缺失引用或越界时，同步移除相应例外。

</details>

<details>
<summary><strong>Rust 代码导航与渲染诊断</strong></summary>

| 模块 | 职责 |
| --- | --- |
| [dnf-core](crates/dnf-core/) · [dnf-catalog](crates/dnf-catalog/data/) | 技能标识、时间与几何，技能目录、操作说明和指令表 |
| [dnf-script](crates/dnf-script/) · [dnf-assets](crates/dnf-assets/) | 编译与读取内嵌脚本，按映射只读访问 NPK |
| [dnf-skills](crates/dnf-skills/src/registry.rs) · [dnf-sim](crates/dnf-sim/src/world/) | 选择技能实现，处理输入、碰撞、命中、消耗、冷却和状态 |
| [dnf-render](crates/dnf-render/) · [dnf-audio](crates/dnf-audio/) | 画面合成、[武器显隐与裁切](crates/dnf-render/src/weapon.rs)、声音播放 |
| [dnf-runtime](crates/dnf-runtime/) · [dnf-lab](crates/dnf-lab/) · [dnf-parity](crates/dnf-parity/) | 原生窗口和命令行回放共用同一套试炼会话 |

实时试炼在满足要求的 Vulkan 硬件上启用 [GPU 合成](crates/dnf-lab/src/scene_gpu.rs)。其他后端、素材缺失或超出合成器限制时使用 CPU 合成。设置 `DNF_LAB_TRACE=1` 可在标准错误输出中查看设备和后端，设置 `DNF_LAB_CPU=1` 可强制使用 CPU，取消该变量后恢复自动选择。

[无窗口采集](crates/dnf-lab/src/app/capture/)默认使用 CPU。指定 `DNF_LAB_CAPTURE` 配置后，可额外设置 `DNF_LAB_CAPTURE_GPU=1` 读回 GPU 画面，或用 `verify` 对同一时刻的 CPU 与 GPU 画面逐字节比较 RGBA。出现差异、设备不可用或合成回退时，校验会报错。

</details>

## 参与改进

报告技能问题时，请写明**完整技能键、形态、训练条件、按键顺序、预期结果和实际结果**。例如，比较血气之刃的爆炸时机时，请注明是命中沙袋、对着沙袋挥空，还是切到了空场。

提交改动时，请附上复现步骤和运行过的测试，说明还有哪些分支未经验证。请勿提交游戏资源包、个人设置或包含本机路径的日志。

## 许可证

本项目的原创代码和脚本采用 [GNU 通用公共许可证第 3 版](LICENSE)（仅此版本，`GPL-3.0-only`）。分发程序时请保留许可声明，并按许可证要求向接收者提供对应版本的完整源码。程序不提供任何担保，适用法律另有规定的除外。

第三方依赖保留各自的许可证。游戏名称、商标、素材及由第三方享有权利的游戏数据归相应权利人所有，本项目的许可不授予这些内容的额外权利。

[返回顶部](#readme-top)
