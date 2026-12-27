# DNFSkillRust

Windows x64 原生 Rust 技能试验场。双击 `DNFSkillRust.exe` 进入训练房，按 **K** 打开技能页，按 **F1** 设置资源目录和训练条件。

68 个职业分支中有 3,468 个完整技能键，其中 2,307 个可以试炼或观察联动，1,161 个仅供查阅。另有 67 条“技能连招”目录记录，用于连招预设。多个转职可共用同一版技能，目录数量与独立实现数量分开统计。

## 运行与换电脑

只需 EXE 和相应版本的两套 NPK。保留包文件名，文件夹可分别指定。脚本、动作索引与 NPK 路由均随程序内嵌，无需安装客户端、Rust、Node 或 Python。

```text
DNFSkillRust.exe
resources/
└── 115us/
    ├── ImagePacks2/    图片 NPK
    └── SoundPacks/     音效 NPK
```

- 默认从 EXE 旁的上述目录加载。首次启动缺包时会显示选择页。也可按 **F1 → 资源目录**，分别选择直接包含图片和音效 NPK 的文件夹，点 **保存并应用**。加载或保存失败时保留原会话。
- 单项留空使用该项默认目录。相对路径以 EXE 所在目录为起点。同盘优先保存为相对路径，跨盘保存为绝对路径。支持中文和空格。点 **恢复默认目录** 后保存可恢复原布局。
- 目录设置保存在程序旁的 `DNFSkillRust.paths.json`，个人配栏保存在 `DNFSkillRust.skills.json`。两者均无需随程序分发。更换 EXE 时可保留这两个文件。
- `dnf-parity` 也读取自身同级的路径设置。开发时可设 `DNF_RESOURCE_ROOT` 指定包含两个默认子目录的资源根。CLI 的 NPK 命令可用 `--root` 显式指定资源根。

## 操作

按 **K** 打开技能页，在顶部切换职业。拖动左侧主动技能至下方两排技能格，按 **K** 或 **Esc** 返回试炼。每个职业有独立配栏，首次启动默认使用狂战士，`A` 为血气之刃。

| 操作 | 方法 |
|---|---|
| 施放技能 | 上排 `Q W E R T Y U`，下排 `A S D F G H J`。也可输入技能指令，或用鼠标左键点击、按住技能图标。 |
| 行走和奔跑 | 按方向键行走。在 250 毫秒内连按两次同一左右方向键并按住第二次即可奔跑。奔跑时按 `X` 发动冲刺攻击。 |
| 普攻、跳跃、关联技 | `X` 普攻，`C` 跳跃，有关联动作时单按 `Z` 使用关联动作。`Shift` 按招式用于模拟受击或柔化。悬停图标可看具体说明。 |
| 观察待机 | 点击右上角“切换空场”查看职业专属待机动作和特效，点击“放置沙袋”恢复战斗站姿。狂战士的红黑血带仅在空场待机时出现，嗜血期间优先显示嗜血站姿。血之狂暴开启时人物持续散发血气，按住 X 进行双刀连击。 |
| 演示、暂停和重置 | `F3` 演示当前技能，`F4` 暂停或继续，`F5` 重置场地并返回自由试炼。 |
| 资源和冷却 | 自由试炼默认无限 MP 和无色小晶块。按 `Backspace`（退格键）刷新全部技能冷却，保留当前动作、增益和靶场状态。演示沿用原用例的资源设置。 |
| 训练条件 | `F1` 打开设置。可切换沙袋、活动靶、锁血靶、双靶和空场，调整距离、初始 HP、适用职业的增益和阿修罗初始刻印。 |

### 技能指令

按 **K** 选中技能，在右侧查看指令。试炼左上角显示当前技能的指令，悬停技能图标也可查看。能独立试炼且有指令的主动技能无需装入快捷栏。已配栏的技能使用栏内形态，未配栏的技能使用当前选中的形态或默认形态，冷却和施放条件与快捷键共用。

按箭头顺序点按方向键，最后按 `Z`、`空格`、`X` 或 `C`。连续输入的相邻按键间隔最多 350 毫秒。标有“按住”时，保持方向键按下再按最后一键。方向序列支持左右镜像，优先匹配最长的指令，同长度优先匹配原方向。蓄力技可按住最后一键，松开结束蓄力。

| 狂战士示例 | 指令 |
|---|---|
| 嗜血 | ↑ ↓ + 空格，可按住空格蓄力 |
| 血气之刃 | ← ← → + Z |
| 魔狱血刹 | ↑ ↑ ↓ ↓ + Z 召剑，血剑持续期间再次输入可发动终结 |
| 格挡 | ↓ ↓ + X |
| 后跳 | 按住 ↓ + C |
| 空中连斩 | 按 C 起跳，在空中连按 X，每按一次挥一刀。长按只挥一刀。 |
| 银光落刃 | 按 C 起跳，在空中按 Z。高度足够时落地会产生冲击波。 |

单键要看当前动作。例如男鬼剑士在地面按 `Z` 上挑，跳起后按 `Z` 可接银光落刃。需要关联技的招式仍可按操作说明使用 `Z`。打开技能页、切出窗口、暂停或重置会清除未完成的方向序列。仅供查阅的技能不能靠指令解锁。

自由试炼与技能演示共用 7142 房间的跟随镜头。角色在镜头中心左右各 50 个地图单位内活动时，背景保持不动。越过边界后镜头随人物横移，到墙边停止。跳跃高度不影响镜头。

### 配置技能栏

- **查找与装入**　用滚轮浏览，也可搜索中文名、原名或编号。选中技能后按目标快捷键，或点击“选择键位”再点目标格。在搜索框内输入字母只会搜索。
- **换位与移除**　拖动栏内图标交换位置，右键清空。将新技能拖到已占用的格子会替换原技能。已装入的同一技能只占一格。恢复默认要再次点击确认，仅重置当前职业。
- **形态和关联技**　右侧可选普通、VP 等形态，已装入的技能会同步更新。需要先用关联动作时，在技能页点选栏内技能，再返回空闲的自由试炼按 `Z`。不同格子的技能共用场上状态、资源与冷却。
- **自选连招**　搜索“技能连招”，点“编辑连招”，拖动可用招式至右侧编号格，可交换、替换或右键移除，保留 1 至 4 招。将“技能连招”本身装到快捷键上，在自由试炼中连续按该键。各成员沿用原有前置条件和冷却，回切间隔为 1.5 秒。原版演示使用固定用例。
- **追加与连续施放**　查看右侧操作说明，分别将前置招式和后续招式配入技能栏。有的需要在特定动作中追加，有的需要等前一招收招。也可以播放演示，观察按键顺序和时机。
- **被动和联动演练**　选择“手动演练”，按 `V` 施放对应的主招，或直接播放演示。标有“联动”的主动技能保留原技能树分类，和被动演练一样不占用快捷键。试玩预设未提供被动开关时，只能观察其参与情况。
- **仅供查阅**　没有试玩预设、在预设中未学、没有独立入口或缺少完整回执的项目会显示具体原因。协战师（`5:5`）缺少当前版本的职业试玩预设。角色有靶未打中与清空场地是两种条件，已复测的空场分支会单独标注。新增职业只统计模拟接触，最终伤害待核。

配栏、形态、连招顺序和上次选择的职业保存在 EXE 同目录的 `DNFSkillRust.skills.json`。如目录不可写，程序会提示保存失败，当次运行仍可使用。程序优先读原图，缺失时使用内置的原创像素图标。

## 从源码构建

安装 Windows x64 Rust 稳定版（MSVC 工具链，最低版本见 `Cargo.toml`）、Visual Studio 的 C++ 生成工具和 Windows SDK。在仓库根目录用 PowerShell 执行以下命令。首次构建先按锁文件取得依赖，缓存齐全时可跳过 `cargo fetch`。

```powershell
$target = 'x86_64-pc-windows-msvc'
$env:RUSTUP_TOOLCHAIN = 'stable-x86_64-pc-windows-msvc'
$env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-C target-feature=+crt-static'
$work = Join-Path $PWD "out/build-$([guid]::NewGuid().ToString('N'))"
New-Item -ItemType Directory -Path $work | Out-Null
$env:TEMP = $env:TMP = $env:TMPDIR = $work
$env:CARGO_TARGET_DIR = Join-Path $work 'target'
cargo fetch --locked --target $target
cargo build --locked --offline --target $target --release -p dnf-lab -p dnf-parity
if ($LASTEXITCODE) { throw '构建失败' }
$bin = Join-Path $env:CARGO_TARGET_DIR "$target/release"
Copy-Item -LiteralPath "$bin/dnf-skill-lab.exe" -Destination "$work/DNFSkillRust.exe"
```

把生成的 `DNFSkillRust.exe` 放在上文所示位置即可。构建输入仅包括仓库源码和锁定的依赖。生成的压缩包与索引保存在 Cargo 的构建目录中，无需复制。Windows 工作流手动触发，使用 `git archive` 导出的源码独立构建和自检。

## 编辑 DNFScript

正式文本位于 [scripts](scripts/)，使用 UTF-8 和 LF。修改后重新构建 EXE。输入、碰撞、结算和渲染仍由 Rust 处理。技能目录与历史校验摘要保存在 [dnf-catalog](crates/dnf-catalog/data/)，迁移不改写这些快照。

| 位置 | 内容 |
|---|---|
| [system](scripts/system/)、[rooms](scripts/rooms/)、[monsters](scripts/monsters/) | 兼容预览、训练房和沙袋，使用独立的 `namespace scene` |
| [jobs](scripts/jobs/) | 编号和英文名标识大职业、转职与技能。每个转职通过 `profession.dnfscript` 绑定完整键 |
| [common](scripts/common/) | 跨大职业使用的定义。无法确定使用方的内容按原路径保留在 `by_source` |
| [assets](scripts/assets/) | 基础 NPK 清单，图片与声音路由按路径、包名、偏移和长度记录 |
| [slot-owners.tsv](scripts/slot-owners.tsv) | 每个扩展转职允许绑定的角色槽位来源，两个字段均为大职业与转职编号。变更共享关系时须核对动作、攻击和角色后同步更新 |
| [layer-exceptions.tsv](scripts/layer-exceptions.tsv) | 原始动作中 62 个超出父动作范围的图层起点。按命名空间、动作、来源、从零开始的层序号、层名、子动作、起点和帧数核对。停用值 -1 无需登记 |
| [unresolved.tsv](scripts/unresolved.tsv) | 逐项记录历史缺失引用，依次为命名空间、引用者、目标种类和带引号的目标 ID。声音 ID 的首尾空格有意义 |

`namespace legacy` 与 `namespace extension` 对应原六职业和扩展来源，共同组成职业试炼的命名空间。每个顶层定义从行首开始。多处引用同一资源时只编辑其定义，保留完整动作路径、对象 ID 和来源字段。

以[狂战士绑定](scripts/jobs/00_swordman/03_berserker/profession.dnfscript)为例，`bind "0:3:17" "0:1:17" 2` 依次表示目标键、脚本定义键和已登记的形态数。[空中连斩](scripts/jobs/00_swordman/common/skills/017_air_slash/skill.dnfscript)保留五个转职的共同部分，`for` 子块追加指定键的动作或声音。嗜魂之手在狂战士有独立定义。共享脚本不改变按完整键分派的战斗规则。职业的 `slots` 绑定可复用同一套角色动作和攻击槽位。连招预设位于 `presets`。

仅将有分支依据的专属定义放到 `vp1`、`vp2`。例如[致命血陨](scripts/jobs/00_swordman/03_berserker/skills/318_fatal_blood/)的槽 410 和 411 属于 VP1，槽 268 被多种形态共用。[血气之刃](scripts/jobs/00_swordman/03_berserker/skills/103_blood_sword/)的对象 20066 保留两条动作的原始顺序，增强爆炸的专属动作和子层放在 `vp2`。判断版本时同时核对 Rust 分支、完整键、对象选择、动态特效和随机声音组。一次回放只命中某个声音成员时，仍需检查整组的使用范围。

[脚本构建器](crates/dnf-script/build.rs)校验重复、键与来源、形态数、扩展转职的训练角色及职业号、槽位、引用和图层范围。扩展转职必须显式绑定含 idle、move、dash、rest 和攻击的槽位。历史例外表拒绝重复、新增和失效的记录。修复历史缺失或越界后同步移除相应记录。动作按完整路径排序，通常每组不超过 64 KiB，较大的单条动作独立成组。运行时按索引解压并缓存请求过的动作。

## 后台验证

沿用上面的 PowerShell 环境。以下命令无需启动窗口。脚本和试炼回放可以脱离 NPK 运行。资源库与部分合成测试需要图片和音效包。

```powershell
& "$bin/dnf-parity.exe" scripts
& "$bin/dnf-parity.exe" verify-skills
& "$bin/dnf-parity.exe" verify-trials
cargo test --locked --offline --target $target --release -p dnf-runtime --test embedded_equivalence
cargo test --locked --offline --target $target --release -p dnf-runtime --test skills
cargo test --locked --offline --target $target --release -p dnf-lab --lib -- --test-threads=1
```

`verify-trials` 和 `embedded_equivalence` 均在没有旧目录及 NPK 的情况下回放全部试炼并核对下面的基线。设置 `DNF_LEGACY_SCRIPTS_ROOT` 指向保留的旧 `115us` 目录后，`embedded_equivalence` 还会逐项对比新旧脚本、动作帧、事件与报告。CLI 的历史字段保留原有统计口径，`verify-skills --json` 中的 `skill_keys`、`trial_skill_keys` 和 `catalog_only_skill_keys` 均排除连招预设。

`dnf-parity packs` 检查图片 NPK。可用 `--filter` 按路径查找 IMG，用 `--img` 解析头部，或用 `--decode` 解析并解码全部匹配帧。后两种检查不带筛选时覆盖全部 IMG。如果没有匹配的 IMG，或有包、图像或帧检查失败，验证会以非零状态退出。错误总数与最多 12 个定位样例分别报告。

本次重构的回归基线包括 2,313 个试炼入口（含 6 个预设）、2,652 个形态、27 次空场检查和 265 次既有未解析语音事件。对比同一输入只能确认迁移前后的行为。手动分支、最终伤害、实机逐帧表现和设备出声需另行验证。

### 实时试炼的 GPU 合成

默认试炼在支持计算着色器且满足设备限制的硬件 Vulkan 适配器上启用 GPU 合成。设置
`DNF_LAB_TRACE=1` 可以在 stderr 查看设备名、后端和 `GPU compositor=true`。
设置 `DNF_LAB_CPU=1` 强制使用 CPU 参考实现，取消该环境变量即可恢复自动选择。
DX12 等其他后端仍由 CPU 合成场景，再交给 wgpu 显示。缺失素材或超出合成器限制时，整帧回到原有绘制和诊断路径。

模拟、相机和动作时钟保持原来的步进。GPU 按顺序采样并混合每层，处理房间、闪屏、命中和位移，
直接把结果写入窗口预览纹理。实时试炼无需把画面读回 CPU。只上传精灵有效区域及插值需要的边缘，
帧末保留的精灵纹理缓存上限为 96 MiB、512 张。房间、画布、位移快照、当前帧和驱动开销另计。
CPU 解码帧缓存上限为 512 MiB、1,024 帧。旧版血气之刃兼容模式和素材浏览器继续使用原有绘制路径。

离线 `DNF_LAB_CAPTURE` 默认沿用 CPU。额外设置 `DNF_LAB_CAPTURE_GPU=1` 可读回 GPU 输出。
设置 `DNF_LAB_CAPTURE_GPU=verify` 会在同一模拟时刻独立绘制两次，比较每个 RGBA 字节，
并在出现差异、设备不可用或合成回退时报错。

### 装备武器显隐与裁切

[公共渲染规则](crates/dnf-render/src/weapon.rs)按基础职业、人物 ANI 文件名和从零开始的动作帧号判断装备武器是否显示。[人物合成](crates/dnf-render/src/cpu.rs)只处理装备武器层（`kind 12`），保留身体、时装和技能自带的刀光。换动作或打断后直接使用当前帧的规则。

- 男鬼剑士和女格斗家采用 115us 武器动作表中 `type weapon` 的 `code` 行。单独的 `-1` 表示全段隐藏。按装备定制的 `custom` 段与 `file` 行未套用。六职业导入资源中有 18 招、55 段动作匹配有效隐藏帧。
- 残酷打击（`0:3:348`）在 F4–20 隐藏装备武器，F21 恢复。血气之刃（`0:3:103`）的制造、突刺、爆炸三段都隐藏装备武器。
- 极炎·裂波剑（`0:4:99`）两种起手动作在 F7–16 带有 `clip-weapon`，只绘制脚底线以上的武器部分，F17 解除。实机采到的是雷系起手 `FireWaveLtStart_body.ani`。

### 代码位置

- `dnf-core` 定义职业及技能标识、时间和几何。`dnf-catalog` 保存技能目录和操作说明。
- `dnf-skills` 按职业组织规则，`registry.rs` 按完整的职业、转职和技能编号选择实现。
- `dnf-sim/src/world` 管理动作、输入、命中、对象、消耗、冷却、伤害及状态。`dnf-runtime` 为窗口和回放工具提供同一套会话。
- `dnf-script` 编译和读取内嵌脚本，`dnf-assets` 只读资源包，`dnf-render` 和 `dnf-audio` 负责画面与音效。`dnf-lab` 提供原生窗口。
- `dnf-parity` 负责开发验证。CLI 保留旧字段 `playable_slice`，表示可进入试炼。

## 许可证

本项目的原创代码和脚本采用 [GNU 通用公共许可证第 3 版](LICENSE)（仅此版本，`GPL-3.0-only`）。在该许可证允许的范围内，你可以使用、修改和再分发这些内容。分发程序时请保留许可声明，并按许可证要求向接收者提供对应版本的完整源码。程序不提供任何担保，适用法律另有规定的除外。

第三方依赖保留各自的许可证。游戏名称、商标、素材及由第三方享有权利的游戏数据归相应权利人所有，本项目的许可不授予这些内容的额外权利。图片和音效 NPK 需由使用者自行合法取得。
