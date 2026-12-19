# AppShelf 软件管家

简体中文 · [English](README.md) · Windows x64 · MIT

用一份本地 JSON 清单记录常用软件和选定的显示偏好，在换机或重装后查看差异、确认安装并恢复偏好。清单不含安装包，重新安装需要联网。

<!-- gallery -->

[下载成品](https://github.com/yemuysy/appshelf/releases/latest) · [全部版本](https://github.com/yemuysy/appshelf/releases)

[![CI](https://github.com/yemuysy/appshelf/actions/workflows/check.yml/badge.svg)](https://github.com/yemuysy/appshelf/actions) [![Release](https://img.shields.io/github/v/release/yemuysy/appshelf)](https://github.com/yemuysy/appshelf/releases) [![MIT](https://img.shields.io/badge/license-MIT-25805f)](LICENSE)

## 先看本机清单

![软件源更新时仍可搜索本机清单，使用示例数据](docs/screenshots/zh-CN/local.png)

打开时只读取 Windows 当前用户和系统的卸载记录，最多 3,000 项。刷新无需联网。清单可能缺少便携程序或没有卸载记录的应用。按名称、版本搜索，本机选择只导出为手动安装提醒，过长的记录仅供查看。

需要可重装的软件包或偏好时，点击「匹配 WinGet」。源正在更新、匹配超时或取消时，仍可查阅本机清单，上次匹配的勾选也会保留。匹配成功后才能确认安装或应用偏好。本机提醒和 WinGet 清单分别勾选、分别导出。便携软件中的模型管理已归入 DocNest。

![选取需要迁移的软件](docs/screenshots/zh-CN/overview.png)

桌面界面使用示例数据。

## 核对 Windows 卸载记录 · 0.2.5

![卸载前核对安装位置，使用示例数据](docs/screenshots/zh-CN/location.png)

打开「本机软件 → 详情」，查看或主动复制可核实的安装位置。点击「打开 Windows 已安装的应用」，在系统页面核对名称和版本后自行决定是否卸载。AppShelf 不执行注册表中的卸载命令。

卸载前可点「下次刷新时核对」，卸载完成后回到本机清单点击「刷新」。本次会话仅跟踪一项，可以提前取消、关闭结果或退出应用。安装位置只在内存中使用，不加入导出清单。主动复制会将路径交给系统剪贴板。

仅支持本地固定磁盘中 Program Files、Program Files (x86)、Apps 或 soft 下的普通目录。链接、重复歧义、清单不完整、无法安全解析或共用位置都可能阻止核对。需目录末级名称与软件名一致才可比较。「可能残留」仅表示记录消失而原目录仍在，里面可能有个人数据，其他软件也可能使用。AppShelf 不会删除它。

## 导入后核对版本和待安装项目

![导入后核对版本和待安装项目](docs/screenshots/zh-CN/detail.png)

![集中查看便携软件版本和回退选项](docs/screenshots/zh-CN/portable.png)

## 取消扫描、处理冲突与退出

- **取消扫描**保留上一次成功的清单与勾选。首次取消后可重新扫描。导出命令有 100 秒时限，关闭窗口会先停止扫描并清理本次临时清单。Windows 若禁止管理扫描进程，AppShelf 会提示并停止扫描。
- **导入冲突**按包标识判断，不区分大小写。同一标识的版本不一致时，导入被拒绝，仍保留上一份清单。先保留原文件，核对来源后在副本中每个包只留一个版本。WinGet 清单内版本完全相同的重复包合并。AppShelf 清单不接受重复包、重复偏好键或混合格式。本机已安装多个版本的同一包显示「多个版本」，仍跳过安装，导出时版本留空。
- **完成当前项后停止**会保留窗口和未执行项。安装或应用偏好时直接关窗，会停止后续项目，等当前项返回，短暂显示结果后退出。AppShelf 不会强杀安装器。遇到等待，请查看 Windows 授权或安装提示。下次打开时重新扫描并导入原清单，核对缺少的项目后再重试。

![关窗后仍显示当前包的进度，并停止后续项目](docs/screenshots/zh-CN/closing.png)

<details>
<summary>查看取消扫描和冲突提示</summary>

![重新扫描时可以取消](docs/screenshots/zh-CN/scanning.png)

![版本冲突时保留上一份清单](docs/screenshots/zh-CN/conflict.png)

</details>

## AppShelf 设置

![AppShelf 的语言与版本设置](docs/screenshots/zh-CN/settings.png)

点击左下角的**设置…**或按 Ctrl + 逗号。语言沿用原有选择，更改后立即记住。按 Esc 返回原清单。**软件偏好**仅用于选择要随清单迁移的第三方软件选项。

清单每页最多 100 行，搜索和排序覆盖整个当前分类。表头全选会选中所有匹配页中可操作的行，切换页面与筛选后保留已选项。提交前请核对总数和确认清单。便携软件已包含 QuickFind。归档的 ProjectHub 由 DevPanel 的项目页接替。

<!-- /gallery -->

**便携软件** 支持识别同级目录中的 11 款软件。原有八款可按需逐项检查 GitHub、更新和回退。回退需要便携更新器保存的旧主程序。仍兼容 DevPanel/Preview 旧目录。若出现多个副本，请先确认路径。

从 0.2.5 开始，SnapKit、DiskMap 和 ApiDesk 标为「仅查看」。只在同级目录中找到对应的 SnapKit/SnapKit.exe、DiskMap/DiskMap.exe 或 ApiDesk/ApiDesk.exe 时显示。AppShelf 读取文件版本，不启动程序。文件存在不能证明来源可信。这三款不在 AppShelf 中提供检查更新、安装或回退。便携条目独立于 WinGet 导出清单。

## 使用方法

1. 完整解压便携包，双击 AppShelf.exe。如附带 WebView2Loader.dll，请保持两者位于同一目录。需要 Windows 和 WebView2 运行时，匹配和恢复另需 WinGet。此版本未签名。
2. 在「本机软件」点击「匹配 WinGet」，完成后在「可重装」勾选需要重装的软件。表头复选框只影响当前筛选可选的行。切换标签时保留选择。「手动安装」收录可识别的未匹配提示，可能含驱动或系统组件，只用作提醒。WinGet 的语言、版本和来源会影响覆盖范围。
3. 按需勾选「软件偏好」，点击「导出所选」。选择新的 JSON 文件名，将它保存在重装后可访问的设备上。软件名称、版本和所选偏好是明文，请妥善保存。
4. 在目标电脑「导入清单」。也可以导入仅含 winget 社区源的 WinGet 导出 JSON。先查看「重装预览」，核对精确的软件包标识和来源，确认清单可信再安装。导入本身不执行命令。
5. 已安装的包会跳过，不升级或降级。缺少的包由 WinGet 依次安装当前版本，可能需要 Windows 授权。不会自动同意协议或强制重启。特别协议或交互要求可能导致安装失败。在「任务记录」查看错误码，解决原因后可重试。如需保留窗口核对结果，请使用「完成当前项后停止」。重装后重新扫描可核对版本。
6. 偏好需要单独确认。请先运行目标软件一次，完全退出后重新扫描。只支持 Everything 的 6 项和 ShareX 的 9 项布尔显示偏好。键不存在时跳过。仅支持标准位置、UTF-8 格式下的 Everything.ini 和 ShareX 的 ApplicationConfig.json。写入前在原文件旁保存完整的 .bak 副本，可能包含个人数据，不能分享。如需还原，退出对应应用，保存当前文件副本，再将备份恢复为原文件名。

## 操作与隐私

- Ctrl+F 搜索，Ctrl+R 刷新本机清单或在匹配与预览页重新匹配，Ctrl+O 导入，Ctrl+S 导出，Ctrl+B 折叠侧栏，Ctrl+1 至 4 切换分类。
- 进入设置可选简体中文、英文或跟随系统。语言保存在本机，外观跟随系统。当前会话保留最近 1,000 条任务记录。
- 默认不选择任何项目。手动匹配调用本机 winget export，可能访问软件源。应用读取本机配置并提取允许的显示字段，读取后清理临时文件。若清理失败，请在 Windows 临时目录中核对本次扫描的 appshelf-… 文件夹及其中的 packages.json，避免泄露清单。AppShelf 不上传清单。对导入的偏好只接受已知字段和布尔值，不能指定写入路径或自定义命令。
- 此版仅支持 Windows。没有批量卸载、驱动安装、账号或凭据迁移功能。

## 开发验证

安装稳定版 Rust 和 Tauri 2 Windows 构建依赖。Node.js 用于界面测试。运行目录为仓库根目录。

~~~sh
cargo test --locked --no-default-features
node tests/messages.cjs
node tests/ui.cjs "<Chrome 或 Chromium 可执行文件路径>"
cargo build --locked --release
cargo test --locked --release --bin AppShelf
~~~

配置恢复测试只写入模拟文件。界面测试使用模拟 WinGet 服务，不安装任何应用。Windows 可选运行 cargo test --locked --no-default-features real_inventory -- --ignored 验证实际扫描。Windows GNU 构建需一并分发生成的 WebView2Loader.dll。

## 版本、下载与恢复

点击“设置 → 版本与更新”，按需访问 GitHub 稳定版。Windows x64 便携版可以启动版本管理窗口。确认路径，完成任务并退出应用，输入 YES 后才更换主程序。下载包使用 GitHub 发布附件提供的 SHA-256 核验。摘要检查不等于代码签名。若第三方依赖变化，请单独解压完整包。

上次的可执行文件会保留在 Versions 目录。可在版本窗口选择回退。如果程序无法启动，先退出所有实例，把当前主程序另存，再将 Versions 下所需的文件复制回应用目录并恢复原文件名。此回退仅覆盖主程序，不迁移或恢复用户数据。首次安装没有旧版本。

主分支运行打包检查。推送与源码版本匹配的 vX.Y.Z 标签，所有必需平台测试、构建成功后自动发布正式附件。Windows 程序未签名。
