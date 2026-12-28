# rzsh

一个用 Rust 写的 Zsh 提示符，沿用 Oh My Zsh 的 robbyrussell 外观。自带 Git 状态、常用别名、Tab 补全、语法高亮和历史自动建议。

## 安装

适用于 macOS 自带的 Zsh 5.9，安装和升级时自动选择 Apple Silicon 或 Intel 版本。无需安装 Rust、Homebrew 或 Oh My Zsh。

```sh
curl -fsSL https://raw.githubusercontent.com/FeliksLv01/rzsh/main/install.sh | sh
```

**新开终端就能用。** 输入 `gst` 查看 Git 状态，输入 `git che` 按 Tab 试试补全。命令输入时会自动高亮。

安装脚本会备份并更新 `~/.zshrc`。如果已启用 Oh My Zsh 或 Starship，请先停用它的初始化行，避免同时加载两个提示符。

## 常用命令

| 命令 | 用途 |
| --- | --- |
| `rzsh upgrade` | 升级到最新正式版，保留现有配置 |
| `rzsh upgrade --check` | 只检查更新 |
| `rzsh doctor` | 检查配置、插件冲突、缓存权限和 Git 耗时 |
| `rzsh uninstall` | 卸载并保留配置，加 `--purge` 可同时删除配置 |

从 v0.1.4 及更早版本升级，请重新执行一次安装命令。升级后新开终端生效。若要启用历史建议，请在已有配置的 `modules` 中加入 `"autosuggestions"`。

## 可选配置

默认启用所有模块。要精简功能，编辑 `~/.config/rzsh.toml` 里的 `modules`，移除不需要的模块后新开终端。例如，只保留 Git 快捷命令、补全和高亮时可以这样写

```toml
modules = ["git", "completion", "highlighting"]
```

[配置与构建](docs/guide.md) · [性能与兼容性测试](benchmarks/README.md) · [版本下载](https://github.com/FeliksLv01/rzsh/releases) · [第三方许可](THIRD_PARTY_LICENSES.txt)
