# 验证和基准

以下命令从仓库根目录执行。源码对比测试会加载指定的第三方脚本，请使用可信检出。

```sh
cargo build --release --locked
cargo test --release --locked
python3 tests/install.py
python3 tests/verify_loader.py
python3 tests/verify_completion.py
python3 tests/verify.py /path/to/oh-my-zsh
git clone --depth 1 --branch 0.8.0 https://github.com/zsh-users/zsh-syntax-highlighting.git target/upstream
zsh -df tests/highlight.zsh target/upstream
```

高亮测试分别运行原版和 rzsh，比较区域顺序、起止位置和样式键。任何差异均返回非零。v0.1.0 在 macOS Zsh 5.9 上有 267 个相同、3 个不同，未跳过用例。该比较覆盖上游 main 的这批输入，不能证明任意输入的渲染都相同。

| 用例 | 差异 |
| --- | --- |
| backslash-continuation2 | rzsh 按原始字符计入反斜杠和换行，符合用例中标注 issue 705 的期望位置 |
| inheritance | 上游测试钩子输出 builtin,arg0，rzsh 的测试钩子记录 builtin，实际渲染时再回退到 arg0 |
| vi-linewise-mode | 选择范围相同，样式字符串和 memo 所有者标记不同 |

## 性能

```sh
zsh -df benchmarks/highlight.zsh
zsh -df benchmarks/highlight.zsh target/upstream/zsh-syntax-highlighting.zsh
python3 benchmarks/shell.py 40 /path/to/oh-my-zsh
```

高亮测试对同一行逐字符重绘 25 次，分别输出首次、后续中位数和 P95。时间包含 Zsh 与 Rust 间的通信，不包含终端模拟器绘制。启动测试用伪终端分别测量初始化结束和首次提示符出现，会加载本机的 .zprofile、.zshenv 及可用的 Ruby 和 Node 初始化脚本。完整对比需要上面的上游检出或设置 REFERENCE_HIGHLIGHT。

独立的 Git 对比工具位于 git 子目录。results 中的 CSV 为开发期历史样本，涉及不同的后端和启动配置，不代表当前版本的统一测量。

## 首键延迟

```sh
python3 tests/async_highlight.py
python3 benchmarks/first_key.py /path/to/old/rzsh /path/to/new/rzsh 30
```

在本机用伪终端交替开启登录 Zsh，两个版本均启用所有模块，加载相同的 Ruby 和 Node 初始化。每个版本预热两轮，再各测 30 轮。编辑器就绪以开启括号粘贴模式为准，随即发送一个 `g`，计时到首次收到绿色 ANSI 序列。这项测量包含 ZLE 和伪终端通信，与直接调用高亮函数的计时口径不同。

| 中位数 | v0.1.0 | v0.1.1 |
| --- | ---: | ---: |
| 编辑器就绪 | 88.23 ms | 88.82 ms |
| 首键到高亮 | 4.81 ms | 2.40 ms |

此结果来自一台 Apple Silicon Mac。两版在上游 270 个输入上的对比结果相同。
