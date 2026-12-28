# rzsh

一个用 Rust 写的 Zsh 提示符，沿用 Oh My Zsh 的 robbyrussell 外观。自带 Git 状态、常用别名、Tab 补全和语法高亮。

## 安装

适用于 macOS 自带的 Zsh 5.9，支持 Apple Silicon 和 Intel。无需安装 Rust、Homebrew 或 Oh My Zsh。

```sh
curl -fsSL https://raw.githubusercontent.com/FeliksLv01/rzsh/main/install.sh | sh
```

**新开终端就能用。** 输入 `gst` 查看 Git 状态，输入 `git che` 按 Tab 试试补全。命令输入时会自动高亮。

安装脚本会备份并更新 `~/.zshrc`。如果已启用 Oh My Zsh 或 Starship，请先停用它的初始化行，避免同时加载两个提示符。

## 更新和卸载

更新时重新执行安装命令，已有配置会保留。卸载时运行

```sh
rzsh uninstall
```

如需同时删除 `~/.config/rzsh.toml`，改用 `rzsh uninstall --purge`。

## 可选配置

默认启用所有模块。要精简功能，编辑 `~/.config/rzsh.toml` 里的 `modules`，移除不需要的模块后新开终端。例如，只保留 Git 快捷命令、补全和高亮时可以这样写

```toml
modules = ["git", "completion", "highlighting"]
```

[配置与构建](docs/guide.md) · [性能与兼容性测试](benchmarks/README.md) · [版本下载](https://github.com/FeliksLv01/rzsh/releases) · [第三方许可](THIRD_PARTY_LICENSES.txt)
