<p align="center">
  <img src="assets/icons/desktop/128x128.png" width="128" height="128" alt="FreeControl" />
</p>

<h1 align="center">FreeControl</h1>

<p align="center">
  <a href="https://github.com/pdone/FreeControl/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/pdone/FreeControl/ci.yml?style=for-the-badge" alt="构建状态" /></a>
  <a href="https://github.com/pdone/FreeControl/releases/latest"><img src="https://img.shields.io/github/release/pdone/FreeControl?style=for-the-badge" alt="最新发行" /></a>
  <a href="https://github.com/pdone/FreeControl/releases"><img src="https://img.shields.io/github/downloads/pdone/FreeControl/total?style=for-the-badge" alt="下载量" /></a>
  <a href="https://github.com/pdone/FreeControl"><img src="https://img.shields.io/github/stars/pdone/FreeControl?style=for-the-badge" alt="星标" /></a>
  <a href="https://github.com/pdone/FreeControl/issues"><img src="https://img.shields.io/github/issues/pdone/FreeControl?style=for-the-badge" alt="议题" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/pdone/FreeControl?style=for-the-badge" alt="许可证" /></a>
</p>

<p align="center">在PC上控制Android设备</p>

<p align="center">
  中文 | <a href="README.en.md">English</a> | <a href="https://fc.awaw.cc/">官网</a>
</p>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/covers/dark/cover@2x.png" />
    <img src="assets/covers/light/cover@2x.png" alt="FreeControl 封面：设备清单、多设备投屏、参数面板与运行环境" width="100%" />
  </picture>
</p>

FreeControl 是 [scrcpy](https://github.com/Genymobile/scrcpy) 的图形外壳：设备清单、参数配置、多设备投屏与运行环境管理都收在一个桌面程序里，不必再敲命令行。

## 功能特性

- **设备与连接**
  - **设备清单**：一台设备一个别名，映射到 USB 序列号或 `IP:端口`，增删改与在线状态实时可见
  - **无线配对与发现**：配对码配对一次即可，或一键列出局域网里已开无线调试的设备
  - **排序与显示**：按在线状态、名称或最后连接时间排序，也可拖动调整；列表可切「详细」与「简洁」
  - **显示设置**：设备页顶栏与设备栏的功能入口可逐项显示或隐藏，全部显示 / 全部隐藏一键切换
  - **连接控制**：单台或全部连接 / 断开，多台设备同时投屏，进程与输出由程序托管
- **投屏与参数**
  - **应用列表**：读出设备上可启动的应用，搜索、固定、排序后打开到当前投屏或新窗口
  - **参数面板**：六组常用选项做成控件，逐项对应 scrcpy 长选项名，每项可点「?」看详情
  - **设备参数**：单台设备一套参数，优先于全局参数，可整体启用或停用
  - **悬浮控制器**：每个主屏会话一条可配置的快捷按键条，默认 Home / 返回 / 菜单 / 截图 / 音量 / 静音 / 电源；设备卡可单独显示或隐藏，按钮与吸附位置在设置中统一配置；Windows 吸附跟随投屏窗口，其他平台可自由摆放
  - **命令预览**：底部显示即将执行的完整命令，可一键复制
- **运行环境与维护**
  - **运行环境**：scrcpy 与 adb 按需下载，多条通道按序回退并按官方校验值核对
  - **应用内更新**：在「关于」里检查并下载新版本，核对后原地替换，也可设为启动时自动检查
  - **日志**：会话输出逐条持久化，保留 7 天 / 30 天 / 永久
- **外观与语言**
  - **外观**：深浅色主题与主题色可切换（默认跟随系统），侧栏可收成图标栏
  - **界面缩放**：100% / 115% / 130% / 150% 四档，文字、图标与间距一起变
  - **界面字体与代码字体**：界面与代码区域分别选字体，缺字由系统默认栈补齐
  - **界面语言**：简体中文与 English 二选一，也可跟随系统
- **系统集成**
  - **托盘（Windows）**：关闭窗口时可收进托盘，投屏继续进行
  - **访问控制**：设置访问密码后，可按闲置时长、重启或收进托盘自动锁定，顶栏可立即锁定
  - **外部控制**：开启本地服务后，已适配的外部应用可发现本机并读写设备连接状态

## 界面

<table>
  <tr>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/devices.png" />
        <img src="assets/screenshots/light/devices.png" alt="设备页：设备清单与连接控制" />
      </picture><br />
      设备 —— 设备清单、连接控制与排序
    </td>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/apps.png" />
        <img src="assets/screenshots/light/apps.png" alt="应用列表弹窗：搜索并打开设备上的应用" />
      </picture><br />
      应用列表 —— 搜索设备上的应用，打开到当前或新窗口
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/video.png" />
        <img src="assets/screenshots/light/video.png" alt="视频参数页" />
      </picture><br />
      参数 —— 常用选项做成控件
    </td>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/advanced.png" />
        <img src="assets/screenshots/light/advanced.png" alt="更多页：启动应用、网络与自定义参数" />
      </picture><br />
      更多 —— 启动应用、网络与自定义参数
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/environment.png" />
        <img src="assets/screenshots/light/environment.png" alt="运行环境页" />
      </picture><br />
      运行环境 —— 获取 scrcpy 与 adb 的入口
    </td>
    <td width="50%" align="center" valign="top">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="assets/screenshots/dark/settings.png" />
        <img src="assets/screenshots/light/settings.png" alt="设置页：外观、字体、界面语言、控制器、访问控制、外部控制、自动更新、托盘与日志设置" />
      </picture><br />
      设置 —— 外观、字体、语言、控制器、访问控制、外部控制、更新、托盘与日志
    </td>
  </tr>
</table>

## 快速开始

### 下载与运行

从 [Releases](https://github.com/pdone/FreeControl/releases/latest) 取最新版本：

- **Windows 10 / 11** —— 取 `_windows_x64.exe` 或 `_windows_arm64.exe`，放到任意可写目录双击即用；免安装、也不产出安装器，依赖系统自带的 WebView2（缺失时用微软的 Evergreen 引导程序安装）。
- **Linux** —— AppImage 直接运行；deb 交给系统的包管理器安装。
- **macOS 11 及以上** —— 按芯片取 `_macos_arm64.dmg`（Apple 芯片）或 `_macos_x64.dmg`（Intel），打开后拖进「应用程序」；界面由系统 WebKit 渲染（Safari 16.2 及以上）。

另需一台已开启 USB 调试的 Android 设备。

macOS 产物未经公证，首次打开会被系统拦下，二选一放行：到「系统设置 → 隐私与安全性」点「仍要打开」，或执行 `xattr -dr com.apple.quarantine /Applications/FreeControl.app`。

### 首次使用

1. **备好运行环境** —— 首次启动后到「运行环境」页获取 scrcpy 与 adb。
2. **添加设备** —— 在「设备」页新增：USB 连接填 `adb devices` 列出的序列号；无线连接可直接填 `IP:端口`，或用「局域网扫描」「配对码」发现并配对，设备和扫描结果都可设别名。
3. **连接投屏** —— 在设备卡上点「连接」，可多台同时连接；底部命令预览显示实际下发的完整命令。
4. **按需调整** —— 参数页改全局参数，或为单台设备设设备参数（优先于全局）；设备卡的「应用列表」可直接打开应用，也能新窗口再开一路投屏。

### 从源码构建

另需 Node.js 24 与 npm、Rust 稳定工具链，以及平台的构建依赖：Windows 的 MSVC 构建工具、Linux 的 webkit2gtk 等系统库、macOS 的 Xcode 命令行工具（完整清单见 `.github/workflows/ci.yml`）。在仓库根执行 `npm install` 后，按平台出包：

- **Windows** —— `npm run app:build`，产物为 `src-tauri/target/release/FreeControl.exe`。
- **Linux** —— `npm run tauri build -- --bundles appimage,deb`，产物在 `src-tauri/target/release/bundle/`。
- **macOS** —— `npm run tauri build -- --bundles dmg`，产物在 `src-tauri/target/release/bundle/dmg/`。

macOS 产物为 ad-hoc 签名、未经公证，首次打开需按上文放行。本地开发用 `npm run app:dev` 起完整应用（界面在 `http://localhost:1420`），常用命令也登记为 `.vscode/tasks.json` 的编辑器任务；开发版与正式版共用实例身份，运行前先退出正式版。

## 项目结构

```
FreeControl/
├─ src/                    前端（Svelte + Vite + TypeScript）
│  ├─ components/          界面组件（设备页、参数页、各类弹窗、设置与日志）
│  ├─ lib/                 前端逻辑（参数模型、命令拼装、校验、配置存取、界面文案）
│  └─ assets/fonts/        前端内嵌字体
├─ src-tauri/              后端（Rust + Tauri 2）
│  ├─ src/                 命令层与平台实现（设备、scrcpy、配置、下载、会话、日志、外部控制）
│  ├─ capabilities/        窗口权限清单
│  └─ tauri.conf.json      应用与打包配置 —— 版本号的单一来源
├─ assets/
│  ├─ icons/               品牌资产包（唯一来源，含图标生成流程与用法说明）
│  └─ screenshots/         界面截图（深色 / 浅色两套，各含中英各六张）
├─ scripts/                构建期脚本（图标同步、文案与版本校验、发行说明）
├─ doc/                    参考资料（scrcpy 文档、推广文案、第一代实现留档）
├─ tests/                  测试夹具
├─ ui-design/              UI 基线原型（只读参考，本页截图由它产出）
├─ .vscode/                编辑器任务入口（只引用 package.json 的脚本名）
├─ .github/workflows/      CI 与发行打包
├─ openspec/               规格与变更工件
└─ Update.md               更新日志（另有 Update.en.md 英文版）
```

## 常见问题

<details>
<summary><b>设备连不上</b></summary>

**USB** —— 确认设备已开启「开发者选项」与「USB 调试」，数据线完好，Windows 下驱动正常（设备管理器里该设备没有黄色感叹号），且 `adb devices` 能列出它。找不到开发者选项时，在「设置」-「关于手机」里连点「版本号」7 次即可显示。

**无线** —— 在「添加设备」里选择「局域网扫描」或「配对码」，也可选「手动 (IP:Port)」直接填写连接地址。Android 11 及以上先在设备的「无线调试」里点「使用配对码配对设备」，应用会查找待配对设备并填入配对地址（多台时需选择），填 6 位配对码即可；找不到设备时也可手填配对地址。应用会自行解析连接端口并建链。扫描结果和配对表单都可以为设备设置可选别名，添加后无需再去设备卡改名。连接端口会随设备重启或重开无线调试而变化：点「连接」时若原端口连不上，应用会自动重新解析并再试一次；仍失败或已知端口时，可点连接标识旁的铅笔手动填写。仍在使用 `adb tcpip 5555` 的设备可以直接扫到，也可以手填 `IP:端口`。设备与电脑须在同一局域网。

</details>

<details>
<summary><b>提示找不到 scrcpy 或 adb</b></summary>

到「运行环境」页获取。两者都不随安装包分发，默认按需下载到应用数据目录；也可以在该页把目录改为已有的自定义目录。

</details>

<details>
<summary><b>怎么更新到新版本</b></summary>

打开「关于」点「检查更新」，或在「设置」页打开「自动检查更新」—— 程序会下载并核对新版本，替换后自行重启。Linux 的安装包版本下载完成后交给系统安装程序。macOS 的 dmg 下载并校验后由 Finder 打开，把应用拖进「应用程序」覆盖旧版即可，应用不会自行退出。

</details>

<details>
<summary><b>版本号是怎么编的</b></summary>

版本号形如 `v<主>.<次>.<修订>`。次版本号增加表示这一版带来新能力（例如设置页的字体选择），修订号增加只含修复与打磨；主版本号只在出现不兼容的变化时增加。每次发版的改动都记在更新日志里。

</details>

<details>
<summary><b>下载失败或长时间卡在某个通道</b></summary>

直连失败会自动改用后面的通道；也可在进度区就地「切换通道」重下。连不上的通道在本次运行内会被跳过，不再重复等待。

</details>

<details>
<summary><b>Windows 上启动后界面空白</b></summary>

确认系统已装 WebView2 运行时（Windows 10 / 11 一般自带）。

</details>

<details>
<summary><b>Linux 上启动后界面不再更新</b></summary>

虚拟机、软件渲染或远程会话这类环境下，界面可能只画出第一帧、之后就不再更新（点击其实生效）。程序启动时会自行判定并绕开这条渲染路径，这类环境多数无需你干预；若仍然遇到，用 `WEBKIT_DISABLE_DMABUF_RENDERER=1 FreeControl` 启动即可 —— 判定是启发式的，有些环境会落空。

</details>

<details>
<summary><b>数据都存在哪</b></summary>

都在应用数据根下（Windows 为 `%APPDATA%/FreeControl2`，Linux 为 XDG 数据根下的同名目录，macOS 为 `~/Library/Application Support/FreeControl2`）：

| 路径 | 用途 |
|---|---|
| `config.json` | 单一配置文件（含 `schemaVersion`）：设备清单、全局参数、设备参数、日志保留策略 |
| `logs/yyyy-MM-dd.log` | 会话输出与本程序关键操作的持久化记录 |
| `scrcpy-{OS}-v{版本}/` | 按需下载的 scrcpy 与 adb 运行环境（未设置自定义目录时） |

界面上能改的东西都落在 `config.json`。

</details>

<details>
<summary><b>怎么恢复出厂设置</b></summary>

删掉 `config.json` 再启动即可：设备清单、参数与保留策略都回到出厂默认。

</details>

<details>
<summary><b>日志在哪</b></summary>

「设置」页可一键打开日志目录；文件位于应用数据根下的 `logs/`，按日期命名。

</details>

<details>
<summary><b>退出应用后 adb 还在跑</b></summary>

这是有意为之：退出不会结束 adb 服务端，已建立的无线连接随应用退出继续保留，下次启动直接复用。

</details>

<details>
<summary><b>关闭窗口后程序还在运行吗</b></summary>

默认不会：关闭主窗口就退出，正在进行的投屏也随之结束。到「设置」→「托盘」把「关闭窗口时」改为「收进托盘」后，关闭窗口只会把程序留在通知区，投屏继续；要彻底退出，右键托盘图标选「退出」。托盘与这项设置只在 Windows 上出现。

</details>

<details>
<summary><b>能同时运行两个版本吗</b></summary>

同一用户账户下只允许运行一个实例：应用已在运行时再次双击，只会把已有窗口带回前台。免安装副本与更新后按发行名改名的新版共用同一实例身份；需要同时对比两个版本时，请换一个用户账户或另一台机器。

</details>

## 许可证

[MIT](LICENSE)

## 致谢

- [scrcpy](https://github.com/Genymobile/scrcpy) —— 投屏与设备控制全部由它完成，本项目是它的图形外壳。
- [Tauri](https://tauri.app/)、[Svelte](https://svelte.dev/)、[Vite](https://vite.dev/)、[lucide](https://lucide.dev/) —— 应用外壳与界面。
- 前身 [FreeControl Legacy](https://github.com/pdone/FreeControlBackup) —— 本项目在它的交互经验上重做。
- [rayburst](https://github.com/AnInsomniacy/rayburst) —— 本项目部分功能设计参考了此项目。
- [escrcpy](https://github.com/viarotel-org/escrcpy) —— 本项目部分功能设计参考了此项目。
- [MangoDisk](https://github.com/harry0703/mangodisk) —— 提供清理硬盘空间的能力，为本项目的本地调试编译提供支持。
