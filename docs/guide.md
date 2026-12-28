# 配置与构建

## 模块

安装器会在首次安装时写入[默认配置](../examples/default.toml)。如果你从 v0.1.0 升级，安装器会保留原配置。要启用内置高亮，请在 `modules` 中加入 `"highlighting"` 并停用外部高亮插件。

| 模块 | 功能 |
| --- | --- |
| git | Git 别名、辅助函数和补全映射，如 gst、gco、ggl |
| completion | Tab 补全、菜单和匹配规则 |
| directories | 自动进入目录、目录栈和快捷别名 |
| history | 共享历史、去重和历史查询 |
| key-bindings | Emacs 编辑模式、方向键和快捷键 |
| shell | 交互注释、粘贴处理和 mkcd |
| highlighting | Rust 语法高亮，随交互式终端异步启动 |

`modules = []` 只保留提示符。项目实现 robbyrussell 外观和上述模块，不加载其他 OMZ 主题或插件。

## Git 与补全

```toml
git_status = true
untracked = true
git_timeout_ms = 500
parallel_completion = true
```

- 提示符先显示目录，再通过 gix 读取分支和工作区状态。将 `git_status` 设为 `false` 可关闭 Git 信息，保留 Git 别名。运行 `rzsh timings` 查看当前仓库的 Git 耗时。
- 将 `untracked` 设为 `false` 可以忽略未跟踪文件。
- 如果其他插件在初始化期间直接读取补全表，请将 `parallel_completion` 设为 `false`。首次生成补全缓存会更慢。

## 语法高亮

高亮依据 [zsh-syntax-highlighting 0.8.0 的 main 规则](https://github.com/zsh-users/zsh-syntax-highlighting/blob/0.8.0/highlighters/main/main-highlighter.zsh) 移植，并内置 `brackets` 括号匹配高亮（支持按 `ZSH_HIGHLIGHT_STYLES[bracket-level-*]` 循环配色、错误标红与光标配对高亮，且有意忽略字符串字面量内的括号）。Zsh 负责分词、查询当前会话和应用高亮区间。Rust 负责命令位置、引号、替换、重定向、括号匹配和样式判断。

```toml
highlight_brackets = true
highlight_max_len = 4096
```

启用高亮后，每个交互式终端会在初始化时异步启动一个 Rust 进程，通过私有 Unix socket 复用连接。输入不会作为命令行参数传递或写入日志。进程就绪前可以正常输入，连接完成后会重新着色。超过 `highlight_max_len` 字符（默认 4096，设为 `0` 关闭字符数限制，单次请求仍有 100 万个词元的保护上限）的输入跳过高亮。外部 zsh-syntax-highlighting 已加载时，内置钩子会让出重绘。项目未实现上游其他高亮器（如 pattern/cursor/root）和全部样式选项。

## 文件位置

| 文件 | 用途 |
| --- | --- |
| `~/.local/bin/rzsh` | 可执行文件 |
| `~/.local/share/rzsh/loader.zsh` | 由 .zshrc 加载的入口 |
| `~/.config/rzsh.toml` | 用户配置 |
| `~/.cache/rzsh/` | 各终端共享的初始化和补全缓存 |

支持 `XDG_CONFIG_HOME` 和 `XDG_CACHE_HOME`。安装器使用导出的 `ZDOTDIR` 定位 `.zshrc`。可用 `RZSH_CONFIG` 临时指定其他配置文件。安装脚本会校验发行包的 SHA-256。通用二进制使用 ad hoc 签名，未做 Apple 公证。

## 从源码构建

```sh
cargo build --release --locked
./target/release/rzsh install
```

打包通用二进制需要 macOS 命令行工具和两个 Rust 编译目标。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
./scripts/build.sh
```
