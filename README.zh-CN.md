# AppShelf 软件管家

简体中文 · [English](README.md) · Windows x64 预览版 · MIT

用一份本地 JSON 清单记录常用软件和选定的显示偏好，在换机或重装后查看差异、确认安装并恢复偏好。清单不含安装包，重新安装需要联网。

## 使用方法

1. 完整解压便携包，双击 AppShelf.exe。如附带 WebView2Loader.dll，请保持两者位于同一目录。需要 Windows 的 WinGet 和 WebView2 运行时。此版本未签名。
2. 在「本机软件」勾选需要重装的软件。表头复选框只影响当前筛选可选的行。切换标签时保留选择。「手动安装」收录可识别的未匹配提示，可能含驱动或系统组件，只用作提醒。WinGet 的语言、版本和来源会影响覆盖范围。
3. 按需勾选「偏好设置」，点击「导出所选」。选择新的 JSON 文件名，将它保存在重装后可访问的设备上。软件名称、版本和所选偏好是明文，请妥善保存。
4. 在目标电脑「导入清单」。也可以导入仅含 winget 社区源的 WinGet 导出 JSON。先查看「重装预览」，核对精确的软件包标识和来源，确认清单可信再安装。导入本身不执行命令。
5. 已安装的包会跳过，不升级或降级。缺少的包由 WinGet 依次安装当前版本，可能需要 Windows 授权。不会自动同意协议或强制重启。特别协议或交互要求可能导致安装失败。在「任务记录」查看错误码，解决原因后可重试。停止按钮只取消后续项目。请等待当前安装结束后再退出。重装后重新扫描可核对版本。
6. 偏好需要单独确认。请先运行目标软件一次，完全退出后重新扫描。只支持 Everything 的 6 项和 ShareX 的 9 项布尔显示偏好。键不存在时跳过。仅支持标准位置、UTF-8 格式下的 Everything.ini 和 ShareX 的 ApplicationConfig.json。写入前在原文件旁保存完整的 .bak 副本，可能包含个人数据，不能分享。如需还原，退出对应应用，保存当前文件副本，再将备份恢复为原文件名。

## 操作与隐私

- Ctrl+F 搜索，Ctrl+R 重新扫描，Ctrl+O 导入，Ctrl+S 导出，Ctrl+B 折叠侧栏，Ctrl+1 至 3 切换分类。
- 侧栏底部可选简体中文、英文或跟随系统。语言保存在本机，外观跟随系统。任务记录仅在当前会话可见。
- 默认不选择任何项目。扫描调用本机 winget export，可能访问软件源。应用读取本机配置并提取允许的显示字段，临时扫描文件在读取后清理。AppShelf 不上传清单。对导入的偏好只接受已知字段和布尔值，不能指定写入路径或自定义命令。
- 此版仅支持 Windows。没有批量卸载、驱动安装、账号或凭据迁移功能。

## 开发验证

安装稳定版 Rust 和 Tauri 2 Windows 构建依赖。Node.js 用于界面测试。运行目录为仓库根目录。

~~~sh
cargo test --locked --no-default-features
node tests/messages.cjs
node tests/ui.cjs "<Chrome 或 Chromium 可执行文件路径>"
cargo build --locked --release
~~~

配置恢复测试只写入模拟文件。界面测试使用模拟 WinGet 服务，不安装任何应用。Windows 可选运行 cargo test --locked --no-default-features real_inventory -- --ignored 验证实际扫描。Windows GNU 构建需一并分发生成的 WebView2Loader.dll。
