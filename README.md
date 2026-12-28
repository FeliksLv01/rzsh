# rzsh

一个面向 macOS 和 Zsh 5.9 的 Rust 提示符，复现 robbyrussell 的外观。可选模块提供 Git 别名、补全、目录跳转、历史、按键和语法高亮。运行时无需 Oh My Zsh、Homebrew 或 Rust 工具链。

## 安装

默认安装提示符、Git 别名和补全。已有其他提示符时，请先停用对应的初始化行。

```sh
curl -fsSL https://raw.githubusercontent.com/FeliksLv01/rzsh/v0.1.0/install.sh | sh
```

首次安装时，用下面的命令同时启用所有模块，包括 Rust 语法高亮。

```sh
curl -fsSL https://raw.githubusercontent.com/FeliksLv01/rzsh/v0.1.0/install.sh | sh -s -- full
```

安装器下载 [macOS 通用二进制](https://github.com/FeliksLv01/rzsh/releases/tag/v0.1.0)，校验内置的 SHA-256 后安装到 `~/.local/bin/rzsh`，并写入 `~/.local/share/rzsh/loader.zsh`。修改 `.zshrc` 前会在同目录备份。重新打开终端即可生效。二进制使用 ad hoc 签名，未做 Apple 公证。

重复安装会保留配置。升级时使用目标版本的安装命令。卸载默认保留配置和备份。

```sh
~/.local/bin/rzsh uninstall
# 如需同时删除 rzsh.toml，可改用
~/.local/bin/rzsh uninstall --purge
```

## 配置

编辑 `~/.config/rzsh.toml` 后新开终端。支持 `XDG_CONFIG_HOME` 和 `XDG_CACHE_HOME`。安装器使用导出的 `ZDOTDIR` 定位 `.zshrc`。可用 `RZSH_CONFIG` 临时指定其他配置文件。

```toml
modules = ["git", "completion", "highlighting"]
git_status = true
untracked = true
git_timeout_ms = 500
parallel_completion = true
```

| 模块 | 功能 |
| --- | --- |
| git | Git 别名、辅助函数和补全映射，如 gst、gco、ggl |
| completion | Tab 补全、菜单和匹配规则 |
| directories | 目录栈、自动进入目录、快捷别名 |
| history | 共享历史、去重和历史查询 |
| key-bindings | Emacs 编辑模式、方向键和快捷键 |
| shell | 交互注释、粘贴处理、mkcd 等 |
| highlighting | Rust 高亮规则和 ZLE 重绘钩子 |

参见 [minimal](examples/minimal.toml)、[default](examples/default.toml) 和 [full](examples/full.toml)。设置 `modules = []` 只保留提示符。Git 分支和工作区状态由 `git_status` 独立控制。若其他插件在初始化期间直接读取补全表，可设置 `parallel_completion = false`。

## 实现与限制

- Rust 生成初始化代码。多个终端共享按 Zsh 版本编译的缓存，并在冷启动时加锁。首次生成补全缓存会更慢。运行 `rzsh timings` 可检查当前仓库的 Git 耗时。
- 提示符先显示目录，随后通过 ZLE 更新 gix 返回的 Git 信息。项目仅实现 robbyrussell 和上述模块，不加载任意 OMZ 主题或插件。
- 高亮依据 [zsh-syntax-highlighting 0.8.0 的 main 高亮器](https://github.com/zsh-users/zsh-syntax-highlighting/blob/0.8.0/highlighters/main/main-highlighter.zsh) 移植。Zsh 负责分词、查询当前会话和应用高亮区间，Rust 负责命令位置、引号、替换、重定向和样式判断。首次编辑启动一个会话专用 Rust 进程，后续按键复用私有 Unix socket。输入不会作为命令行参数传递或写入日志。超过 4096 字符的输入跳过高亮。
- 加载外部高亮插件时内置钩子会让出重绘。项目未实现上游其他高亮器和全部样式选项。上游 270 个 main 测试输入中，267 个区间与类别输出逐项一致。其余差异涉及续行偏移、样式继承记录和 vi 选择区的标记。详见[测试说明](benchmarks/README.md)。
- 相关上游授权见 [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) 或 `rzsh licenses`。

## 从源码构建

```sh
cargo build --release --locked
./target/release/rzsh install full
```

打包通用二进制需要安装 macOS 命令行工具以及两个 Rust 编译目标。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./scripts/build.sh
```
